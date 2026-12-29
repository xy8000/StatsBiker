// <sb-screen-settings> DOM tests (v0.1.6 read-only cards + dialogs):
//   - the one card template (<sb-settings-card>) and the four cards (FTP, Max
//     heart rate, Heart-rate zones, Privacy & data): values, units, captions,
//     one action each, read-only (no inline edit, no click-to-edit), the Scale
//     row removed;
//   - the FTP dialog: open, stepper, validation inline, save through
//     `save_settings`, Cancel / Escape / scrim close without saving, failure;
//   - the Max-HR dialog: Measured (save_max_hr) and Estimate from age
//     (estimate_max_hr -> 220 - age with the ±10-12 bpm note), Cancel;
//   - the Retention dialog: radiogroup + retention_preview consequence, Apply
//     through save_retention_policy, the nested DialogDanger delete confirmation
//     (delete_expired_rides), Cancel / Escape;
//   - focus trap (Tab / Shift+Tab) and focus restore to the card action;
//   - the wide composition (Power zones | Heart-rate zones, the shared FTP
//     stepper), the error / retry path and the lifecycle.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import athleteSettingsFixture from "../../tests/fixtures/athlete-settings.json";
import connectionLogPreviewFixture from "../../tests/fixtures/connection-log-preview.json";
import devicesStateFixture from "../../tests/fixtures/devices-state.json";
import diagnosticsFixture from "../../tests/fixtures/diagnostics.json";
import estimateMaxHrFixture from "../../tests/fixtures/estimate-max-hr.json";
import saveMaxHrFixture from "../../tests/fixtures/save-max-hr.json";
import saveSettingsFixture from "../../tests/fixtures/save-settings.json";
import syncStatusFixture from "../../tests/fixtures/sync-status.json";
import syncStatusRejectedFixture from "../../tests/fixtures/sync-status-rejected.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type AthleteSettingsDto,
  type CapabilityRowDto,
  type ConnectionLogExportDto,
  type ConnectionLogPreviewDto,
  type DevicesDto,
  type DiagnosticsDto,
  type RetentionPolicyDto,
  type RetentionPreviewDto,
  type RetentionStateDto,
  type SaveSettingsAnswerDto,
  type StarterRestoreDto,
  type SyncStatusDto,
  type Transport
} from "../ipc";
import {
  ATHLETE_NAME_MAX_CHARS,
  BACKUP_FLOW_CLOSE_ACTION,
  BACKUP_FLOW_TAG,
  FTP_MAX_W,
  FTP_MIN_W,
  FTP_STEP_W,
  RETENTION_POLICIES,
  SETTINGS_ACTIONS,
  ScreenSettings,
  athleteNameCaption,
  athleteNameValid,
  athleteNameValue,
  canExportConnectionLog,
  connectionLogDate,
  connectionLogEntries,
  connectionLogRowDate,
  connectionLogRowValue,
  connectionLogWrittenMeta,
  devicesCardValue,
  formatConnectionLogSize,
  ftpCaption,
  maxHrCaption,
  maxHrValue,
  parseFtpW,
  retentionConsequence,
  retentionDialogPrimary,
  retentionDialogTitle,
  retentionPolicyCaption,
  retentionPolicyLabel,
  powerZoneName,
  starterRestoreText,
  sweetSpotText
} from "./Settings";
import * as Settings from "./Settings";
import { SettingsCard } from "./SettingsCard";
import { PrefRowPhone } from "../components/PrefRowPhone";
import { PrefRowWide } from "../components/PrefRowWide";
import type { ScreenContext } from "./screen";
import { APP_VERSION } from "../version.generated";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function freshDto(): AthleteSettingsDto {
  return structuredClone(athleteSettingsFixture) as unknown as AthleteSettingsDto;
}

function measuredDto(): AthleteSettingsDto {
  return structuredClone(saveMaxHrFixture) as unknown as AthleteSettingsDto;
}

function estimatedDto(): AthleteSettingsDto {
  return structuredClone(estimateMaxHrFixture) as unknown as AthleteSettingsDto;
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function press(element: Element | null | undefined, key: string, shiftKey = false): void {
  if (element === null || element === undefined) throw new Error("key target missing");
  element.dispatchEvent(
    new KeyboardEvent("keydown", { key, shiftKey, bubbles: true, cancelable: true })
  );
}

function emitAction(element: Element | null | undefined, detail: unknown): void {
  if (element === null || element === undefined) throw new Error("action target missing");
  element.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail }));
}

/** Every sb-action the screen itself emitted (bubbling back to the mount root). */
function captureOwn(mounted: Mounted): Array<Record<string, unknown>> {
  const own: Array<Record<string, unknown>> = [];
  mounted.root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail !== null && typeof detail === "object" && event.target === mounted.screen) {
      own.push({ ...detail });
    }
  });
  return own;
}

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenSettings;
  calls: Call[];
  headers: Array<{ title: string; subtitle: string }>;
  pendingSaves: Array<{
    promise: Promise<AthleteSettingsDto>;
    resolve: (value: AthleteSettingsDto) => void;
    reject: (error: unknown) => void;
  }>;
  pendingPicks: Array<{
    resolve: (value: string | null) => void;
    reject: (error: unknown) => void;
  }>;
  pendingExports: Array<{
    resolve: (value: ConnectionLogExportDto) => void;
    reject: (error: unknown) => void;
  }>;
  /** issue 344: the deferred `sync_status` answers (deferSync: true). */
  pendingSync: Array<{
    resolve: (value: SyncStatusDto) => void;
    reject: (error: unknown) => void;
  }>;
  /** UI-42: the deferred `restore_starter_workouts` answers. */
  pendingStarter: Array<{
    resolve: (value: StarterRestoreDto) => void;
    reject: (error: unknown) => void;
  }>;
}

/** Deferred answer helper for the stale-answer guards. */
function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
} {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

function freshDevices(): DevicesDto {
  return structuredClone(devicesStateFixture) as unknown as DevicesDto;
}

/** UI-46: the capability rows of the one capability read (`diagnostics()`). */
function capabilityRows(ble = true): CapabilityRowDto[] {
  return [
    { row: "ble", state: ble ? "available" : "notOnThisDevice" },
    { row: "ant", state: "notOnThisDevice" },
    { row: "backgroundRecording", state: "notOnThisDevice" },
    { row: "notifications", state: "allowed" }
  ];
}

/** A `diagnostics` answer carrying the given capability rows (null = malformed). */
function freshDiagnostics(rows: CapabilityRowDto[] | null = capabilityRows()): DiagnosticsDto {
  const base = structuredClone(diagnosticsFixture) as DiagnosticsDto;
  return { ...base, capabilities: rows as CapabilityRowDto[] };
}

/** UI-42: the default `restore_starter_workouts` answer — two added, three kept. */
function starterAnswer(): StarterRestoreDto {
  return {
    added: ["starter-norwegian-4x4", "starter-sweet-spot-3x20"],
    kept: ["starter-over-under-3x12", "starter-the-long-ride", "starter-vo2max-30-15"]
  };
}

function freshPreview(): ConnectionLogPreviewDto {
  return structuredClone(connectionLogPreviewFixture) as unknown as ConnectionLogPreviewDto;
}

function freshSyncStatus(): SyncStatusDto {
  return structuredClone(syncStatusFixture) as unknown as SyncStatusDto;
}

function rejectedSyncStatus(): SyncStatusDto {
  return structuredClone(syncStatusRejectedFixture) as unknown as SyncStatusDto;
}

/** The `none` credential state (no key saved yet, on any of the three destinations). */
function noKeySyncStatus(): SyncStatusDto {
  const base = freshSyncStatus();
  const none = { saved: false, lastFour: null, state: "none" };
  base.credential = { ...none };
  for (const row of base.destinations) row.credential = { ...none };
  if (base.garminImport !== null) base.garminImport.credential = { ...none };
  return base;
}

/** Sets one destination's credential record on a status DTO (issue 455/456). */
function setCredential(
  dto: SyncStatusDto,
  destination: "intervals" | "strava" | "garmin",
  state: "saved" | "rejected" | "none",
  lastFour: string | null
): SyncStatusDto {
  const record = { saved: state !== "none", lastFour, state };
  if (destination === "garmin") {
    if (dto.garminImport !== null) dto.garminImport.credential = { ...record };
    return dto;
  }
  if (destination === "strava") {
    const row = dto.destinations.find((entry) => entry.destination === "strava");
    if (row !== undefined) row.credential = { ...record };
    return dto;
  }
  dto.credential = { ...record };
  return dto;
}

function noLogPreview(): ConnectionLogPreviewDto {
  return { format: "json", rideId: null, entryCount: 0, suggestedFileName: null };
}

function writtenResult(overrides: Partial<ConnectionLogExportDto> = {}): ConnectionLogExportDto {
  return {
    format: "json",
    fileName: "2026-12-16_1800_connection-log.json",
    byteCount: 2214,
    entryCount: 14,
    place: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json",
    ...overrides
  };
}

function mountScreen(
  options: {
    wide?: boolean;
    store?: AthleteSettingsDto | (() => AthleteSettingsDto);
    failRead?: boolean;
    failSaveSettings?: boolean;
    failSaveMaxHr?: string;
    failEstimateMaxHr?: string;
    failSaveAthleteName?: string;
    /** Defer the save answer so the busy / stale-answer guards are testable. */
    deferSaveAthleteName?: boolean;
    retention?: RetentionStateDto;
    pendingReads?: boolean;
    /** UI-35: devices_state / connection_log_preview answers and failures. */
    devices?: DevicesDto;
    failDevices?: string;
    /** UI-46: the capability rows of the `diagnostics()` read (null = malformed) and its failure. */
    capabilities?: CapabilityRowDto[] | null;
    failDiagnostics?: string;
    connectionLog?: ConnectionLogPreviewDto;
    failConnectionLog?: string;
    /** UI-35: the connection-log export flow answers. */
    pickPath?: string | null;
    pickError?: string;
    deferPick?: boolean;
    exportLogResult?: ConnectionLogExportDto;
    failExportLog?: string;
    deferExportLog?: boolean;
    /** issue 344: the `sync_status()` read of the Sync card. */
    syncStatus?: SyncStatusDto;
    failSyncStatus?: string;
    /** Never resolve `sync_status` (the card stays hidden). */
    pendingSync?: boolean;
    /** Hold the `sync_status` answer until the test resolves `pendingSync`. */
    deferSync?: boolean;
    /** UI-42: the `restore_starter_workouts` answer and its failure. */
    starterAnswer?: StarterRestoreDto;
    failRestoreStarters?: string;
    deferRestoreStarters?: boolean;
  } = {}
): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const calls: Call[] = [];
  const headers: Array<{ title: string; subtitle: string }> = [];
  let store: AthleteSettingsDto =
    typeof options.store === "function" ? options.store() : (options.store ?? freshDto());
  const inner = createFixtureTransport("default");
  const deferredSave = {
    pending: [] as Array<{
      promise: Promise<AthleteSettingsDto>;
      resolve: (value: AthleteSettingsDto) => void;
      reject: (error: unknown) => void;
    }>,
    answer(): Promise<AthleteSettingsDto> {
      let resolve!: (value: AthleteSettingsDto) => void;
      let reject!: (error: unknown) => void;
      const promise = new Promise<AthleteSettingsDto>((res, rej) => {
        resolve = res;
        reject = rej;
      });
      this.pending.push({ promise, resolve, reject });
      return promise;
    }
  };
  const pendingPicks: Mounted["pendingPicks"] = [];
  const pendingExports: Mounted["pendingExports"] = [];
  const pendingSync: Mounted["pendingSync"] = [];
  const pendingStarter: Mounted["pendingStarter"] = [];
  const retentionDto: RetentionStateDto = options.retention ?? {
    policy: "keepForever",
    preview: { policy: "keepForever", rideCount: 0 }
  };

  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    switch (command) {
      case "athlete_settings":
        if (options.pendingReads === true) return new Promise<AthleteSettingsDto>(() => {});
        if (options.failRead === true) {
          return Promise.reject({ message: "store locked", retryable: true });
        }
        return Promise.resolve(structuredClone(store) as unknown as AthleteSettingsDto);
      case "retention_state":
        if (options.pendingReads === true) return new Promise<RetentionStateDto>(() => {});
        return Promise.resolve(structuredClone(retentionDto) as unknown as RetentionStateDto);
      case "devices_state":
        if (options.failDevices !== undefined) {
          return Promise.reject({ message: options.failDevices, retryable: false });
        }
        return Promise.resolve(
          structuredClone(options.devices ?? freshDevices()) as unknown as DevicesDto
        );
      case "diagnostics": {
        if (options.failDiagnostics !== undefined) {
          return Promise.reject({ message: options.failDiagnostics, retryable: false });
        }
        return Promise.resolve(
          freshDiagnostics(options.capabilities === undefined ? capabilityRows() : options.capabilities)
        );
      }
      case "connection_log_preview":
        if (options.failConnectionLog !== undefined) {
          return Promise.reject({ message: options.failConnectionLog, retryable: false });
        }
        return Promise.resolve(
          structuredClone(
            options.connectionLog ?? freshPreview()
          ) as unknown as ConnectionLogPreviewDto
        );
      case "sync_status": {
        if (options.failSyncStatus !== undefined) {
          return Promise.reject({ message: options.failSyncStatus, retryable: false });
        }
        if (options.pendingSync === true) return new Promise<SyncStatusDto>(() => {});
        if (options.deferSync === true) {
          return new Promise<SyncStatusDto>((resolve, reject) => {
            pendingSync.push({ resolve, reject });
          });
        }
        return Promise.resolve(
          structuredClone(options.syncStatus ?? freshSyncStatus()) as unknown as SyncStatusDto
        );
      }
      case "restore_starter_workouts": {
        if (options.failRestoreStarters !== undefined) {
          return Promise.reject({ message: options.failRestoreStarters, retryable: false });
        }
        if (options.deferRestoreStarters === true) {
          return new Promise<StarterRestoreDto>((resolve, reject) => {
            pendingStarter.push({ resolve, reject });
          });
        }
        return Promise.resolve(
          structuredClone(options.starterAnswer ?? starterAnswer()) as unknown as StarterRestoreDto
        );
      }
      case "pick_export_destination": {
        if (options.pickError !== undefined) {
          return Promise.reject({ message: options.pickError, retryable: false });
        }
        if (options.deferPick === true) {
          return new Promise<string | null>((resolve, reject) => {
            pendingPicks.push({ resolve, reject });
          });
        }
        return Promise.resolve(
          options.pickPath === undefined
            ? "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
            : options.pickPath
        );
      }
      case "export_connection_log": {
        if (options.failExportLog !== undefined) {
          return Promise.reject({ message: options.failExportLog, retryable: false });
        }
        if (options.deferExportLog === true) {
          return new Promise<ConnectionLogExportDto>((resolve, reject) => {
            pendingExports.push({ resolve, reject });
          });
        }
        return Promise.resolve(
          structuredClone(options.exportLogResult ?? writtenResult()) as unknown as ConnectionLogExportDto
        );
      }
      case "save_max_hr":
        if (options.failSaveMaxHr !== undefined) {
          return Promise.reject({ message: options.failSaveMaxHr, retryable: false });
        }
        store = measuredDto();
        return Promise.resolve(structuredClone(store) as unknown as AthleteSettingsDto);
      case "estimate_max_hr":
        if (options.failEstimateMaxHr !== undefined) {
          return Promise.reject({ message: options.failEstimateMaxHr, retryable: false });
        }
        store = estimatedDto();
        return Promise.resolve(structuredClone(store) as unknown as AthleteSettingsDto);
      case "save_settings":
        if (options.failSaveSettings === true) {
          return Promise.reject({ message: "disk full", retryable: false });
        }
        // Issue 461: the answer is the rebuilt athlete settings read (the
        // fixture: FTP 230 W, not default, power zones at 230 W) plus no
        // pre-ride check — Settings holds no selected workout.
        return Promise.resolve(
          structuredClone(saveSettingsFixture) as unknown as SaveSettingsAnswerDto
        );
      case "save_athlete_name": {
        if (options.failSaveAthleteName !== undefined) {
          return Promise.reject({ message: options.failSaveAthleteName, retryable: false });
        }
        const request = (args as { request?: { name?: string } } | undefined)?.request;
        const typed = typeof request?.name === "string" ? request.name : "";
        store = { ...store, athleteName: typed.trim() };
        const answer = structuredClone(store) as unknown as AthleteSettingsDto;
        if (options.deferSaveAthleteName === true) return deferredSave.answer();
        return Promise.resolve(answer);
      }
      default:
        return inner(command, args);
    }
  };
  setTransport(transport);

  const ctx: ScreenContext = {
    route: "settings",
    navigate: vi.fn(),
    wide: options.wide === true,
    setHeader: (title, subtitle) => headers.push({ title, subtitle })
  };
  Settings.mount(root, ctx);
  const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
  return {
    root,
    screen,
    calls,
    headers,
    pendingSaves: deferredSave.pending,
    pendingPicks,
    pendingExports,
    pendingSync,
    pendingStarter
  };
}

function setInput(input: HTMLInputElement | null | undefined, value: string): void {
  if (input === null || input === undefined) throw new Error("input missing");
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

function text(root: ParentNode, selector: string): string | null {
  return root.querySelector(selector)?.textContent ?? null;
}

/** The two pref-row masters a Settings row is built from (issue 497). */
type PrefRowElement = PrefRowPhone | PrefRowWide;

type CardRegion = "athlete-name" | "ftp" | "max-hr" | "power-zones" | "zones" | "backup";

type RowRegion =
  | "paired-devices"
  | "cluster"
  | "connection-log"
  | "retention"
  | "diagnostics"
  | "setup";

const SYNC_DESTINATIONS = ["intervals", "strava", "garmin"] as const;

function card(screen: ScreenSettings, region: CardRegion): SettingsCard {
  const element = screen.querySelector<SettingsCard>(`.sb-screen-settings__${region}`);
  if (element === null) throw new Error(`card missing: ${region}`);
  return element;
}

function row(screen: ScreenSettings, region: RowRegion): PrefRowElement {
  const element = screen.querySelector<PrefRowElement>(`.sb-screen-settings__${region}`);
  if (element === null) throw new Error(`row missing: ${region}`);
  return element;
}

/** One of the three SYNC rows, by destination, in `SYNC_PROVIDERS` order. */
function syncRow(
  screen: ScreenSettings,
  destination: (typeof SYNC_DESTINATIONS)[number]
): PrefRowElement {
  const element = screen.querySelector<PrefRowElement>(
    `.sb-screen-settings__sync-row[data-destination="${destination}"]`
  );
  if (element === null) throw new Error(`sync row missing: ${destination}`);
  return element;
}

/** The row's label text (phone or wide master). */
function rowLabel(element: PrefRowElement): string | null {
  return (
    element.querySelector(".sb-pref-row-phone__label, .sb-pref-row-wide__label")?.textContent ??
    null
  );
}

/** The row's value text (phone or wide master); "" when the value column is hidden. */
function rowValue(element: PrefRowElement): string | null {
  return (
    element.querySelector(".sb-pref-row-phone__value, .sb-pref-row-wide__value")?.textContent ??
    null
  );
}

/** The card's action button, or the row itself — a row IS the control. */
function cardAction(target: SettingsCard | PrefRowElement): HTMLElement {
  return target instanceof SettingsCard ? target.actionButton : target;
}

function form(screen: ScreenSettings): HTMLElement {
  const element = screen.querySelector<HTMLElement>("sb-dialog-form");
  if (element === null) throw new Error("DialogForm missing");
  return element;
}

function shells(screen: ScreenSettings): HTMLElement[] {
  return [...screen.querySelectorAll<HTMLElement>("sb-dialog-shell")];
}

function ftpInputOf(screen: ScreenSettings): HTMLInputElement {
  const input = screen.querySelector<HTMLInputElement>("sb-dialog-form input");
  if (input === null) throw new Error("FTP input missing");
  return input;
}

function athleteInputOf(screen: ScreenSettings): HTMLInputElement {
  const input = screen.querySelector<HTMLInputElement>(
    "sb-dialog-shell.sb-screen-settings__athlete-name-shell input"
  );
  if (input === null) throw new Error("athlete-name input missing");
  return input;
}

function dialogButton(screen: ScreenSettings, role: "primary" | "secondary"): HTMLElement {
  const selector = role === "primary" ? "sb-button-primary" : "sb-button-secondary";
  const element = form(screen).querySelector<HTMLElement>(`.sb-dialog-form__actions ${selector}`);
  if (element === null) throw new Error(`${role} button missing`);
  return element;
}

afterEach(() => {
  Settings.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("Settings formatting helpers", () => {
  it("labels the FTP caption and the max HR value/caption", () => {
    expect(ftpCaption(freshDto())).toBe("defaults to 200 W");
    expect(ftpCaption(measuredDto())).toBe("applies from the next segment boundary");

    expect(maxHrValue(freshDto())).toBe("Not set");
    expect(maxHrValue(measuredDto())).toBe("185");
    expect(maxHrCaption(freshDto())).toBe("");
    expect(maxHrCaption(measuredDto())).toBe("measured");
    expect(maxHrCaption(estimatedDto())).toBe("estimated ±10–12 bpm");
    // An unknown source word prints as-is (never a silent empty caption).
    expect(maxHrCaption({ maxHrBpm: 180, maxHrSource: "derived" })).toBe("derived");
    expect(maxHrCaption({ maxHrBpm: 180, maxHrSource: null })).toBe("");

    expect(FTP_MIN_W).toBe(150);
    expect(FTP_MAX_W).toBe(400);
    expect(FTP_STEP_W).toBe(5);
    expect(parseFtpW("200")).toBe(200);
    expect(parseFtpW(" 150 ")).toBe(150);
    expect(parseFtpW("300")).toBe(300);
    expect(parseFtpW("400")).toBe(400);
    expect(parseFtpW("149")).toBeNull();
    expect(parseFtpW("401")).toBeNull();
    expect(parseFtpW("200.5")).toBeNull();
    expect(parseFtpW("")).toBeNull();
    expect(parseFtpW("abc")).toBeNull();
  });

  it("labels the power-zone rows and the Sweet Spot band line", () => {
    expect(powerZoneName({ zone: "z1", name: "Active recovery" })).toBe("Z1 Active recovery");
    expect(powerZoneName({ zone: "z5", name: "VO₂max" })).toBe("Z5 VO₂max");
    // An unknown word prints as-is; an empty name keeps the word alone.
    expect(powerZoneName({ zone: "z9", name: "Sprint" })).toBe("z9 Sprint");
    expect(powerZoneName({ zone: "z3", name: "  " })).toBe("Z3");
    expect(powerZoneName({ zone: "", name: "Tempo" })).toBe("Tempo");
    // A malformed name falls back to the zone word alone.
    expect(powerZoneName({ zone: "z1", name: null as unknown as string })).toBe("Z1");
    expect(
      sweetSpotText({ name: "Sweet Spot", percentRange: "88–94 %", wattRange: "198–212 W" })
    ).toBe("Sweet Spot · 88–94 % · 198–212 W");
    expect(sweetSpotText({ name: "Sweet Spot", percentRange: "", wattRange: "198–212 W" })).toBe(
      "Sweet Spot · 198–212 W"
    );
    expect(sweetSpotText({ name: "", percentRange: "", wattRange: "" })).toBe("");
    // A malformed band field is dropped, never printed as a word.
    expect(
      sweetSpotText({
        name: "Sweet Spot",
        percentRange: null as unknown as string,
        wattRange: "198–212 W"
      })
    ).toBe("Sweet Spot · 198–212 W");
  });

  it("labels the three retention policies, the consequence and the confirmation", () => {
    expect(RETENTION_POLICIES).toEqual(["keepForever", "months12", "months6"]);
    expect(retentionPolicyLabel("keepForever")).toBe("Keep raw forever");
    expect(retentionPolicyLabel("months12")).toBe("12 months");
    expect(retentionPolicyLabel("months6")).toBe("6 months");
    expect(retentionPolicyCaption("keepForever")).toBe("The default. Nothing is ever deleted.");
    expect(retentionPolicyCaption("months12")).toBe("Keeps the last 12 months of raw rides.");
    expect(retentionPolicyCaption("months6")).toBe("Keeps the last 6 months of raw rides.");
    expect(retentionConsequence("keepForever", 0)).toBe("0 rides · nothing to delete");
    expect(retentionConsequence("months12", 2)).toBe("2 rides older than 12 months");
    expect(retentionConsequence("months12", 1)).toBe("1 ride older than 12 months");
    expect(retentionConsequence("months6", 1)).toBe("1 ride older than 6 months");
    expect(retentionConsequence("months6", -3)).toBe("0 rides older than 6 months");
    expect(retentionConsequence("months12", Number.NaN)).toBe("0 rides older than 12 months");
    expect(retentionDialogTitle(0)).toBe("Delete 0 rides?");
    expect(retentionDialogTitle(1)).toBe("Delete 1 ride?");
    expect(retentionDialogTitle(30)).toBe("Delete 30 rides?");
    expect(retentionDialogPrimary(1)).toBe("Delete 1 ride");
    expect(retentionDialogPrimary(30)).toBe("Delete 30 rides");
    expect(SETTINGS_ACTIONS.retry).toBe("retry");

    // Athlete name card/helper copy (operator request 2026-12-20).
    expect(athleteNameValue(freshDto())).toBe("Not set");
    expect(athleteNameValue({ athleteName: "Ada Lovelace" })).toBe("Ada Lovelace");
    expect(athleteNameValue({ athleteName: "  Ada Lovelace  " })).toBe("Ada Lovelace");
    expect(athleteNameValue({ athleteName: "   " })).toBe("Not set");
    // A malformed read (no string) falls back to the `Not set` state safely.
    expect(athleteNameValue({ athleteName: null as unknown as string })).toBe("Not set");
    expect(athleteNameCaption(freshDto())).toBe("");
    expect(athleteNameCaption({ athleteName: "Ada Lovelace" })).toBe(
      "shown in the navigation rail"
    );
    expect(athleteNameCaption({ athleteName: null as unknown as string })).toBe("");
    expect(ATHLETE_NAME_MAX_CHARS).toBe(40);
    expect(athleteNameValid("")).toBe(true);
    expect(athleteNameValid("  Ada Lovelace  ")).toBe(true);
    expect(athleteNameValid("a".repeat(ATHLETE_NAME_MAX_CHARS))).toBe(true);
    expect(athleteNameValid("a".repeat(ATHLETE_NAME_MAX_CHARS + 1))).toBe(false);
    expect(athleteNameValid("Ada\nLovelace")).toBe(false);
    expect(athleteNameValid("Ada\tLovelace")).toBe(false);
  });
});

describe("SettingsCard — the one card template", () => {
  it("renders a bare card with every slot hidden and fills it from props", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const element = document.createElement("sb-settings-card") as SettingsCard;
    host.append(element);
    await flush();
    expect(element.classList.contains("sb-settings-card")).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__label")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__caption")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);

    element.applyProps({
      label: "FTP",
      value: "200",
      unit: "W",
      caption: "defaults to 200 W",
      actionLabel: "Edit",
      actionName: "editFtp"
    });
    await flush();
    expect(element.getAttribute("label")).toBe("FTP");
    expect(element.querySelector(".sb-settings-card__label")?.textContent).toBe("FTP");
    expect(text(element, ".sb-settings-card__number")).toBe("200");
    expect(text(element, ".sb-settings-card__unit")).toBe("W");
    expect(element.querySelector<HTMLElement>(".sb-settings-card__unit")?.hidden).toBe(false);
    expect(text(element, ".sb-settings-card__caption")).toBe("defaults to 200 W");
    const button = element.actionButton;
    expect(element.actionLabel).toBe("Edit");
    expect(button.getAttribute("label")).toBe("Edit");
    expect(button.getAttribute("action")).toBe("editFtp");

    // Re-applying the same values is a no-op; the card stays filled.
    element.applyProps({ value: "200", unit: "W", caption: "defaults to 200 W" });
    await flush();
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(false);

    // muted toggles the `Not set` state and reflects the attribute.
    element.muted = true;
    await flush();
    expect(element.hasAttribute("muted")).toBe(true);
    element.muted = true;
    await flush();
    expect(element.hasAttribute("muted")).toBe(true);
    element.muted = false;
    await flush();
    expect(element.hasAttribute("muted")).toBe(false);

    // Clearing the props hides them; an empty action name drops the attribute.
    element.applyProps({
      label: "",
      value: "",
      unit: "",
      caption: "",
      actionLabel: "",
      actionName: ""
    });
    await flush();
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);
    expect(element.actionButton.hasAttribute("action")).toBe(false);

    // Attributes written from outside flow through the property setters.
    element.setAttribute("action-name", "openThing");
    element.setAttribute("muted", "");
    await flush();
    expect(element.actionName).toBe("openThing");
    expect(element.muted).toBe(true);

    // The body slot survives a render (render never clears it).
    const slot = element.bodySlot;
    const child = document.createElement("span");
    child.textContent = "bands";
    slot.append(child);
    element.applyProps({ value: "7" });
    await flush();
    expect(element.bodySlot.contains(child)).toBe(true);
    expect(element.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(false);

    // Issue 497: the title is an `h3` (15/600) — never a second SectionLabel
    // overline; the `lines` / `credential-state` props are gone with the Sync card.
    const title = element.querySelector<HTMLElement>(".sb-settings-card__label");
    expect(title?.tagName).toBe("H3");
    expect(element.querySelector("sb-section-label")).toBeNull();
    expect(element.hasAttribute("credential-state")).toBe(false);
    expect(element.querySelector(".sb-settings-card__line")).toBeNull();
  });

  it("emits its action button's sb-action", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const element = document.createElement("sb-settings-card") as SettingsCard;
    host.append(element);
    element.applyProps({ actionLabel: "Change…", actionName: "editRetention" });
    await flush();
    const seen: unknown[] = [];
    host.addEventListener("sb-action", (event) => seen.push((event as CustomEvent).detail));
    click(element.actionButton);
    expect(seen).toEqual([{ name: "editRetention" }]);
  });
});

describe("Settings hub: five sections, six cards and nine rows (fresh store)", () => {
  it("reads athlete_settings + retention_state + devices_state + connection_log_preview + diagnostics + sync_status once and renders the five sections", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    expect(mounted.calls.filter((call) => call.command === "athlete_settings")).toHaveLength(1);
    expect(mounted.calls.filter((call) => call.command === "retention_state")).toHaveLength(1);
    expect(mounted.calls.filter((call) => call.command === "devices_state")).toHaveLength(1);
    // UI-46: the one capability read for the Devices row's BLE statement.
    expect(mounted.calls.filter((call) => call.command === "diagnostics")).toHaveLength(1);
    const previews = mounted.calls.filter((call) => call.command === "connection_log_preview");
    expect(previews).toHaveLength(1);
    expect(previews[0]?.args).toEqual({ format: "json" });
    // issue 344: the Sync rows read `sync_status()` once, on its own request.
    expect(mounted.calls.filter((call) => call.command === "sync_status")).toHaveLength(1);
    expect(screen.getAttribute("data-route")).toBe("settings");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.clusterInfo?.paired).toHaveLength(1);
    expect(screen.clusterReadFailed).toBe(false);

    const header = screen.querySelector("sb-screen-header-phone");
    expect(header?.querySelector("h1")?.textContent).toBe(t("screens.settings.title"));
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__back")?.hidden
    ).toBe(false);
    expect(
      header?.querySelector<HTMLButtonElement>(".sb-screen-header-phone__action")?.hidden
    ).toBe(true);

    // Issue 497: five labelled sections in the drawn order, each one a
    // SectionLabel (`h2`) with the section's aria-labelledby pointing at it.
    const sections = [...screen.querySelectorAll<HTMLElement>("section.sb-screen-settings__section")];
    expect(sections.map((section) => section.getAttribute("data-section"))).toEqual([
      "athlete",
      "devices",
      "sync",
      "privacy",
      "app"
    ]);
    expect(
      sections.map((section) => {
        const label = section.querySelector("sb-section-label");
        expect(label?.id).toBe(section.getAttribute("aria-labelledby"));
        return label?.querySelector("h2")?.textContent;
      })
    ).toEqual(["Athlete", "Devices", "Sync", "Privacy & data", "App"]);
    for (const section of sections) expect(section.hidden).toBe(false);

    // ATHLETE: the five cards of one template, each title an `h3` 15/600; the
    // whole hub carries six cards (five ATHLETE + Backup & restore).
    const athlete = sections[0] as HTMLElement;
    const cards = [...athlete.querySelectorAll<SettingsCard>("sb-settings-card")];
    expect(
      cards.map((element) =>
        [...element.classList].find((name) => name.startsWith("sb-screen-settings__"))
      )
    ).toEqual([
      "sb-screen-settings__athlete-name",
      "sb-screen-settings__ftp",
      "sb-screen-settings__max-hr",
      "sb-screen-settings__power-zones",
      "sb-screen-settings__zones"
    ]);
    expect(screen.querySelectorAll("sb-settings-card")).toHaveLength(6);
    for (const element of screen.querySelectorAll<SettingsCard>("sb-settings-card")) {
      expect(element.hasAttribute("role")).toBe(false);
      expect(element.hasAttribute("tabindex")).toBe(false);
      expect(element.querySelector(".sb-settings-card__label")?.tagName).toBe("H3");
      expect(element.querySelector("sb-section-label")).toBeNull();
    }
    expect(screen.querySelector("sb-settings-card input")).toBeNull();
    expect(screen.querySelector("sb-settings-card sb-stepper")).toBeNull();
    expect(screen.querySelector("sb-pref-row")).toBeNull();
    expect(screen.textContent ?? "").not.toContain("Scale");
    expect(screen.textContent ?? "").not.toContain("Control mode");

    // 1. Athlete name card: no default — `Not set`, muted, no caption.
    const athleteCard = card(screen, "athlete-name");
    expect(text(athleteCard, ".sb-settings-card__label")).toBe("Athlete name");
    expect(text(athleteCard, ".sb-settings-card__number")).toBe("Not set");
    expect(athleteCard.querySelector<HTMLElement>(".sb-settings-card__caption")?.hidden).toBe(true);
    expect(athleteCard.hasAttribute("muted")).toBe(true);
    expect(cardAction(athleteCard).getAttribute("label")).toBe("Edit");
    expect(cardAction(athleteCard).getAttribute("action")).toBe(SETTINGS_ACTIONS.editAthleteName);

    // 2. FTP card.
    const ftp = card(screen, "ftp");
    expect(text(ftp, ".sb-settings-card__label")).toBe("FTP");
    expect(text(ftp, ".sb-settings-card__number")).toBe("200");
    expect(text(ftp, ".sb-settings-card__unit")).toBe("W");
    expect(text(ftp, ".sb-settings-card__caption")).toBe("defaults to 200 W");
    expect(cardAction(ftp).getAttribute("label")).toBe("Edit");
    expect(cardAction(ftp).getAttribute("action")).toBe(SETTINGS_ACTIONS.editFtp);

    // 2. Max heart rate card (no default: `Not set`, muted, no unit/caption).
    const maxHr = card(screen, "max-hr");
    expect(text(maxHr, ".sb-settings-card__label")).toBe("Max heart rate");
    expect(text(maxHr, ".sb-settings-card__number")).toBe("Not set");
    expect(maxHr.querySelector<HTMLElement>(".sb-settings-card__unit")?.hidden).toBe(true);
    expect(maxHr.querySelector<HTMLElement>(".sb-settings-card__caption")?.hidden).toBe(true);
    expect(maxHr.hasAttribute("muted")).toBe(true);
    expect(cardAction(maxHr).getAttribute("label")).toBe("Edit");
    expect(cardAction(maxHr).getAttribute("action")).toBe(SETTINGS_ACTIONS.editMaxHr);

    // 3. Power zones card: the seven ANA-11 zones one under another + Sweet
    //    Spot band line, display only, no empty state (the FTP always exists).
    const power = card(screen, "power-zones");
    expect(text(power, ".sb-settings-card__label")).toBe("Power zones");
    expect(power.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);
    const powerRows = [...power.querySelectorAll<HTMLElement>(".sb-screen-settings__power-row")];
    expect(powerRows.map((row) => row.getAttribute("data-zone"))).toEqual([
      "z1",
      "z2",
      "z3",
      "z4",
      "z5",
      "z6",
      "z7"
    ]);
    expect(
      powerRows.map((row) => row.querySelector(".sb-screen-settings__power-name")?.textContent)
    ).toEqual([
      "Z1 Active recovery",
      "Z2 Endurance",
      "Z3 Tempo",
      "Z4 Threshold",
      "Z5 VO₂max",
      "Z6 Anaerobic",
      "Z7 Neuromuscular"
    ]);
    expect(
      powerRows.map((row) => row.querySelector(".sb-screen-settings__power-pct")?.textContent)
    ).toEqual([
      "< 56 %",
      "56–75 %",
      "76–90 %",
      "91–105 %",
      "106–120 %",
      "121–150 %",
      "> 150 %"
    ]);
    expect(
      powerRows.map((row) => row.querySelector(".sb-screen-settings__power-watts")?.textContent)
    ).toEqual([
      "< 112 W",
      "112–150 W",
      "152–180 W",
      "182–210 W",
      "212–240 W",
      "242–300 W",
      "> 300 W"
    ]);
    expect(text(power, ".sb-screen-settings__sweet-spot")).toBe(
      "Sweet Spot · 88–94 % · 176–188 W"
    );
    expect(power.querySelector<HTMLElement>(".sb-screen-settings__sweet-spot")?.hidden).toBe(false);
    expect(power.querySelector(".sb-screen-settings__sweet-spot")?.getAttribute("data-band")).toBe(
      "ss"
    );
    // The Sweet Spot band is a named band line, never an eighth zone row.
    expect(powerRows).toHaveLength(7);

    // 4. Heart-rate zones card: display only, the hint without a max HR.
    const zones = card(screen, "zones");
    expect(text(zones, ".sb-settings-card__label")).toBe("Heart-rate zones");
    expect(text(zones, ".sb-screen-settings__zones-empty")).toBe("Set max heart rate first");
    expect(zones.querySelector<HTMLElement>(".sb-screen-settings__zones-empty")?.hidden).toBe(
      false
    );
    expect(zones.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
    expect(zones.querySelector(".sb-screen-settings__bands")).toBeNull();
    expect(zones.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);

    // 5. DEVICES: three pref rows in the drawn order; the row is the control.
    const devices = sections[1] as HTMLElement;
    const deviceRows = [...devices.querySelectorAll<PrefRowElement>("sb-pref-row-phone")];
    expect(deviceRows).toHaveLength(3);
    expect(deviceRows.map(rowLabel)).toEqual(["Paired devices", "Cluster", "Connection log"]);
    expect(deviceRows.map(rowValue)).toEqual([
      "3 paired · BLE available",
      "1 paired · 1 connected",
      "14 entries · 16 Dec"
    ]);
    expect(deviceRows.map((element) => element.getAttribute("action"))).toEqual([
      SETTINGS_ACTIONS.openDevices,
      SETTINGS_ACTIONS.openCluster,
      SETTINGS_ACTIONS.openConnectionLog
    ]);
    for (const element of deviceRows) {
      expect(element.getAttribute("role")).toBe("button");
      expect(element.getAttribute("tabindex")).toBe("0");
      expect(element.querySelector(".sb-pref-row-phone__chevron")?.textContent).toBe("›");
      expect(element.querySelector(".sb-pref-row-phone__rule")).not.toBeNull();
    }
    // Only the last visible row of a group carries no divider.
    expect(deviceRows.map((element) => element.hasAttribute("data-last"))).toEqual([
      false,
      false,
      true
    ]);

    // 6. SYNC: one row per destination in SYNC_PROVIDERS order, in the Sync
    //    screen's own credential words, with its own state word.
    const sync = sections[2] as HTMLElement;
    const syncRows = [...sync.querySelectorAll<PrefRowElement>("sb-pref-row-phone")];
    expect(syncRows.map(rowLabel)).toEqual(["Intervals.icu", "Strava", "Garmin Connect"]);
    expect(syncRows.map(rowValue)).toEqual(["••••", "••••", "••••"]);
    expect(syncRows.map((element) => element.getAttribute("data-destination"))).toEqual([
      "intervals",
      "strava",
      "garmin"
    ]);
    expect(syncRows.map((element) => element.getAttribute("data-credential-state"))).toEqual([
      "saved",
      "saved",
      "saved"
    ]);
    expect(syncRows.map((element) => element.getAttribute("action"))).toEqual([
      SETTINGS_ACTIONS.openSync,
      SETTINGS_ACTIONS.openSync,
      SETTINGS_ACTIONS.openSync
    ]);
    expect(text(sync, ".sb-screen-settings__note")).toBe("nothing is uploaded until you connect");
    expect(sync.querySelector<HTMLElement>(".sb-screen-settings__note")?.hidden).toBe(false);

    // 7. PRIVACY & DATA: the Retention row over the Backup & restore card.
    const privacy = sections[3] as HTMLElement;
    const retention = row(screen, "retention");
    expect(rowLabel(retention)).toBe("Retention");
    expect(rowValue(retention)).toBe("Keep raw forever");
    expect(retention.getAttribute("action")).toBe(SETTINGS_ACTIONS.editRetention);
    expect(retention.hasAttribute("data-last")).toBe(true);
    expect(privacy.querySelector(".sb-screen-settings__delete-old")).toBeNull();

    // UI-42: the Backup & restore card (DATA-10, WKT-25) — the three
    // actions in the card's body slot (the card's own action slot stays
    // hidden), the DSN-06 caption, no counts line before the first call.
    const backup = card(screen, "backup");
    expect(backup.hidden).toBe(false);
    expect(text(backup, ".sb-settings-card__label")).toBe("Backup & restore");
    expect(text(backup, ".sb-settings-card__caption")).toBe(
      "A replica is not a backup: a deletion replicates."
    );
    expect(backup.querySelector<HTMLElement>(".sb-settings-card__value")?.hidden).toBe(true);
    expect(backup.querySelector<HTMLElement>(".sb-settings-card__action")?.hidden).toBe(true);
    const backupButtons = [
      ...backup.querySelectorAll<HTMLElement>(".sb-screen-settings__backup-action")
    ];
    expect(backupButtons.map((button) => button.getAttribute("label"))).toEqual([
      "Back up now",
      "Restore…",
      "Restore starter workouts"
    ]);
    expect(backupButtons.map((button) => button.getAttribute("action"))).toEqual([
      SETTINGS_ACTIONS.backupNow,
      SETTINGS_ACTIONS.restoreBackup,
      SETTINGS_ACTIONS.restoreStarters
    ]);
    expect(backup.querySelector<HTMLElement>(".sb-screen-settings__starter-status")?.hidden).toBe(
      true
    );
    expect(backup.querySelector<HTMLElement>(".sb-screen-settings__starter-error")?.hidden).toBe(
      true
    );
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();

    // 8. APP: the Diagnostics and Setup rows (no value column).
    const app = sections[4] as HTMLElement;
    const appRows = [...app.querySelectorAll<PrefRowElement>("sb-pref-row-phone")];
    expect(appRows.map(rowLabel)).toEqual(["Diagnostics", "Setup"]);
    expect(appRows.map((element) => element.getAttribute("action"))).toEqual([
      SETTINGS_ACTIONS.openDiagnostics,
      SETTINGS_ACTIONS.openSetup
    ]);
    // Each row hides the empty value column; the last row carries no divider.
    for (const element of appRows) {
      expect(element.querySelector<HTMLElement>(".sb-pref-row-phone__value")?.hidden).toBe(true);
      expect(element.querySelector<HTMLElement>(".sb-pref-row-phone__value")?.textContent).toBe("");
    }
    expect(appRows.map((element) => element.hasAttribute("data-last"))).toEqual([false, true]);

    // No dialog is attached while nothing is open.
    expect(shells(screen)).toHaveLength(0);

    // The operator's Feature-Creep cut (2026-12-24): no OUTBOUND switch row,
    // no duplicated Sync entry, no storage facts and no schema/version row.
    const words = (screen.textContent ?? "").toLowerCase();
    for (const word of ["signals", "permissions", "outbound", "schema", "migrated", "roll back"]) {
      expect(words).not.toContain(word);
    }
    for (const word of [
      "ride upload",
      "planned workouts",
      "templates",
      "rides stored",
      "storage"
    ]) {
      expect(words).not.toContain(word);
    }
    expect(screen.querySelectorAll(".sb-screen-settings__sync-row")).toHaveLength(3);
    expect(screen.querySelectorAll('[action="openSync"]')).toHaveLength(3);
    expect(screen.querySelector("sb-toggle-row")).toBeNull();
    expect(screen.querySelectorAll(".sb-toggle-row")).toHaveLength(0);

    // The version line closes the screen.
    const footer = screen.querySelector<HTMLElement>(".sb-screen-settings__footer");
    expect(footer?.tagName).toBe("FOOTER");
    expect(footer?.textContent).toBe(`StatsBiker ${t("app.footer.version")} ${APP_VERSION}`);
    expect(screen.querySelector(".sb-screen-settings__body")?.lastElementChild).toBe(footer);
  });

  it("renders the stored measured max HR with the five compact HrZoneRow bands", async () => {
    const mounted = mountScreen({ store: measuredDto() });
    await flush();
    const screen = mounted.screen;

    const ftp = card(screen, "ftp");
    expect(text(ftp, ".sb-settings-card__number")).toBe("225");
    expect(text(ftp, ".sb-settings-card__caption")).toBe(
      "applies from the next segment boundary"
    );

    const maxHr = card(screen, "max-hr");
    expect(text(maxHr, ".sb-settings-card__number")).toBe("185");
    expect(maxHr.querySelector<HTMLElement>(".sb-settings-card__unit")?.hidden).toBe(false);
    expect(text(maxHr, ".sb-settings-card__unit")).toBe("bpm");
    expect(text(maxHr, ".sb-settings-card__caption")).toBe("measured");
    expect(maxHr.hasAttribute("muted")).toBe(false);

    const rows = [...screen.querySelectorAll("sb-hr-zone-row")];
    expect(rows).toHaveLength(5);
    expect(rows.map((row) => row.getAttribute("data-zone-index"))).toEqual([
      "1",
      "2",
      "3",
      "4",
      "5"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__name")?.textContent)).toEqual([
      "Z1",
      "Z2",
      "Z3",
      "Z4",
      "Z5"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__pct")?.textContent)).toEqual([
      "50–60 %",
      "60–70 %",
      "70–80 %",
      "80–90 %",
      "90–100 %"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__range")?.textContent)).toEqual([
      "93–111 bpm",
      "111–130 bpm",
      "130–148 bpm",
      "148–167 bpm",
      "167–185 bpm"
    ]);
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__zones-empty")?.hidden).toBe(
      true
    );
    // The power zones follow the stored FTP (225 W): the same seven rows,
    // watt ranges derived from 225 W.
    const powerRows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-settings__power-row")];
    expect(powerRows).toHaveLength(7);
    expect(
      powerRows.map((row) => row.querySelector(".sb-screen-settings__power-watts")?.textContent)
    ).toEqual([
      "< 126 W",
      "126–169 W",
      "171–203 W",
      "205–236 W",
      "239–270 W",
      "272–338 W",
      "> 338 W"
    ]);
    expect(text(screen, ".sb-screen-settings__sweet-spot")).toBe(
      "Sweet Spot · 88–94 % · 198–212 W"
    );
  });

  it("renders the stored estimated max HR caption and a null hrZones list safely", async () => {
    const store = estimatedDto();
    (store as unknown as { hrZones: unknown }).hrZones = null;
    const mounted = mountScreen({ store });
    await flush();
    expect(text(mounted.screen, ".sb-screen-settings__max-hr .sb-settings-card__caption")).toBe(
      "estimated ±10–12 bpm"
    );
    expect(mounted.screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
    expect(text(mounted.screen, ".sb-screen-settings__zones-empty")).toBe(
      "Set max heart rate first"
    );
  });

  it("shows one stored value on the wide composition with both zone lists vertical", async () => {
    const mounted = mountScreen({ wide: true, store: measuredDto() });
    await flush();
    const screen = mounted.screen;

    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(mounted.headers).toContainEqual({ title: "Settings", subtitle: "" });

    expect(text(screen, ".sb-screen-settings__ftp .sb-settings-card__number")).toBe("225");
    expect(text(screen, ".sb-screen-settings__max-hr .sb-settings-card__number")).toBe("185");
    // Wide: the same neutral HrZoneRow band list as the phone (one under
    // another, never the old five columns) and the seven power-zone rows.
    const rows = [...screen.querySelectorAll("sb-hr-zone-row")];
    expect(rows).toHaveLength(5);
    expect(rows.map((row) => row.getAttribute("data-zone-index"))).toEqual([
      "1",
      "2",
      "3",
      "4",
      "5"
    ]);
    expect(rows.map((row) => row.querySelector(".sb-hr-zone-row__pct")?.textContent)).toEqual([
      "50–60 %",
      "60–70 %",
      "70–80 %",
      "80–90 %",
      "90–100 %"
    ]);
    expect(rows[0]?.querySelector(".sb-hr-zone-row__range")?.textContent).toBe("93–111 bpm");
    expect(screen.querySelector(".sb-screen-settings__band")).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-settings__power-row")).toHaveLength(7);
    expect(text(screen, ".sb-screen-settings__sweet-spot")).toBe(
      "Sweet Spot · 88–94 % · 198–212 W"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__zones-empty")?.hidden).toBe(
      true
    );
  });

  it("keeps both zone lists on both compositions when the layout changes", async () => {
    const mounted = mountScreen({ store: measuredDto() });
    await flush();
    const screen = mounted.screen;
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
    expect(screen.querySelectorAll(".sb-screen-settings__power-row")).toHaveLength(7);

    expect(screen.querySelectorAll("sb-pref-row-phone")).toHaveLength(9);
    expect(screen.querySelectorAll("sb-pref-row-wide")).toHaveLength(0);

    screen.setAttribute("data-layout", "wide");
    screen.dto = measuredDto();
    await flush();
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
    expect(screen.querySelectorAll(".sb-screen-settings__power-row")).toHaveLength(7);
    expect(screen.querySelector(".sb-screen-settings__band")).toBeNull();
    // Issue 497: the layout switch rebuilds the nine rows on the wide master.
    expect(screen.querySelectorAll("sb-pref-row-phone")).toHaveLength(0);
    expect(screen.querySelectorAll("sb-pref-row-wide")).toHaveLength(9);
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");
    expect(screen.querySelectorAll(".sb-screen-settings__sync-row")).toHaveLength(3);

    screen.setAttribute("data-layout", "compact");
    screen.dto = measuredDto();
    await flush();
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
    expect(screen.querySelectorAll(".sb-screen-settings__power-row")).toHaveLength(7);
    expect(screen.querySelectorAll("sb-pref-row-phone")).toHaveLength(9);
    expect(screen.querySelectorAll("sb-pref-row-wide")).toHaveLength(0);
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");
  });

  it("keeps a null powerZones list and null sweetSpot safe", async () => {
    const store = measuredDto();
    (store as unknown as { powerZones: unknown }).powerZones = null;
    (store as unknown as { sweetSpot: unknown }).sweetSpot = null;
    const mounted = mountScreen({ store });
    await flush();
    expect(mounted.screen.querySelectorAll(".sb-screen-settings__power-row")).toHaveLength(0);
    expect(
      mounted.screen.querySelector<HTMLElement>(".sb-screen-settings__sweet-spot")?.hidden
    ).toBe(true);
    // The HR zones card is unaffected.
    expect(mounted.screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
  });

  it("keeps the Retention row hidden until the retention state arrives", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const screen = mounted.screen;
    expect(screen.dto).toBeNull();
    Settings.update(measuredDto());
    await flush();
    // With the dto delivered but no retention state the Retention row stays
    // hidden (the PRIVACY & DATA section keeps standing for its Backup card).
    expect(row(screen, "retention").hidden).toBe(true);
    expect(rowValue(row(screen, "retention"))).toBe("");
    expect(screen.querySelector<HTMLElement>('[data-section="privacy"]')?.hidden).toBe(false);
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
  });
});

describe("Athlete name dialog", () => {
  it("shows the stored name on the card and opens the dialog with it, focused", async () => {
    const store = freshDto();
    store.athleteName = "Ada Lovelace";
    const mounted = mountScreen({ store });
    await flush();
    const screen = mounted.screen;

    const athleteCard = card(screen, "athlete-name");
    expect(text(athleteCard, ".sb-settings-card__number")).toBe("Ada Lovelace");
    expect(athleteCard.hasAttribute("muted")).toBe(false);
    expect(text(athleteCard, ".sb-settings-card__caption")).toBe("shown in the navigation rail");

    click(cardAction(athleteCard));
    await flush();
    expect(screen.openDialog).toBe("athleteName");
    expect(shells(screen)).toHaveLength(1);
    const dialog = form(screen);
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe("Athlete name");
    expect(dialog.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(dialogButton(screen, "primary").getAttribute("label")).toBe("Save");
    expect(dialogButton(screen, "secondary").getAttribute("label")).toBe("Cancel");

    const input = athleteInputOf(screen);
    expect(input.type).toBe("text");
    expect(input.value).toBe("Ada Lovelace");
    expect(input.maxLength).toBe(ATHLETE_NAME_MAX_CHARS);
    expect(input.getAttribute("aria-label")).toBe("Athlete name");
    expect(text(dialog, ".sb-screen-settings__hint")).toBe(
      "up to 40 characters · leave empty to show no name"
    );
    expect(
      dialog.querySelector<HTMLElement>(".sb-screen-settings__error-text")?.hidden
    ).toBe(true);
    expect(document.activeElement).toBe(input);
    expect(mounted.calls.filter((call) => call.command === "save_athlete_name")).toHaveLength(0);
  });

  it("saves through save_athlete_name, re-renders the card and tells the shell the new name", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    const emitted: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      // Only re-emits on the host itself belong to the screen; the card's
      // action carries the action name only.
      if (event.target === screen) {
        emitted.push((event as CustomEvent).detail as Record<string, unknown>);
      }
    });

    click(cardAction(card(screen, "athlete-name")));
    await flush();
    expect(athleteInputOf(screen).value).toBe("");
    setInput(athleteInputOf(screen), "  Ada Lovelace  ");
    click(dialogButton(screen, "primary"));
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_athlete_name");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ request: { name: "  Ada Lovelace  " } });
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);

    const athleteCard = card(screen, "athlete-name");
    expect(text(athleteCard, ".sb-settings-card__number")).toBe("Ada Lovelace");
    expect(athleteCard.hasAttribute("muted")).toBe(false);
    expect(text(athleteCard, ".sb-settings-card__caption")).toBe("shown in the navigation rail");
    expect(document.activeElement).toBe(cardAction(athleteCard));
    expect(emitted).toEqual([
      { name: SETTINGS_ACTIONS.athleteNameChanged, athleteName: "Ada Lovelace" }
    ]);
  });

  it("clears the name when saved empty — `Not set` again and the shell told an empty name", async () => {
    const store = freshDto();
    store.athleteName = "Ada Lovelace";
    const mounted = mountScreen({ store });
    await flush();
    const screen = mounted.screen;
    const emitted: Array<Record<string, unknown>> = [];
    screen.addEventListener("sb-action", (event) => {
      if (event.target === screen) {
        emitted.push((event as CustomEvent).detail as Record<string, unknown>);
      }
    });

    click(cardAction(card(screen, "athlete-name")));
    await flush();
    setInput(athleteInputOf(screen), "");
    click(dialogButton(screen, "primary"));
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_athlete_name");
    expect(saves[0]?.args).toEqual({ request: { name: "" } });
    const athleteCard = card(screen, "athlete-name");
    expect(text(athleteCard, ".sb-settings-card__number")).toBe("Not set");
    expect(athleteCard.hasAttribute("muted")).toBe(true);
    expect(athleteCard.querySelector<HTMLElement>(".sb-settings-card__caption")?.hidden).toBe(true);
    expect(emitted).toEqual([
      { name: SETTINGS_ACTIONS.athleteNameChanged, athleteName: "" }
    ]);
  });

  it("refuses an over-long name or a line break inline and sends nothing", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "athlete-name")));
    await flush();

    for (const invalid of ["a".repeat(ATHLETE_NAME_MAX_CHARS + 1), "Ada\tLovelace"]) {
      setInput(athleteInputOf(screen), invalid);
      click(dialogButton(screen, "primary"));
      await flush();
      expect(screen.openDialog).toBe("athleteName");
      expect(screen.athleteNameError).toBe(t("screens.settings.athleteNameDialog.invalid"));
      const error = form(screen).querySelector<HTMLElement>(".sb-screen-settings__error-text");
      expect(error?.hidden).toBe(false);
      expect(error?.textContent).toBe(t("screens.settings.athleteNameDialog.invalid"));
    }
    expect(mounted.calls.filter((call) => call.command === "save_athlete_name")).toHaveLength(0);

    // Typing again clears the inline message and hides it.
    setInput(athleteInputOf(screen), "Ada Lovelace");
    const error = form(screen).querySelector<HTMLElement>(".sb-screen-settings__error-text");
    expect(error?.hidden).toBe(true);
    expect(screen.athleteNameError).toBeNull();
  });

  it("shows the core's message and keeps the dialog open when the save fails", async () => {
    const mounted = mountScreen({ failSaveAthleteName: "name refused" });
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "athlete-name")));
    await flush();
    setInput(athleteInputOf(screen), "Ada Lovelace");
    click(dialogButton(screen, "primary"));
    await flush();

    expect(screen.openDialog).toBe("athleteName");
    expect(screen.athleteNameError).toBe("Could not save the name (name refused)");
    expect(text(form(screen), ".sb-screen-settings__error-text")).toBe(
      "Could not save the name (name refused)"
    );
    expect(text(card(screen, "athlete-name"), ".sb-settings-card__number")).toBe("Not set");
  });

  it("closes on Cancel, Escape and the scrim without saving; focus returns to the card", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    // Cancel button.
    click(cardAction(card(screen, "athlete-name")));
    await flush();
    setInput(athleteInputOf(screen), "Ada Lovelace");
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    expect(text(card(screen, "athlete-name"), ".sb-settings-card__number")).toBe("Not set");
    expect(document.activeElement).toBe(cardAction(card(screen, "athlete-name")));

    // Escape from the field.
    click(cardAction(card(screen, "athlete-name")));
    await flush();
    setInput(athleteInputOf(screen), "Ada Lovelace");
    press(athleteInputOf(screen), "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(screen.athleteNameError).toBeNull();

    // Scrim tap: DialogShell emits its dismiss name (the Cancel action).
    click(cardAction(card(screen, "athlete-name")));
    await flush();
    emitAction(screen.querySelector("sb-dialog-shell"), {
      name: SETTINGS_ACTIONS.athleteNameCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_athlete_name")).toHaveLength(0);

    // A Cancel while no dialog is open is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.athleteNameCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();
  });

  it("sends one command for a fast double press and drops a late answer after a fresh read", async () => {
    const mounted = mountScreen({ deferSaveAthleteName: true });
    await flush();
    const screen = mounted.screen;

    click(cardAction(card(screen, "athlete-name")));
    await flush();
    setInput(athleteInputOf(screen), "Ada Lovelace");
    click(dialogButton(screen, "primary"));
    click(dialogButton(screen, "primary"));
    click(cardAction(card(screen, "athlete-name")));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_athlete_name")).toHaveLength(1);
    expect(screen.openDialog).toBe("athleteName");

    const first = mounted.pendingSaves[0];
    const answered = freshDto();
    answered.athleteName = "Ada Lovelace";
    first?.resolve(answered);
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(text(card(screen, "athlete-name"), ".sb-settings-card__number")).toBe("Ada Lovelace");

    // A fresh read supersedes the open dialog: the late save answer is dropped.
    click(cardAction(card(screen, "athlete-name")));
    await flush();
    setInput(athleteInputOf(screen), "Grace Hopper");
    click(dialogButton(screen, "primary"));
    await flush();
    expect(mounted.pendingSaves).toHaveLength(2);
    screen.dto = freshDto();
    await flush();
    const late = freshDto();
    late.athleteName = "Grace Hopper";
    mounted.pendingSaves[1]?.resolve(late);
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(text(card(screen, "athlete-name"), ".sb-settings-card__number")).toBe("Not set");
  });

  it("ignores the card action before the read landed, and a failed stale answer", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const screen = mounted.screen;

    // No dto yet: the open request is ignored (no dialog, no command).
    const child = document.createElement("span");
    screen.append(child);
    emitAction(child, { name: SETTINGS_ACTIONS.editAthleteName });
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);

    // The failed save path of a deferred answer also drops a late rejection.
    Settings.unmount();
    document.body.replaceChildren();
    const failing = mountScreen({ deferSaveAthleteName: true });
    await flush();
    const next = failing.screen;
    click(cardAction(card(next, "athlete-name")));
    await flush();
    setInput(athleteInputOf(next), "Ada Lovelace");
    click(dialogButton(next, "primary"));
    await flush();
    next.dto = freshDto();
    await flush();
    failing.pendingSaves[0]?.reject({ message: "late failure", retryable: false });
    await flush();
    expect(next.openDialog).toBeNull();
    expect(next.athleteNameError).toBeNull();
  });
});

describe("FTP dialog", () => {
  it("opens from the card action with the number field, the −/+ stepper and the hint", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    click(cardAction(card(screen, "ftp")));
    await flush();
    expect(screen.openDialog).toBe("ftp");
    expect(shells(screen)).toHaveLength(1);
    expect(screen.querySelector("sb-dialog-shell sb-dialog-form")).not.toBeNull();

    const dialog = form(screen);
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe("FTP");
    expect(dialog.querySelector<HTMLElement>(".sb-dialog-form__body")?.hidden).toBe(true);
    expect(dialog.querySelector<HTMLElement>(".sb-dialog-form__close")?.hidden).toBe(true);
    expect(dialogButton(screen, "primary").getAttribute("label")).toBe("Save");
    expect(dialogButton(screen, "secondary").getAttribute("label")).toBe("Cancel");

    const input = ftpInputOf(screen);
    expect(input.value).toBe("200");
    expect(input.getAttribute("type")).toBe("number");
    expect(input.getAttribute("min")).toBe("150");
    expect(input.getAttribute("max")).toBe("400");
    expect(input.getAttribute("aria-label")).toBe("FTP in watts");
    expect(document.activeElement).toBe(input);

    // The shared four-button stepper (ui/src/lib/ftpStepper.ts) in editable
    // mode: −5 / −1 / +1 / +5 around the number field.
    const stepper = dialog.querySelector<HTMLElement>("sb-ftp-stepper");
    expect(stepper).not.toBeNull();
    expect(stepper?.hasAttribute("editable")).toBe(true);
    const minus5 = dialog.querySelector<HTMLButtonElement>(
      'button[aria-label="Decrease FTP by 5 W"]'
    );
    const minus1 = dialog.querySelector<HTMLButtonElement>(
      'button[aria-label="Decrease FTP by 1 W"]'
    );
    const plus1 = dialog.querySelector<HTMLButtonElement>(
      'button[aria-label="Increase FTP by 1 W"]'
    );
    const plus5 = dialog.querySelector<HTMLButtonElement>(
      'button[aria-label="Increase FTP by 5 W"]'
    );
    [minus5, minus1, plus1, plus5].forEach((button) => expect(button).not.toBeNull());
    expect([minus5, minus1, plus1, plus5].map((button) => button?.textContent)).toEqual([
      "−5",
      "−1",
      "+1",
      "+5"
    ]);
    expect(text(dialog, ".sb-ftp-stepper__unit")).toBe("W");
    // Operator decision 2026-12-20: the dialog hint names no range figures.
    expect(text(dialog, ".sb-screen-settings__hint")).toBe(
      "applies from the next segment boundary"
    );
    expect(text(dialog, ".sb-screen-settings__hint")).not.toContain("150");
    expect(text(dialog, ".sb-screen-settings__hint")).not.toContain("400");
    for (const button of [minus5, minus1, plus1, plus5]) {
      expect(button?.disabled).toBe(false);
    }

    // The stepper moves in ±1 and ±5 W steps and clamps at 150–400 W.
    click(plus5);
    await flush();
    expect(ftpInputOf(screen).value).toBe("205");
    click(plus1);
    await flush();
    expect(ftpInputOf(screen).value).toBe("206");
    click(minus1);
    await flush();
    expect(ftpInputOf(screen).value).toBe("205");
    setInput(ftpInputOf(screen), "399");
    click(plus5);
    await flush();
    expect(ftpInputOf(screen).value).toBe("400");
    expect(
      screen.querySelector<HTMLButtonElement>('button[aria-label="Increase FTP by 5 W"]')
        ?.disabled
    ).toBe(true);
    expect(
      screen.querySelector<HTMLButtonElement>('button[aria-label="Increase FTP by 1 W"]')
        ?.disabled
    ).toBe(true);
    setInput(ftpInputOf(screen), "150");
    click(screen.querySelector<HTMLButtonElement>('button[aria-label="Decrease FTP by 5 W"]'));
    await flush();
    expect(ftpInputOf(screen).value).toBe("150");
    expect(
      screen.querySelector<HTMLButtonElement>('button[aria-label="Decrease FTP by 5 W"]')
        ?.disabled
    ).toBe(true);
    expect(
      screen.querySelector<HTMLButtonElement>('button[aria-label="Decrease FTP by 1 W"]')
        ?.disabled
    ).toBe(true);
    // A near-bound draft lets a larger step clamp to the bound (the button
    // only disables when the clamped result equals the current value).
    setInput(ftpInputOf(screen), "154");
    await flush();
    expect(
      screen.querySelector<HTMLButtonElement>('button[aria-label="Decrease FTP by 5 W"]')
        ?.disabled
    ).toBe(false);
    expect(
      screen.querySelector<HTMLButtonElement>('button[aria-label="Decrease FTP by 1 W"]')
        ?.disabled
    ).toBe(false);
    // A non-numeric draft is refused by the stepper and disables all buttons.
    setInput(ftpInputOf(screen), "");
    await flush();
    for (const label of [
      "Decrease FTP by 5 W",
      "Decrease FTP by 1 W",
      "Increase FTP by 1 W",
      "Increase FTP by 5 W"
    ]) {
      expect(
        screen.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)?.disabled
      ).toBe(true);
    }
    click(screen.querySelector<HTMLButtonElement>('button[aria-label="Increase FTP by 1 W"]'));
    await flush();
    expect(ftpInputOf(screen).value).toBe("");
  });

  it("ignores a malformed stepper action and non-field input events", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();

    const stepper = screen.querySelector("sb-ftp-stepper");
    if (stepper === null) throw new Error("ftp stepper missing");
    // A step action without a finite numeric delta changes nothing.
    emitAction(stepper, { name: SETTINGS_ACTIONS.ftpIncrease, delta: "5" });
    emitAction(stepper, { name: SETTINGS_ACTIONS.ftpDecrease, delta: Number.NaN });
    await flush();
    expect(ftpInputOf(screen).value).toBe("200");

    // An input event that does not come from a value-carrying field is ignored.
    const controls = screen.querySelector(".sb-ftp-stepper__controls");
    if (controls === null) throw new Error("ftp stepper controls missing");
    controls.dispatchEvent(new Event("input", { bubbles: true }));
    await flush();
    expect(ftpInputOf(screen).value).toBe("200");
  });

  it("refuses an invalid entry inline and sends nothing", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();

    for (const invalid of ["", "149", "401", "200.5", "0"]) {
      setInput(ftpInputOf(screen), invalid);
      click(dialogButton(screen, "primary"));
      await flush();
      expect(screen.openDialog).toBe("ftp");
      expect(screen.ftpError).toBe(t("screens.settings.ftpDialog.invalid"));
      const error = form(screen).querySelector<HTMLElement>(".sb-screen-settings__error-text");
      expect(error?.hidden).toBe(false);
      expect(error?.textContent).toBe(t("screens.settings.ftpDialog.invalid"));
    }
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    // Typing again clears the inline message and hides it.
    setInput(ftpInputOf(screen), "235");
    const error = form(screen).querySelector<HTMLElement>(".sb-screen-settings__error-text");
    expect(error?.hidden).toBe(true);
    expect(screen.ftpError).toBeNull();
  });

  it("accepts 400 W and refuses 401 W (the internal upper bound)", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();

    // 401 W is over the internal 400 W ceiling: inline message, no command.
    setInput(ftpInputOf(screen), "401");
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.openDialog).toBe("ftp");
    expect(screen.ftpError).toBe(t("screens.settings.ftpDialog.invalid"));
    expect(t("screens.settings.ftpDialog.invalid")).toBe(
      "Enter a whole number from 150 to 400 W."
    );
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    // 400 W is the ceiling itself and saves through save_settings.
    setInput(ftpInputOf(screen), "400");
    click(dialogButton(screen, "primary"));
    await flush();
    const saves = mounted.calls.filter((call) => call.command === "save_settings");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ patch: { ftpW: 400 } });
    expect(screen.openDialog).toBeNull();
    expect(screen.ftpError).toBeNull();
  });

  it("saves through save_settings and the answer re-renders the FTP card", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "235");
    click(dialogButton(screen, "primary"));
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_settings");
    expect(saves).toHaveLength(1);
    expect(saves[0]?.args).toEqual({ patch: { ftpW: 235 } });
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);

    // The fixture answer: FTP 230 W, not default -> the boundary caption.
    const ftp = card(screen, "ftp");
    expect(text(ftp, ".sb-settings-card__number")).toBe("230");
    expect(text(ftp, ".sb-settings-card__caption")).toBe(
      "applies from the next segment boundary"
    );
    expect(document.activeElement).toBe(cardAction(ftp));
  });

  it("shows the core's message and keeps the dialog open when save_settings fails", async () => {
    const mounted = mountScreen({ failSaveSettings: true });
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "225");
    click(dialogButton(screen, "primary"));
    await flush();

    expect(screen.openDialog).toBe("ftp");
    expect(screen.ftpError).toBe("Could not save the setting (disk full)");
    expect(text(form(screen), ".sb-screen-settings__error-text")).toBe(
      "Could not save the setting (disk full)"
    );
    expect(text(card(screen, "ftp"), ".sb-settings-card__number")).toBe("200");
  });

  it("closes on Cancel, Escape and the scrim without saving; focus returns to the card", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    // Cancel button.
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "280");
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    expect(text(card(screen, "ftp"), ".sb-settings-card__number")).toBe("200");
    expect(document.activeElement).toBe(cardAction(card(screen, "ftp")));

    // Escape from the field.
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "280");
    press(ftpInputOf(screen), "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(screen.ftpError).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    // Scrim tap: DialogShell emits its dismiss name (the Cancel action).
    click(cardAction(card(screen, "ftp")));
    await flush();
    emitAction(screen.querySelector("sb-dialog-shell"), { name: SETTINGS_ACTIONS.ftpCancel });
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);

    // A Cancel while no dialog is open is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.ftpCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();
  });

  it("ignores a second Save and stepper presses while busy and drops a late answer after close", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const calls: string[] = [];
    const pending = deferred<SaveSettingsAnswerDto>();
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push(command);
      if (command === "save_settings") return pending.promise;
      return inner(command, args);
    });
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "235");
    click(dialogButton(screen, "primary"));
    await flush();
    expect(calls.filter((name) => name === "save_settings")).toHaveLength(1);

    // While busy: the primary is disabled, a second action and a stepper press do nothing.
    expect(dialogButton(screen, "primary").hasAttribute("disabled")).toBe(true);
    emitAction(screen.querySelector("sb-dialog-form"), { name: SETTINGS_ACTIONS.ftpSave });
    click(screen.querySelector('button[aria-label="Increase FTP by 5 W"]'));
    await flush();
    expect(calls.filter((name) => name === "save_settings")).toHaveLength(1);
    expect(ftpInputOf(screen).value).toBe("235");

    // Close while the save is in flight: the late answer is dropped.
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    pending.resolve(structuredClone(saveSettingsFixture) as unknown as SaveSettingsAnswerDto);
    await flush();
    expect(text(card(screen, "ftp"), ".sb-settings-card__number")).toBe("200");
  });

  it("drops a late FTP answer after unmount", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const pending = deferred<SaveSettingsAnswerDto>();
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      if (command === "save_settings") return pending.promise;
      return inner(command, args);
    });
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "235");
    click(dialogButton(screen, "primary"));
    await flush();
    Settings.unmount();
    pending.resolve(structuredClone(saveSettingsFixture) as unknown as SaveSettingsAnswerDto);
    await flush();
    expect(screen.dto?.ftpW).toBe(200);
  });
});

describe("Max heart rate dialog", () => {
  it("opens in Measured mode, validates and saves through save_max_hr", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "max-hr")));
    await flush();

    expect(screen.openDialog).toBe("maxHr");
    expect(screen.maxHrMode).toBe("measured");
    const dialog = form(screen);
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe("Max heart rate");
    const mode = dialog.querySelector<HTMLElement>("sb-segmented-control");
    expect(mode?.getAttribute("aria-label")).toBe("Max heart rate mode");
    expect(
      [...dialog.querySelectorAll(".sb-segmented-control__label")].map((node) => node.textContent)
    ).toEqual(["Measured", "Estimate from age"]);
    expect(mode?.getAttribute("data-mode")).toBe("erg");

    const input = dialog.querySelector<HTMLInputElement>(".sb-screen-settings__measured input");
    expect(input?.value).toBe("");
    expect(input?.getAttribute("aria-label")).toBe("Max heart rate in bpm");
    expect(document.activeElement).toBe(input);
    expect(
      dialog.querySelector<HTMLElement>(".sb-screen-settings__estimate")?.closest("[hidden]")
    ).not.toBeNull();

    // An empty entry shows the inline message and sends nothing.
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.maxHrError).toBe("Enter the max heart rate in whole bpm.");
    expect(mounted.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);

    setInput(input, "185");
    expect(screen.maxHrError).toBeNull();
    click(dialogButton(screen, "primary"));
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_max_hr");
    expect(saves.map((call) => call.args)).toEqual([{ request: { bpm: 185 } }]);
    expect(screen.openDialog).toBeNull();
    const maxHr = card(screen, "max-hr");
    expect(text(maxHr, ".sb-settings-card__number")).toBe("185");
    expect(text(maxHr, ".sb-settings-card__unit")).toBe("bpm");
    expect(text(maxHr, ".sb-settings-card__caption")).toBe("measured");
    expect(maxHr.hasAttribute("muted")).toBe(false);
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
    expect(document.activeElement).toBe(cardAction(maxHr));
  });

  it("shows the core's message and keeps the dialog open when save_max_hr fails", async () => {
    const mounted = mountScreen({ failSaveMaxHr: "max HR must be 1 to 255 bpm" });
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "max-hr")));
    await flush();
    const input = screen.querySelector<HTMLInputElement>(".sb-screen-settings__measured input");
    setInput(input, "999");
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.openDialog).toBe("maxHr");
    expect(screen.maxHrError).toBe("max HR must be 1 to 255 bpm");
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("Not set");
  });

  it("switches to Estimate from age, estimates through estimate_max_hr and shows the ±10–12 note", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "max-hr")));
    await flush();
    const dialog = form(screen);

    // Segment switch: the idle `Estimate from age` segment emits the mode change.
    const options = dialog.querySelectorAll<HTMLButtonElement>(".sb-segmented-control__option");
    click(options[1]);
    await flush();
    expect(screen.maxHrMode).toBe("estimate");
    expect(dialog.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("sim");
    const ageInput = dialog.querySelector<HTMLInputElement>(".sb-screen-settings__estimate input");
    expect(ageInput?.getAttribute("aria-label")).toBe("Age in years");
    expect(text(dialog, ".sb-screen-settings__estimate .sb-screen-settings__field-label")).toBe(
      "Age · 220 − age"
    );
    expect(text(dialog, ".sb-screen-settings__estimate .sb-screen-settings__hint")).toBe(
      "±10–12 bpm typical — an estimate is stored as an estimate"
    );
    expect(dialog.querySelector<HTMLElement>(".sb-screen-settings__measured")?.hidden).toBe(true);

    // ISSUE-237 (L7): the Measured segment is clicked back — the mode flips
    // to measured and the bpm field replaces the age field; Estimate from age
    // returns to the age field.
    const measuredOption = dialog.querySelectorAll<HTMLButtonElement>(
      ".sb-segmented-control__option"
    )[0];
    click(measuredOption);
    await flush();
    expect(screen.maxHrMode).toBe("measured");
    expect(dialog.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("erg");
    expect(dialog.querySelector<HTMLElement>(".sb-screen-settings__measured")?.hidden).toBe(false);
    expect(dialog.querySelector<HTMLElement>(".sb-screen-settings__estimate")?.hidden).toBe(true);
    click(dialog.querySelectorAll<HTMLButtonElement>(".sb-segmented-control__option")[1]);
    await flush();
    expect(screen.maxHrMode).toBe("estimate");
    expect(dialog.querySelector("sb-segmented-control")?.getAttribute("data-mode")).toBe("sim");
    expect(dialog.querySelector<HTMLElement>(".sb-screen-settings__estimate")?.hidden).toBe(false);
    expect(dialog.querySelector<HTMLElement>(".sb-screen-settings__measured")?.hidden).toBe(true);

    // Invalid age refused inline.
    setInput(ageInput, "34.5");
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.maxHrError).toBe("Enter the age in whole years.");
    expect(mounted.calls.filter((call) => call.command === "estimate_max_hr")).toHaveLength(0);

    // `Estimate` calls estimate_max_hr and shows the result + hint, dialog stays open.
    setInput(ageInput, "34");
    expect(screen.maxHrError).toBeNull();
    const estimateButton = dialog.querySelector<HTMLElement>(
      ".sb-screen-settings__estimate sb-button-secondary"
    );
    expect(estimateButton?.getAttribute("label")).toBe("Estimate");
    click(estimateButton);
    await flush();
    const estimates = mounted.calls.filter((call) => call.command === "estimate_max_hr");
    expect(estimates.map((call) => call.args)).toEqual([{ request: { age: 34 } }]);
    expect(screen.openDialog).toBe("maxHr");
    const result = screen.querySelector<HTMLElement>(".sb-screen-settings__result");
    expect(result?.hidden).toBe(false);
    expect(result?.textContent).toBe("186 bpm · estimated ±10–12 bpm");
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("186");
    expect(text(card(screen, "max-hr"), ".sb-settings-card__caption")).toBe(
      "estimated ±10–12 bpm"
    );

    // Save persists the estimate (same command) and closes.
    click(dialogButton(screen, "primary"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "estimate_max_hr")).toHaveLength(2);
    expect(screen.openDialog).toBeNull();
    expect(document.activeElement).toBe(cardAction(card(screen, "max-hr")));
  });

  it("refuses an invalid Estimate action and closes Save in estimate mode", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "max-hr")));
    await flush();
    const dialog = form(screen);
    click(dialog.querySelectorAll(".sb-segmented-control__option")[1]);
    await flush();
    const ageInput = dialog.querySelector<HTMLInputElement>(".sb-screen-settings__estimate input");

    // Estimate with an empty age: inline message, no call.
    click(dialog.querySelector(".sb-screen-settings__estimate sb-button-secondary"));
    await flush();
    expect(screen.maxHrError).toBe("Enter the age in whole years.");
    expect(mounted.calls.filter((call) => call.command === "estimate_max_hr")).toHaveLength(0);

    // Save in estimate mode calls estimate_max_hr and closes.
    setInput(ageInput, "34");
    click(dialogButton(screen, "primary"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "estimate_max_hr")).toHaveLength(1);
    expect(screen.openDialog).toBeNull();
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("186");
  });

  it("shows the core's message when estimate_max_hr fails", async () => {
    const mounted = mountScreen({ failEstimateMaxHr: "age must be 10 to 100 years" });
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "max-hr")));
    await flush();
    click(form(screen).querySelectorAll(".sb-segmented-control__option")[1]);
    await flush();
    setInput(
      form(screen).querySelector<HTMLInputElement>(".sb-screen-settings__estimate input"),
      "3"
    );
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.openDialog).toBe("maxHr");
    expect(screen.maxHrError).toBe("age must be 10 to 100 years");
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("Not set");
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(0);
  });

  it("opens in Estimate mode when the stored value is an estimate and handles a null answer", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const inner = createFixtureTransport("default");
    const nullAnswer = { ...estimatedDto(), maxHrBpm: null, hrZones: [] };
    setTransport((command, args) => {
      if (command === "athlete_settings") return Promise.resolve(estimatedDto());
      if (command === "estimate_max_hr") return Promise.resolve(nullAnswer);
      return inner(command, args);
    });
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    click(cardAction(card(screen, "max-hr")));
    await flush();
    expect(screen.maxHrMode).toBe("estimate");
    // The estimate field is focused when the dialog opens in estimate mode.
    expect(document.activeElement).toBe(
      form(screen).querySelector(".sb-screen-settings__estimate input")
    );
    const ageInput = form(screen).querySelector<HTMLInputElement>(
      ".sb-screen-settings__estimate input"
    );
    setInput(ageInput, "34");
    click(form(screen).querySelector(".sb-screen-settings__estimate sb-button-secondary"));
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__result")?.hidden).toBe(true);
    expect(screen.openDialog).toBe("maxHr");
  });

  it("closes on Cancel, Escape and scrim without saving, and ignores a same-mode switch", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    // A mode action while no dialog is open is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.maxHrMode,
      mode: "sim"
    });
    await flush();
    expect(screen.maxHrMode).toBe("measured");

    click(cardAction(card(screen, "max-hr")));
    await flush();
    // A same-mode action (synthetic) leaves the mode unchanged.
    emitAction(form(screen), { name: SETTINGS_ACTIONS.maxHrMode, mode: "erg" });
    await flush();
    expect(screen.maxHrMode).toBe("measured");

    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(document.activeElement).toBe(cardAction(card(screen, "max-hr")));

    click(cardAction(card(screen, "max-hr")));
    await flush();
    press(form(screen).querySelector(".sb-screen-settings__measured input"), "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_max_hr")).toHaveLength(0);

    click(cardAction(card(screen, "max-hr")));
    await flush();
    emitAction(screen.querySelector("sb-dialog-shell"), {
      name: SETTINGS_ACTIONS.maxHrCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();

    // A cancel while no dialog is open is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.maxHrCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();
  });

  it("drops a late save_max_hr answer that arrives after the dialog closed", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const pending = deferred<AthleteSettingsDto>();
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      if (command === "save_max_hr") return pending.promise;
      return inner(command, args);
    });
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    click(cardAction(card(screen, "max-hr")));
    await flush();
    setInput(screen.querySelector<HTMLInputElement>(".sb-screen-settings__measured input"), "185");
    click(dialogButton(screen, "primary"));
    await flush();
    // A second Save while busy is ignored.
    emitAction(form(screen), { name: SETTINGS_ACTIONS.maxHrSave });
    await flush();
    click(dialogButton(screen, "secondary"));
    await flush();
    pending.resolve(measuredDto());
    await flush();
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("Not set");
  });
});

// ---- retention dialog + delete confirmation ---------------------------------

interface RetentionHarness {
  root: HTMLElement;
  screen: ScreenSettings;
  calls: Call[];
  rides: string[];
  policy: RetentionPolicyDto;
  eligible: Record<RetentionPolicyDto, string[]>;
  headers: Array<{ title: string; subtitle: string }>;
}

function mountRetention(
  options: {
    wide?: boolean;
    policy?: RetentionPolicyDto;
    eligible?: Partial<Record<RetentionPolicyDto, string[]>>;
    failRead?: boolean;
    failRefresh?: string;
    failPreview?: string;
    failSave?: string;
    failDelete?: string;
  } = {}
): RetentionHarness {
  const state: RetentionHarness = {
    root: document.createElement("div"),
    screen: null as unknown as ScreenSettings,
    calls: [],
    rides: ["ride-old-1", "ride-old-2", "ride-new-3"],
    policy: options.policy ?? "keepForever",
    eligible: {
      keepForever: [],
      months12: [...(options.eligible?.months12 ?? ["ride-old-1", "ride-old-2"])],
      months6: [...(options.eligible?.months6 ?? ["ride-old-1"])]
    },
    headers: []
  };
  document.body.append(state.root);
  const preview = (policy: RetentionPolicyDto): RetentionPreviewDto => ({
    policy,
    rideCount: state.eligible[policy].length
  });
  const stateDto = (): RetentionStateDto => ({
    policy: state.policy,
    preview: preview(state.policy)
  });
  const inner = createFixtureTransport("default");
  let retentionReads = 0;
  const transport: Transport = (command, args) => {
    state.calls.push({ command, args });
    switch (command) {
      case "athlete_settings":
        return Promise.resolve(structuredClone(measuredDto()) as unknown as AthleteSettingsDto);
      case "retention_state": {
        retentionReads += 1;
        if (options.failRead === true) {
          return Promise.reject({ message: "store locked", retryable: true });
        }
        if (options.failRefresh !== undefined && retentionReads >= 2) {
          return Promise.reject({ message: options.failRefresh, retryable: false });
        }
        return Promise.resolve(structuredClone(stateDto()) as unknown as RetentionStateDto);
      }
      case "retention_preview": {
        if (options.failPreview !== undefined) {
          return Promise.reject({ message: options.failPreview, retryable: false });
        }
        const policy = (args?.policy ?? "keepForever") as RetentionPolicyDto;
        return Promise.resolve(structuredClone(preview(policy)) as unknown as RetentionPreviewDto);
      }
      case "save_retention_policy": {
        if (options.failSave !== undefined) {
          return Promise.reject({ message: options.failSave, retryable: false });
        }
        const policy = (args?.policy ?? "keepForever") as RetentionPolicyDto;
        state.policy = policy;
        return Promise.resolve(structuredClone(stateDto()) as unknown as RetentionStateDto);
      }
      case "delete_expired_rides": {
        if (options.failDelete !== undefined) {
          return Promise.reject({ message: options.failDelete, retryable: false });
        }
        const policy = (args?.policy ?? "keepForever") as RetentionPolicyDto;
        if (args?.confirmed !== true) {
          return Promise.reject({
            message: "rides are deleted only after the explicit confirmation",
            retryable: false
          });
        }
        const ids = [...state.eligible[policy]];
        for (const key of RETENTION_POLICIES) {
          state.eligible[key] = state.eligible[key].filter((id) => !ids.includes(id));
        }
        state.rides = state.rides.filter((id) => !ids.includes(id));
        return Promise.resolve(
          ids.map((rideId) => ({ rideId, deletedAtEpochMs: 1797445200000 }))
        );
      }
      default:
        return inner(command, args);
    }
  };
  setTransport(transport);
  const ctx: ScreenContext = {
    route: "settings",
    navigate: vi.fn(),
    wide: options.wide === true,
    setHeader: (title, subtitle) => state.headers.push({ title, subtitle })
  };
  Settings.mount(state.root, ctx);
  state.screen = state.root.querySelector("sb-screen-settings") as ScreenSettings;
  return state;
}

function policyRow(policy: RetentionPolicyDto): HTMLButtonElement {
  const row = document.querySelector<HTMLButtonElement>(
    `.sb-screen-settings__policy-row[data-policy="${policy}"]`
  );
  if (row === null) throw new Error(`policy row missing: ${policy}`);
  return row;
}

function deleteDialogOf(screen: ScreenSettings): HTMLElement {
  const cardElement = screen.querySelector<HTMLElement>("sb-dialog-danger");
  if (cardElement === null) throw new Error("DialogDanger missing");
  return cardElement;
}

async function openRetentionDialog(screen: ScreenSettings): Promise<void> {
  click(row(screen, "retention"));
  await flush();
}

describe("Retention dialog", () => {
  it("shows the stored policy, the consequence line and the disabled delete action", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);

    expect(screen.openDialog).toBe("retention");
    expect(shells(screen)).toHaveLength(1);
    const dialog = form(screen);
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe("Retention");
    expect(dialogButton(screen, "primary").getAttribute("label")).toBe("Apply");
    expect(dialogButton(screen, "secondary").getAttribute("label")).toBe("Cancel");

    const group = dialog.querySelector(".sb-screen-settings__policy-group");
    expect(group?.getAttribute("role")).toBe("radiogroup");
    expect(group?.getAttribute("aria-label")).toBe("Retention policy");
    const rows = [...dialog.querySelectorAll<HTMLButtonElement>(".sb-screen-settings__policy-row")];
    expect(rows.map((row) => row.getAttribute("data-policy"))).toEqual([
      "keepForever",
      "months12",
      "months6"
    ]);
    expect(rows.map((row) => row.getAttribute("role"))).toEqual(["radio", "radio", "radio"]);
    expect(rows.map((row) => row.getAttribute("aria-checked"))).toEqual([
      "true",
      "false",
      "false"
    ]);
    expect(
      rows.map((row) => row.querySelector(".sb-screen-settings__policy-label")?.textContent)
    ).toEqual(["Keep raw forever", "12 months", "6 months"]);
    const captions = [
      ...dialog.querySelectorAll<HTMLElement>(".sb-screen-settings__policy-caption")
    ];
    expect(captions.map((caption) => caption.textContent)).toEqual([
      "The default. Nothing is ever deleted.",
      "Keeps the last 12 months of raw rides.",
      "Keeps the last 6 months of raw rides."
    ]);
    expect(captions.map((caption) => caption.hidden)).toEqual([false, false, false]);

    // F4: every option row carries the 16 px radio column ahead of its
    // label-over-caption text column, so the three rows share one geometry.
    expect(
      rows.map((row) => row.firstElementChild?.className ?? "")
    ).toEqual([
      "sb-screen-settings__policy-radio",
      "sb-screen-settings__policy-radio",
      "sb-screen-settings__policy-radio"
    ]);
    expect(
      rows.map((row) =>
        row
          .querySelector(".sb-screen-settings__policy-radio")
          ?.getAttribute("aria-hidden")
      )
    ).toEqual(["true", "true", "true"]);
    expect(
      rows.map(
        (row) =>
          row.querySelector(".sb-screen-settings__policy-text")?.children.length ?? 0
      )
    ).toEqual([2, 2, 2]);

    // The action row stays at two buttons (Cancel left, Apply right).
    expect(
      dialog.querySelectorAll(
        ".sb-dialog-form__actions sb-button-secondary, .sb-dialog-form__actions sb-button-primary"
      ).length
    ).toBe(2);

    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
    expect(text(screen, ".sb-screen-settings__hint")).toBe("Nothing is deleted automatically.");
    const del = dialog.querySelector<HTMLElement>(".sb-screen-settings__delete-old");
    expect(del?.getAttribute("label")).toBe("Delete old rides…");
    expect(del?.hasAttribute("disabled")).toBe(true);
    expect(del?.getAttribute("aria-disabled")).toBe("true");
    expect(document.activeElement).toBe(policyRow("keepForever"));
  });

  it("requeries the preview when a policy is picked and restores the stored preview", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);

    // Clicking the already selected policy is a no-op.
    click(policyRow("keepForever"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "retention_preview")).toHaveLength(0);

    click(policyRow("months12"));
    await flush();
    expect(
      mounted.calls.filter((call) => call.command === "retention_preview").map((call) => call.args)
    ).toEqual([{ policy: "months12" }]);
    expect(policyRow("months12").getAttribute("aria-checked")).toBe("true");
    expect(policyRow("months12").getAttribute("data-selected")).toBe("true");
    expect(policyRow("keepForever").getAttribute("aria-checked")).toBe("false");
    expect(policyRow("keepForever").getAttribute("data-selected")).toBe("false");
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("2 rides older than 12 months");
    expect(
      screen
        .querySelector<HTMLElement>(".sb-screen-settings__delete-old")
        ?.getAttribute("aria-disabled")
    ).not.toBe("true");
    expect(
      screen
        .querySelector<HTMLElement>(".sb-screen-settings__delete-old")
        ?.hasAttribute("disabled")
    ).toBe(false);

    click(policyRow("months6"));
    await flush();
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("1 ride older than 6 months");

    // Back to the stored policy: the stored preview is reused, no new read.
    click(policyRow("keepForever"));
    await flush();
    expect(mounted.calls.filter((call) => call.command === "retention_preview")).toHaveLength(2);
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
  });

  it("shows a failed preview inline and keeps the delete action disabled", async () => {
    const mounted = mountRetention({ failPreview: "clock missing" });
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();

    expect(screen.retentionError).toBe("Could not count the old rides (clock missing)");
    expect(text(screen, ".sb-screen-settings__error-text")).toBe(
      "Could not count the old rides (clock missing)"
    );
    expect(screen.preview).toBeNull();
    expect(
      screen
        .querySelector<HTMLElement>(".sb-screen-settings__delete-old")
        ?.getAttribute("aria-disabled")
    ).toBe("true");
  });

  it("drops a stale preview answer and ignores an answer for a policy no longer selected", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    const first = deferred<RetentionPreviewDto>();
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      if (command === "athlete_settings") return Promise.resolve(measuredDto());
      if (command === "retention_state") {
        return Promise.resolve({
          policy: "keepForever",
          preview: { policy: "keepForever", rideCount: 0 }
        });
      }
      if (command === "retention_preview") {
        if (args?.policy === "months12") return first.promise;
        return Promise.resolve({ policy: "months6", rideCount: 1 });
      }
      return inner(command, args);
    });
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(policyRow("months6"));
    await flush();
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("1 ride older than 6 months");

    // The late months12 answer is stale and dropped.
    first.resolve({ policy: "months12", rideCount: 9 });
    await flush();
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("1 ride older than 6 months");
  });

  it("Apply persists the policy, closes the dialog and re-renders the card", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(dialogButton(screen, "primary"));
    await flush();

    const saves = mounted.calls.filter((call) => call.command === "save_retention_policy");
    expect(saves.map((call) => call.args)).toEqual([{ policy: "months12" }]);
    expect(screen.openDialog).toBeNull();
    expect(screen.selectedPolicy).toBe("months12");
    expect(screen.retention?.policy).toBe("months12");
    expect(rowValue(row(screen, "retention"))).toBe("12 months");
    expect(document.activeElement).toBe(row(screen, "retention"));

    // An Apply action while no dialog is open is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.retentionApply
    });
    await flush();
    expect(mounted.calls.filter((call) => call.command === "save_retention_policy")).toHaveLength(
      1
    );
  });

  it("shows a failed Apply inline, keeps the dialog open and keeps the selected policy", async () => {
    const mounted = mountRetention({ failSave: "disk full" });
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(dialogButton(screen, "primary"));
    await flush();

    expect(screen.openDialog).toBe("retention");
    expect(screen.retentionError).toBe("Could not save the retention policy (disk full)");
    expect(text(screen, ".sb-screen-settings__error-text")).toBe(
      "Could not save the retention policy (disk full)"
    );
    expect(policyRow("months12").getAttribute("aria-checked")).toBe("true");
    expect(mounted.policy).toBe("keepForever");
    expect(rowValue(row(screen, "retention"))).toBe("Keep raw forever");
  });

  it("Cancel and Escape close the dialog without saving and reset the selection", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;

    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    expect(screen.selectedPolicy).toBe("keepForever");
    expect(rowValue(row(screen, "retention"))).toBe("Keep raw forever");
    expect(mounted.calls.filter((call) => call.command === "save_retention_policy")).toHaveLength(
      0
    );

    await openRetentionDialog(screen);
    press(policyRow("keepForever"), "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_retention_policy")).toHaveLength(
      0
    );
    expect(document.activeElement).toBe(row(screen, "retention"));
  });

  it("scrim dismiss closes the retention dialog and a failed read shows the error state", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    emitAction(screen.querySelector("sb-dialog-shell"), {
      name: SETTINGS_ACTIONS.retentionCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();

    // A cancel while no dialog is open is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.retentionCancel
    });
    await flush();
    expect(screen.openDialog).toBeNull();

    Settings.unmount();
    const failed = mountRetention({ failRead: true });
    await flush();
    expect(failed.screen.error?.message).toBe("store locked");
    expect(failed.screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(
      true
    );
  });
});

describe("Retention dialog — delete old rides confirmation", () => {
  it("opens DialogDanger inside the retention dialog with the count and the requirement line", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();

    expect(screen.deleteDialogOpen).toBe(true);
    expect(shells(screen)).toHaveLength(2);
    const dialog = deleteDialogOf(screen);
    expect(dialog.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete 2 rides?");
    expect(dialog.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "export in the ride detail first"
    );
    expect(dialog.querySelector("sb-button-secondary")?.getAttribute("label")).toBe("Cancel");
    expect(dialog.querySelector("sb-button-primary")?.getAttribute("label")).toBe("Delete 2 rides");
    const controls = [...dialog.querySelectorAll("sb-button-primary, sb-button-secondary, button")];
    expect(controls.map((control) => control.getAttribute("label") ?? control.textContent)).toEqual(
      ["Cancel", "Delete 2 rides"]
    );
    expect((dialog.textContent ?? "").toLowerCase()).not.toContain("zip");
  });

  it("Cancel and Escape close only the confirmation; focus returns to Delete old rides…", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(deleteDialogOf(screen).querySelector("sb-button-secondary"));
    await flush();
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.openDialog).toBe("retention");
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "delete_expired_rides")).toHaveLength(0);
    expect(document.activeElement).toBe(screen.querySelector(".sb-screen-settings__delete-old"));

    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    press(deleteDialogOf(screen), "Escape");
    await flush();
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.openDialog).toBe("retention");
    expect(mounted.calls.filter((call) => call.command === "delete_ride")).toHaveLength(0);

    // A second cancel while the confirmation is closed is ignored.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.deleteCancel
    });
    await flush();
    expect(screen.openDialog).toBe("retention");
  });

  it("confirm deletes the store's eligible set, refreshes the state and keeps the dialog open", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    // A second confirm action while busy is ignored.
    emitAction(deleteDialogOf(screen), { name: SETTINGS_ACTIONS.deleteConfirm });
    click(deleteDialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    const bulk = mounted.calls.filter((call) => call.command === "delete_expired_rides");
    expect(bulk.map((call) => call.args)).toEqual([{ policy: "months12", confirmed: true }]);
    expect(mounted.calls.filter((call) => call.command === "ride_history")).toHaveLength(0);
    expect(mounted.calls.filter((call) => call.command === "delete_ride")).toHaveLength(0);
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(screen.openDialog).toBe("retention");
    expect(mounted.rides).toEqual(["ride-new-3"]);
    expect(mounted.eligible.months12).toEqual([]);
    expect(
      mounted.calls.filter((call) => call.command === "retention_state").length
    ).toBeGreaterThanOrEqual(2);
    expect(screen.selectedPolicy).toBe("keepForever");
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("0 rides · nothing to delete");
    expect(
      screen
        .querySelector<HTMLElement>(".sb-screen-settings__delete-old")
        ?.getAttribute("aria-disabled")
    ).toBe("true");
  });

  it("names a single old ride in the singular", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months6"));
    await flush();
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("1 ride older than 6 months");
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    const dialog = deleteDialogOf(screen);
    expect(dialog.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Delete 1 ride?");
    expect(dialog.querySelector("sb-button-primary")?.getAttribute("label")).toBe("Delete 1 ride");
  });

  it("keeps the confirmation open with the core message when delete_expired_rides refuses", async () => {
    const mounted = mountRetention({ failDelete: "ride is busy" });
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(deleteDialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    expect(screen.deleteDialogOpen).toBe(true);
    expect(screen.deleteError).toBe("Could not delete the old rides (ride is busy)");
    expect(text(screen, ".sb-screen-settings__delete-error")).toBe(
      "Could not delete the old rides (ride is busy)"
    );
    expect(mounted.rides).toEqual(["ride-old-1", "ride-old-2", "ride-new-3"]);
  });

  it("shows the inline error when the stored state re-read after deleting fails", async () => {
    const mounted = mountRetention({ failRefresh: "store busy" });
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    click(deleteDialogOf(screen).querySelector("sb-button-primary"));
    await flush();

    expect(mounted.rides).toEqual(["ride-new-3"]);
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.querySelector("sb-dialog-danger")).toBeNull();
    expect(screen.retentionError).toBe("Could not count the old rides (store busy)");
    expect(text(screen, ".sb-screen-settings__error-text")).toBe(
      "Could not count the old rides (store busy)"
    );
  });

  it("dismissing the scrim of the confirmation closes it without deleting", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(policyRow("months12"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__delete-old"));
    await flush();
    const deleteShell = screen.querySelector(".sb-screen-settings__delete-shell");
    emitAction(deleteShell, { name: SETTINGS_ACTIONS.deleteCancel });
    await flush();
    expect(screen.deleteDialogOpen).toBe(false);
    expect(screen.openDialog).toBe("retention");
    expect(mounted.calls.filter((call) => call.command === "delete_expired_rides")).toHaveLength(0);
  });

  it("opens from the card with the stored 12-months policy on the wide composition", async () => {
    const mounted = mountRetention({ wide: true, policy: "months12" });
    await flush();
    const screen = mounted.screen;
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(rowValue(row(screen, "retention"))).toBe("12 months");
    await openRetentionDialog(screen);
    expect(policyRow("months12").getAttribute("aria-checked")).toBe("true");
    expect(text(screen, ".sb-screen-settings__consequence")).toBe("2 rides older than 12 months");
    expect(mounted.headers.at(-1)?.title).toBe("Settings");
  });
});

describe("Dialog focus trap and Esc", () => {
  it("cycles Tab and Shift+Tab inside the open dialog and ignores other keys", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();

    const dialog = form(screen);
    const focusable = [
      ...dialog.querySelectorAll<HTMLElement>(
        'button:not([disabled]), input:not([disabled]), [tabindex]:not([tabindex="-1"])'
      )
    ].filter((element) => element.closest("[hidden]") === null);
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (first === undefined || last === undefined) throw new Error("focusables missing");

    // A non-Tab key is left alone.
    press(first, "a");
    expect(document.activeElement).toBe(ftpInputOf(screen));

    // Tab from the last focusable wraps to the first.
    last.focus();
    press(last, "Tab");
    expect(document.activeElement).toBe(first);

    // Shift+Tab from the first wraps to the last.
    first.focus();
    press(first, "Tab", true);
    expect(document.activeElement).toBe(last);

    // Tab from outside the card jumps to the first control.
    cardAction(card(screen, "ftp")).focus();
    press(screen, "Tab");
    expect(document.activeElement).toBe(first);

    // Shift+Tab from outside the card jumps to the last control.
    cardAction(card(screen, "ftp")).focus();
    press(screen, "Tab", true);
    expect(document.activeElement).toBe(last);

    // A Tab in the middle of the trap is not prevented.
    const middle = focusable[1];
    if (middle === undefined) throw new Error("middle focusable missing");
    middle.focus();
    const event = new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true });
    middle.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(false);
    expect(document.activeElement).toBe(middle);

    // Escape closes the open dialog (and with no dialog open is a no-op).
    press(middle, "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    press(screen, "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "save_settings")).toHaveLength(0);
  });
});

describe("Settings read error and lifecycle", () => {
  it("renders the error state with Retry and re-reads on the retry action", async () => {
    const mounted = mountScreen({ failRead: true });
    await flush();
    const screen = mounted.screen;

    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(true);
    const errorView = screen.querySelector(".sb-screen-settings__error");
    expect(errorView?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("app.error.title")
    );
    const retry = errorView?.querySelector<HTMLButtonElement>(".sb-empty-state__action");
    expect(retry?.textContent).toBe(t("app.error.retry"));

    const reads = mounted.calls.filter((call) => call.command === "athlete_settings");
    expect(reads).toHaveLength(1);
    setTransport((command, args) => {
      if (command === "athlete_settings") return Promise.resolve(freshDto());
      return createFixtureTransport("default")(command, args);
    });
    click(retry);
    await flush();

    expect(screen.error).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(false);
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("Not set");
  });

  it("accepts a DTO through update() and drops an answer after unmount()", async () => {
    let answer: ((dto: AthleteSettingsDto) => void) | null = null;
    setTransport((command) => {
      if (command === "athlete_settings") {
        return new Promise<AthleteSettingsDto>((resolve) => {
          answer = resolve;
        });
      }
      return createFixtureTransport("default")(command, undefined);
    });

    const root = document.createElement("div");
    document.body.append(root);
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(true);

    Settings.update(measuredDto());
    await flush();
    expect(text(card(screen, "max-hr"), ".sb-settings-card__number")).toBe("185");
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);

    // A fresh read through the dto setter closes any open dialog.
    click(cardAction(card(screen, "ftp")));
    await flush();
    expect(screen.openDialog).toBe("ftp");
    screen.dto = measuredDto();
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);

    Settings.unmount();
    (answer as unknown as (dto: AthleteSettingsDto) => void)?.(freshDto());
    await flush();
    expect(screen.dto?.maxHrBpm).toBe(185);

    // update() with no active screen and with a non-object is a no-op.
    Settings.update(measuredDto());
    Settings.update(null);
  });

  it("ignores the open actions before the reads answered, and unknown / broken actions", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const screen = mounted.screen;
    expect(screen.dto).toBeNull();
    const inner = screen.querySelector(".sb-screen-settings__sections");

    for (const name of [
      SETTINGS_ACTIONS.editFtp,
      SETTINGS_ACTIONS.editMaxHr,
      SETTINGS_ACTIONS.editRetention
    ]) {
      emitAction(inner, { name });
      await flush();
      expect(screen.openDialog).toBeNull();
    }
    // Actions with no detail, a non-object detail or an unknown name are ignored.
    inner?.dispatchEvent(new CustomEvent("sb-action", { bubbles: true }));
    inner?.dispatchEvent(new CustomEvent("sb-action", { bubbles: true, detail: "nope" }));
    emitAction(inner, { name: "unknownAction" });
    await flush();
    expect(screen.openDialog).toBeNull();
  });

  it("emits no routed sb-action of its own (back travels to the shell untouched)", async () => {
    const mounted = mountScreen({ store: measuredDto() });
    await flush();
    const own: Array<Record<string, unknown>> = [];
    mounted.root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && event.target === mounted.screen) {
        own.push({ ...detail });
      }
    });
    click(mounted.screen.querySelector(".sb-screen-header-phone__back"));
    await flush();
    expect(own).toEqual([]);
  });

  it("ignores clicks that are not on a retention policy row", async () => {
    const mounted = mountRetention();
    await flush();
    const screen = mounted.screen;
    await openRetentionDialog(screen);
    click(form(screen));
    await flush();
    expect(screen.selectedPolicy).toBe("keepForever");
  });
});

// ---- UI-35: Devices card and Connection log export ---------------------------

describe("UI-35 Devices card and Connection log export", () => {
  const exportOptions = (screen: ScreenSettings): HTMLButtonElement[] => [
    ...screen.querySelectorAll<HTMLButtonElement>(".sb-screen-settings__export-option")
  ];

  const exportOption = (screen: ScreenSettings, format: "json" | "text"): HTMLButtonElement => {
    const row = screen.querySelector<HTMLButtonElement>(
      `.sb-screen-settings__export-option[data-format="${format}"]`
    );
    if (row === null) throw new Error(`export option missing: ${format}`);
    return row;
  };

  const openLogDialog = async (screen: ScreenSettings): Promise<void> => {
    click(cardAction(row(screen, "connection-log")));
    await flush();
    expect(screen.openDialog).toBe("connectionLog");
  };

  const exportCalls = (mounted: Mounted): Call[] =>
    mounted.calls.filter(
      (call) =>
        call.command === "pick_export_destination" || call.command === "export_connection_log"
    );

  it("formats the Devices and Connection log card values and the written meta line", () => {
    const devices = freshDevices();
    expect(devicesCardValue(devices, capabilityRows())).toBe("3 paired · BLE available");
    expect(devicesCardValue(devices, capabilityRows(false))).toBe(
      "BLE not available on this device"
    );
    // UI-46: the BLE statement reads the diagnostics capability matrix rows —
    // the `devices_state` DTO's own `capabilities` copy never decides it.
    const staleDevices = freshDevices();
    staleDevices.capabilities.ble = false;
    expect(devicesCardValue(staleDevices, capabilityRows(true))).toBe(
      "3 paired · BLE available"
    );
    // Malformed reads fall back safely (no capability rows → the capability
    // line, a missing devices array → 0 paired).
    expect(
      devicesCardValue({ devices: null as unknown as DevicesDto["devices"] }, null)
    ).toBe("BLE not available on this device");
    expect(
      devicesCardValue({ devices: null as unknown as DevicesDto["devices"] }, undefined)
    ).toBe("BLE not available on this device");
    expect(
      devicesCardValue({ devices: null as unknown as DevicesDto["devices"] }, capabilityRows(true))
    ).toBe("0 paired · BLE available");
    expect(
      devicesCardValue(devices, [{ row: "ble", state: "notOnThisDevice" }])
    ).toBe("BLE not available on this device");

    const preview = freshPreview();
    expect(connectionLogRowValue(preview)).toBe("14 entries · 16 Dec");
    expect(connectionLogRowValue({ ...preview, entryCount: 1 })).toBe("1 entry · 16 Dec");
    expect(connectionLogRowValue(noLogPreview())).toBe("No ride logged yet");
    // A name without the core's date stamp prints the count alone; so does an
    // impossible month.
    expect(connectionLogRowValue({ ...preview, suggestedFileName: "connection-log.json" })).toBe(
      "14 entries"
    );
    expect(
      connectionLogRowValue({ ...preview, suggestedFileName: "2026-13-16_1800_connection-log.json" })
    ).toBe("14 entries");
    expect(connectionLogRowDate({ suggestedFileName: "2026-12-16_1800_connection-log.json" })).toBe(
      "16 Dec"
    );
    expect(connectionLogRowDate({ suggestedFileName: "2026-01-02_1800_connection-log.json" })).toBe(
      "2 Jan"
    );
    expect(connectionLogRowDate({ suggestedFileName: "connection-log.json" })).toBe("");
    expect(connectionLogDate({ suggestedFileName: "2026-12-16_1800_connection-log.json" })).toBe(
      "2026-12-16"
    );
    expect(connectionLogDate({ suggestedFileName: null as unknown as string })).toBe("");
    expect(connectionLogEntries(0)).toBe("0 entries");
    expect(connectionLogEntries(-2)).toBe("0 entries");
    expect(connectionLogEntries(Number.NaN)).toBe("0 entries");
    expect(connectionLogEntries(1)).toBe("1 entry");

    expect(canExportConnectionLog(preview)).toBe(true);
    expect(canExportConnectionLog(null)).toBe(false);
    expect(canExportConnectionLog(noLogPreview())).toBe(false);
    expect(canExportConnectionLog({ ...preview, rideId: null })).toBe(false);
    expect(canExportConnectionLog({ ...preview, rideId: "" })).toBe(false);
    expect(canExportConnectionLog({ ...preview, rideId: 42 as unknown as string })).toBe(false);
    expect(canExportConnectionLog({ ...preview, suggestedFileName: null })).toBe(false);
    expect(canExportConnectionLog({ ...preview, suggestedFileName: "" })).toBe(false);
    expect(canExportConnectionLog({ ...preview, suggestedFileName: 7 as unknown as string })).toBe(
      false
    );

    expect(formatConnectionLogSize(2214)).toBe("2 KB");
    expect(formatConnectionLogSize(0)).toBe("1 KB");
    expect(formatConnectionLogSize(Number.NaN)).toBe("1 KB");
    expect(formatConnectionLogSize(1024000)).toBe("1000 KB");
    expect(connectionLogWrittenMeta(writtenResult())).toBe("2 KB · 14 entries");
    expect(connectionLogWrittenMeta({ byteCount: 0, entryCount: 1 })).toBe("1 KB · 1 entry");
    expect(SETTINGS_ACTIONS.openDevices).toBe("openDevices");
    expect(SETTINGS_ACTIONS.openConnectionLog).toBe("openConnectionLog");
    expect(SETTINGS_ACTIONS.connDone).toBe("connectionLogDone");
    expect(SETTINGS_ACTIONS.connRetry).toBe("connectionLogRetry");
    expect(SETTINGS_ACTIONS.connCancel).toBe("connectionLogCancel");
    // issue 344: the Sync card's action name.
    expect(SETTINGS_ACTIONS.openSync).toBe("openSync");
  });

  it("renders both DEVICES rows from the reads and rebuilds them on the wide master", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    expect(screen.devices).toEqual(freshDevices());
    expect(screen.connectionLog).toEqual(freshPreview());

    const devices = row(screen, "paired-devices");
    expect(devices.hidden).toBe(false);
    expect(rowLabel(devices)).toBe("Paired devices");
    expect(rowValue(devices)).toBe("3 paired · BLE available");
    expect(devices.getAttribute("action")).toBe(SETTINGS_ACTIONS.openDevices);

    const log = row(screen, "connection-log");
    expect(log.hidden).toBe(false);
    expect(rowLabel(log)).toBe("Connection log");
    expect(rowValue(log)).toBe("14 entries · 16 Dec");
    expect(log.getAttribute("action")).toBe(SETTINGS_ACTIONS.openConnectionLog);

    // No inline control: the row itself is the only control.
    expect(devices.querySelector("input")).toBeNull();
    expect(log.querySelector("input")).toBeNull();

    // The wide layout rebuilds the rows on the laptop master (PrefRowWide).
    screen.setAttribute("data-layout", "wide");
    screen.devices = freshDevices();
    await flush();
    const wide = row(screen, "paired-devices");
    expect(wide.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    expect(wide.getAttribute("action")).toBe(SETTINGS_ACTIONS.openDevices);
    expect(rowValue(wide)).toBe("3 paired · BLE available");
    expect(wide.querySelector(".sb-pref-row-wide__rule")).not.toBeNull();
    expect(wide.querySelector(".sb-pref-row-wide__chevron")).toBeNull();
  });

  it("renders the capability line and the no-ride state muted with both export actions disabled", async () => {
    // UI-46: the muted BLE line comes from the diagnostics capability rows —
    // the devices_state DTO still says `capabilities.ble: true` here.
    const devices = freshDevices();
    const mounted = mountScreen({
      devices,
      capabilities: capabilityRows(false),
      connectionLog: noLogPreview()
    });
    await flush();
    const screen = mounted.screen;

    const devicesRow = row(screen, "paired-devices");
    expect(rowValue(devicesRow)).toBe("BLE not available on this device");

    const log = row(screen, "connection-log");
    expect(rowValue(log)).toBe("No ride logged yet");

    await openLogDialog(screen);
    expect(text(form(screen), ".sb-dialog-form__body")).toBe("No ride logged yet");
    const rows = exportOptions(screen);
    expect(rows).toHaveLength(2);
    for (const row of rows) expect(row.disabled).toBe(true);
    expect(exportOption(screen, "json").textContent).toContain("Export JSON");
    expect(exportOption(screen, "text").textContent).toContain("Export text");
    click(exportOption(screen, "json").firstElementChild);
    click(exportOption(screen, "text").firstElementChild);
    await flush();
    expect(exportCalls(mounted)).toHaveLength(0);
    expect(screen.exportError).toBeNull();
    expect(screen.exportBusy).toBe(false);
  });

  it("keeps the rows and their section hidden until the reads arrive and ignores the row actions before then", async () => {
    // A pending store read keeps the dto null: the row actions are ignored.
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const screen = mounted.screen;
    const own = captureOwn(mounted);
    const sections = screen.querySelector(".sb-screen-settings__sections");
    expect(row(screen, "paired-devices").hidden).toBe(true);
    expect(row(screen, "cluster").hidden).toBe(true);
    expect(row(screen, "connection-log").hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(true);
    emitAction(sections, { name: SETTINGS_ACTIONS.openDevices });
    emitAction(sections, { name: SETTINGS_ACTIONS.openConnectionLog });
    await flush();
    expect(own).toEqual([]);
    expect(screen.openDialog).toBeNull();

    // With the dto rendered but a read not delivered the row stays hidden and
    // its action is ignored; a delivered read shows it again. (The tolerant
    // cluster read answers on its own, so its row is cleared with the others.)
    Settings.update(measuredDto());
    await flush();
    screen.clusterInfo = null;
    await flush();
    expect(row(screen, "paired-devices").hidden).toBe(true);
    expect(row(screen, "cluster").hidden).toBe(true);
    expect(row(screen, "connection-log").hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(true);
    emitAction(sections, { name: SETTINGS_ACTIONS.openDevices });
    emitAction(sections, { name: SETTINGS_ACTIONS.openConnectionLog });
    await flush();
    expect(own).toEqual([]);
    expect(screen.openDialog).toBeNull();

    screen.devices = freshDevices();
    screen.connectionLog = freshPreview();
    await flush();
    expect(row(screen, "paired-devices").hidden).toBe(false);
    expect(row(screen, "connection-log").hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(false);
    click(cardAction(row(screen, "paired-devices")));
    await flush();
    expect(own).toEqual([{ name: SETTINGS_ACTIONS.openDevices, route: "pair" }]);

    // A cleared read hides its row again — and with all three rows hidden the
    // whole DEVICES section hides (never an empty overline).
    screen.devices = null;
    screen.connectionLog = null;
    await flush();
    expect(row(screen, "paired-devices").hidden).toBe(true);
    expect(row(screen, "connection-log").hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(true);
    emitAction(sections, { name: SETTINGS_ACTIONS.openDevices });
    emitAction(sections, { name: SETTINGS_ACTIONS.openConnectionLog });
    await flush();
    expect(own).toHaveLength(1);
    expect(screen.openDialog).toBeNull();
  });

  it("the Paired devices row emits the routed action: pair compact, devices wide", async () => {
    const compact = mountScreen();
    await flush();
    const compactOwn = captureOwn(compact);
    click(cardAction(row(compact.screen, "paired-devices")));
    await flush();
    expect(compactOwn).toEqual([{ name: SETTINGS_ACTIONS.openDevices, route: "pair" }]);

    const wide = mountScreen({ wide: true });
    await flush();
    const wideRow = row(wide.screen, "paired-devices");
    expect(wideRow.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    const wideOwn = captureOwn(wide);
    click(wideRow);
    await flush();
    expect(wideOwn).toEqual([{ name: SETTINGS_ACTIONS.openDevices, route: "devices" }]);
  });

  it("a failed devices_state, connection_log_preview or diagnostics read is the screen error state", async () => {
    const failedDevices = mountScreen({ failDevices: "device store unavailable" });
    await flush();
    const screen = failedDevices.screen;
    expect(screen.error?.message).toBe("device store unavailable");
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(true);
    const errorView = screen.querySelector(".sb-screen-settings__error");
    expect(errorView).not.toBeNull();

    // Retry re-reads all four commands; the fixture transport answers them.
    setTransport(createFixtureTransport("default"));
    click(errorView?.querySelector(".sb-empty-state__action"));
    await flush();
    expect(screen.error).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(false);
    // issue 344 / 456: the retry re-reads `sync_status()` too — the SYNC rows
    // show their three destination states again on the fresh answer.
    expect(SYNC_DESTINATIONS.map((destination) => rowValue(syncRow(screen, destination)))).toEqual([
      "••••",
      "••••",
      "••••"
    ]);
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");
    expect(rowValue(row(screen, "connection-log"))).toBe("14 entries · 16 Dec");

    const failedLog = mountScreen({ failConnectionLog: "preview failed" });
    await flush();
    expect(failedLog.screen.error?.message).toBe("preview failed");
    expect(failedLog.screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(
      true
    );

    // UI-46: the capability read is one of the screen's reads — a failed
    // diagnostics read is the error state, never a guessed BLE line.
    const failedDiagnostics = mountScreen({ failDiagnostics: "diagnostics unavailable" });
    await flush();
    expect(failedDiagnostics.screen.error?.message).toBe("diagnostics unavailable");
    expect(
      failedDiagnostics.screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden
    ).toBe(true);
  });

  it("states BLE from the diagnostics capability matrix and re-renders a flipped capability (UI-46)", async () => {
    const mounted = mountScreen({ capabilities: capabilityRows(false) });
    await flush();
    const screen = mounted.screen;
    expect(screen.capabilities).toEqual(capabilityRows(false));
    expect(rowValue(row(screen, "paired-devices"))).toBe("BLE not available on this device");

    // The capability flips on the next read: the row re-renders from it.
    screen.capabilities = capabilityRows(true);
    await flush();
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");

    // A null list reads as not available (never a guessed `available`).
    screen.capabilities = null;
    await flush();
    expect(rowValue(row(screen, "paired-devices"))).toBe("BLE not available on this device");
  });

  it("treats a diagnostics answer without a capability array as an empty matrix (UI-46)", async () => {
    const mounted = mountScreen({ capabilities: null });
    await flush();
    const screen = mounted.screen;
    expect(screen.capabilities).toEqual([]);
    expect(rowValue(row(screen, "paired-devices"))).toBe("BLE not available on this device");
  });

  it("opens the Connection log dialog: summary body, two export options, Cancel and focus", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    const dialog = form(screen);

    expect(screen.exportState).toBe("choice");
    expect(screen.exportFormat).toBe("json");
    expect(dialog.querySelector(".sb-dialog-form__title")?.textContent).toBe("Connection log");
    expect(text(dialog, ".sb-dialog-form__body")).toBe("14 entries · 16 Dec");
    // DSN-09 decision 8: the rule line moved from the hub card into the dialog.
    expect(text(dialog, ".sb-screen-settings__rule")).toBe(
      "written where you choose · nothing is uploaded"
    );
    expect(dialog.querySelector<HTMLElement>(".sb-screen-settings__rule")?.hidden).toBe(false);

    const rows = exportOptions(screen);
    expect(rows).toHaveLength(2);
    expect(rows.every((row) => !row.disabled)).toBe(true);
    expect(exportOption(screen, "json").textContent).toBe(
      `${t("screens.settings.connectionLogDialog.json")}${t("screens.settings.connectionLogDialog.jsonCaption")}`
    );
    expect(exportOption(screen, "text").textContent).toBe(
      `${t("screens.settings.connectionLogDialog.text")}${t("screens.settings.connectionLogDialog.textCaption")}`
    );
    // Choice state: no primary (Cancel is the lone secondary action), no
    // written result and no error line; nothing ran yet.
    expect(dialogButton(screen, "primary").hidden).toBe(true);
    expect(dialogButton(screen, "secondary").getAttribute("label")).toBe("Cancel");
    expect(dialogButton(screen, "secondary").hidden).toBe(false);
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-settings__export-result")?.hidden
    ).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__error-text")?.hidden).toBe(true);
    expect(document.activeElement).toBe(exportOption(screen, "json"));
    expect(exportCalls(mounted)).toHaveLength(0);
  });

  it("Export JSON opens the save dialog with the suggested name first and renders the written state", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();

    expect(exportCalls(mounted)).toEqual([
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "2026-12-16_1800_connection-log.json" }
      },
      {
        command: "export_connection_log",
        args: {
          rideId: "ride-1792596000000",
          format: "json",
          destinationPath: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
        }
      }
    ]);
    expect(screen.exportState).toBe("written");
    expect(screen.exportFormat).toBe("json");
    expect(screen.exportResult).toEqual(writtenResult());
    expect(screen.exportError).toBeNull();
    expect(screen.exportBusy).toBe(false);

    const dialog = form(screen);
    expect(
      dialog.querySelector(".sb-screen-settings__export-options")?.hasAttribute("hidden")
    ).toBe(true);
    const result = dialog.querySelector<HTMLElement>(".sb-screen-settings__export-result");
    expect(result?.hidden).toBe(false);
    expect(text(dialog, ".sb-screen-settings__export-file")).toBe(
      "2026-12-16_1800_connection-log.json"
    );
    expect(text(dialog, ".sb-screen-settings__export-result .sb-screen-settings__hint")).toBe(
      "2 KB · 14 entries"
    );
    expect(text(dialog, ".sb-screen-settings__export-place")).toBe(
      "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
    );
    expect(dialogButton(screen, "primary").hidden).toBe(false);
    expect(dialogButton(screen, "primary").getAttribute("label")).toBe("Done");
    expect(dialogButton(screen, "secondary").hidden).toBe(true);
    // No Share, no Show in folder, no progress percentage anywhere in the dialog.
    const dialogText = (dialog.textContent ?? "").toLowerCase();
    expect(dialogText).not.toContain("share");
    expect(dialogText).not.toContain("show in folder");
    expect(dialogText).not.toContain("%");

    // Done closes and returns focus to the card's action button.
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    expect(document.activeElement).toBe(cardAction(row(screen, "connection-log")));
  });

  it("Export text passes the text format and renders its own written result", async () => {
    const mounted = mountScreen({
      exportLogResult: writtenResult({
        format: "text",
        fileName: "2026-12-16_1800_connection-log.txt",
        byteCount: 1536,
        entryCount: 1,
        place: "/tmp/2026-12-16_1800_connection-log.txt"
      })
    });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "text"));
    await flush();

    expect(exportCalls(mounted)).toEqual([
      {
        command: "pick_export_destination",
        args: { suggestedFileName: "2026-12-16_1800_connection-log.json" }
      },
      {
        command: "export_connection_log",
        args: {
          rideId: "ride-1792596000000",
          format: "text",
          destinationPath: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json"
        }
      }
    ]);
    expect(screen.exportFormat).toBe("text");
    expect(screen.exportState).toBe("written");
    expect(text(form(screen), ".sb-screen-settings__export-file")).toBe(
      "2026-12-16_1800_connection-log.txt"
    );
    expect(text(form(screen), ".sb-screen-settings__export-result .sb-screen-settings__hint")).toBe(
      "2 KB · 1 entry"
    );
  });

  it("a cancelled save dialog leaves the dialog open, writes nothing and shows no error", async () => {
    const mounted = mountScreen({ pickPath: null });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();

    expect(mounted.calls.filter((call) => call.command === "export_connection_log")).toHaveLength(
      0
    );
    expect(screen.openDialog).toBe("connectionLog");
    expect(screen.exportState).toBe("choice");
    expect(screen.exportBusy).toBe(false);
    expect(screen.exportError).toBeNull();
    expect(screen.exportResult).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__error-text")?.hidden).toBe(true);
    expect(exportOption(screen, "json").disabled).toBe(false);
    expect(exportOption(screen, "text").disabled).toBe(false);
  });

  it("a rejected write renders the one-line reason with Retry and Cancel; Retry re-opens the save dialog", async () => {
    const mounted = mountScreen({ failExportLog: "disk full" });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();

    expect(screen.exportState).toBe("failed");
    expect(screen.exportError).toBe("disk full");
    expect(screen.exportResult).toBeNull();
    const dialog = form(screen);
    const errorLine = dialog.querySelector<HTMLElement>(".sb-screen-settings__error-text");
    expect(errorLine?.hidden).toBe(false);
    expect(errorLine?.textContent).toBe("disk full");
    expect(
      dialog.querySelector<HTMLElement>(".sb-screen-settings__export-result")?.hidden
    ).toBe(true);
    expect(dialogButton(screen, "primary").getAttribute("label")).toBe("Retry");
    expect(dialogButton(screen, "secondary").getAttribute("label")).toBe("Cancel");
    expect(dialogButton(screen, "secondary").hidden).toBe(false);

    // Retry re-opens the save dialog with the same format (one more pick call).
    const picksBefore = mounted.calls.filter(
      (call) => call.command === "pick_export_destination"
    ).length;
    click(dialogButton(screen, "primary"));
    await flush();
    expect(
      mounted.calls.filter((call) => call.command === "pick_export_destination").length
    ).toBe(picksBefore + 1);
    expect(screen.exportState).toBe("failed");
    expect(screen.exportError).toBe("disk full");

    // Cancel closes without another write and returns focus to the card action.
    const exportsBefore = exportCalls(mounted).filter(
      (call) => call.command === "export_connection_log"
    ).length;
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(
      exportCalls(mounted).filter((call) => call.command === "export_connection_log").length
    ).toBe(exportsBefore);
    expect(document.activeElement).toBe(cardAction(row(screen, "connection-log")));
  });

  it("a failed save dialog shows the reason in the failed state and writes nothing", async () => {
    const mounted = mountScreen({ pickError: "save dialog unavailable" });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();
    expect(screen.exportState).toBe("failed");
    expect(screen.exportError).toBe("save dialog unavailable");
    expect(screen.exportResult).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "export_connection_log")).toHaveLength(
      0
    );
    expect(text(form(screen), ".sb-screen-settings__error-text")).toBe("save dialog unavailable");
  });

  it("guards the in-flight export: one pick at a time, no close while busy, disabled options", async () => {
    const mounted = mountScreen({ deferPick: true });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();

    expect(screen.exportBusy).toBe(true);
    expect(mounted.pendingPicks).toHaveLength(1);
    expect(exportOption(screen, "json").disabled).toBe(true);
    expect(exportOption(screen, "text").disabled).toBe(true);

    // A second press and Retry while busy send nothing.
    click(exportOption(screen, "text"));
    emitAction(form(screen), { name: SETTINGS_ACTIONS.connRetry });
    await flush();
    expect(mounted.pendingPicks).toHaveLength(1);

    // Cancel, Escape and the scrim are ignored while the save dialog is open.
    click(dialogButton(screen, "secondary"));
    press(screen, "Escape");
    click(screen.querySelector("sb-dialog-shell.sb-screen-settings__connection-log-shell"));
    await flush();
    expect(screen.openDialog).toBe("connectionLog");
    expect(screen.exportBusy).toBe(true);

    mounted.pendingPicks[0]?.resolve("/tmp/out.json");
    await flush();
    expect(screen.exportBusy).toBe(false);
    expect(screen.exportState).toBe("written");
    expect(screen.exportResult).toEqual(writtenResult());
  });

  it("drops a late save-dialog or write answer after a fresh read or unmount", async () => {
    const mounted = mountScreen({ deferPick: true });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();
    screen.dto = measuredDto();
    await flush();
    mounted.pendingPicks[0]?.resolve("/tmp/out.json");
    await flush();
    expect(mounted.calls.filter((call) => call.command === "export_connection_log")).toHaveLength(
      0
    );
    expect(screen.openDialog).toBeNull();
    expect(screen.exportBusy).toBe(false);

    // A late rejection after unmount is dropped too.
    const second = mountScreen({ deferExportLog: true });
    await flush();
    await openLogDialog(second.screen);
    click(exportOption(second.screen, "json"));
    await flush();
    expect(second.pendingExports).toHaveLength(1);
    Settings.unmount();
    second.pendingExports[0]?.reject({ message: "late failure", retryable: false });
    await flush();
    expect(second.screen.exportState).toBe("choice");
    expect(second.screen.exportError).toBeNull();
  });

  it("Cancel, scrim and Escape close without writing; a new open starts in the choice state", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();
    expect(screen.exportState).toBe("written");

    press(screen, "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(document.activeElement).toBe(cardAction(row(screen, "connection-log")));

    await openLogDialog(screen);
    expect(screen.exportState).toBe("choice");
    expect(screen.exportResult).toBeNull();
    click(screen.querySelector("sb-dialog-shell.sb-screen-settings__connection-log-shell"));
    await flush();
    expect(screen.openDialog).toBeNull();

    await openLogDialog(screen);
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "export_connection_log")).toHaveLength(
      1
    );
  });

  it("ignores unknown export format words and a preview that turns null while the dialog is open", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    const option = exportOption(screen, "json");
    option.setAttribute("data-format", "xml");
    click(option);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "pick_export_destination")).toHaveLength(
      0
    );
    option.setAttribute("data-format", "json");

    screen.connectionLog = null;
    await flush();
    expect(text(form(screen), ".sb-dialog-form__body")).toBe("No ride logged yet");
    expect(exportOption(screen, "json").disabled).toBe(true);
    expect(row(screen, "connection-log").hidden).toBe(true);
    // Pressing the option of the no-ride preview runs nothing.
    click(exportOption(screen, "json").firstElementChild);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "pick_export_destination")).toHaveLength(
      0
    );
  });

  it("drops a late write answer after a fresh read", async () => {
    const mounted = mountScreen({ deferExportLog: true });
    await flush();
    const screen = mounted.screen;
    await openLogDialog(screen);
    click(exportOption(screen, "json"));
    await flush();
    expect(mounted.pendingExports).toHaveLength(1);
    screen.dto = measuredDto();
    await flush();
    mounted.pendingExports[0]?.resolve(writtenResult());
    await flush();
    expect(mounted.calls.filter((call) => call.command === "export_connection_log")).toHaveLength(
      1
    );
    expect(screen.openDialog).toBeNull();
    expect(screen.exportState).toBe("choice");
    expect(screen.exportResult).toBeNull();
  });
});

// ---- issue 344: the Sync card — the entry into the Sync screen ---------------------

describe("issue 344 / 456: the SYNC section — one row per destination into the Sync screen", () => {
  const rowState = (element: PrefRowElement): string | null =>
    element.getAttribute("data-credential-state");
  const syncValues = (screen: ScreenSettings): Array<string | null> =>
    SYNC_DESTINATIONS.map((destination) => rowValue(syncRow(screen, destination)));
  const syncStates = (screen: ScreenSettings): Array<string | null> =>
    SYNC_DESTINATIONS.map((destination) => rowState(syncRow(screen, destination)));

  it("renders the three destination rows with the saved, the no-key and the rejected states", async () => {
    const saved = mountScreen();
    await flush();
    const savedScreen = saved.screen;

    // The three rows in SYNC_PROVIDERS order, in the Sync screen's own words;
    // operator finding V17-2: no character of a key, the mask only.
    expect(SYNC_DESTINATIONS.map((destination) => rowLabel(syncRow(savedScreen, destination)))).toEqual([
      "Intervals.icu",
      "Strava",
      "Garmin Connect"
    ]);
    expect(syncValues(savedScreen)).toEqual(["••••", "••••", "••••"]);
    expect(syncStates(savedScreen)).toEqual(["saved", "saved", "saved"]);
    for (const destination of SYNC_DESTINATIONS) {
      const element = syncRow(savedScreen, destination);
      expect(element.hidden).toBe(false);
      expect(element.getAttribute("role")).toBe("button");
      expect(element.getAttribute("action")).toBe(SETTINGS_ACTIONS.openSync);
      expect(element.textContent ?? "").not.toContain("7f2a");
      expect(element.textContent ?? "").not.toContain("3b1c");
      expect(element.textContent ?? "").not.toContain("9a4d");
    }
    // The section footnote is DSN-08 decision 8.
    const note = savedScreen.querySelector<HTMLElement>(".sb-screen-settings__note");
    expect(note?.textContent).toBe("nothing is uploaded until you connect");
    expect(note?.hidden).toBe(false);

    const none = mountScreen({ syncStatus: noKeySyncStatus() });
    await flush();
    expect(none.screen.querySelectorAll(".sb-screen-settings__sync-row")).toHaveLength(3);
    expect(syncValues(none.screen)).toEqual([
      "No key saved",
      "No key saved",
      "No key saved"
    ]);
    expect(syncStates(none.screen)).toEqual(["none", "none", "none"]);

    const rejected = mountScreen({ syncStatus: rejectedSyncStatus() });
    await flush();
    expect(syncValues(rejected.screen)).toEqual([
      "HTTP 401 · Paused · ••••",
      "No key saved",
      "No key saved"
    ]);
    expect(syncStates(rejected.screen)).toEqual(["rejected", "none", "none"]);
    expect(rejected.screen.textContent ?? "").not.toContain("7f2a");

    // One connected destination: its row reads `••••` and `saved` while the two
    // others read `No key saved`.
    const one = mountScreen({
      syncStatus: setCredential(noKeySyncStatus(), "garmin", "saved", "9c3d")
    });
    await flush();
    expect(syncValues(one.screen)).toEqual(["No key saved", "No key saved", "••••"]);
    expect(syncStates(one.screen)).toEqual(["none", "none", "saved"]);
  });

  it("each Sync row emits openSync → sync in both widths", async () => {
    const compact = mountScreen();
    await flush();
    const compactOwn = captureOwn(compact);
    click(cardAction(syncRow(compact.screen, "strava")));
    await flush();
    expect(compactOwn).toEqual([{ name: SETTINGS_ACTIONS.openSync, route: "sync" }]);

    const wide = mountScreen({ wide: true });
    await flush();
    const wideRow = syncRow(wide.screen, "garmin");
    expect(wideRow.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    expect(rowValue(wideRow)).toBe("••••");
    const wideOwn = captureOwn(wide);
    click(cardAction(wideRow));
    await flush();
    expect(wideOwn).toEqual([{ name: SETTINGS_ACTIONS.openSync, route: "sync" }]);
  });

  it("the Diagnostics row emits openDiagnostics → diagnostics in both widths (UI-45)", async () => {
    const compact = mountScreen();
    await flush();
    const compactRow = row(compact.screen, "diagnostics");
    expect(rowLabel(compactRow)).toBe("Diagnostics");
    expect(compactRow.getAttribute("action")).toBe(SETTINGS_ACTIONS.openDiagnostics);
    expect(compactRow.getAttribute("role")).toBe("button");
    const compactOwn = captureOwn(compact);
    click(cardAction(compactRow));
    await flush();
    expect(compactOwn).toEqual([{ name: SETTINGS_ACTIONS.openDiagnostics, route: "diagnostics" }]);

    const wide = mountScreen({ wide: true });
    await flush();
    const wideOwn = captureOwn(wide);
    click(cardAction(row(wide.screen, "diagnostics")));
    await flush();
    expect(wideOwn).toEqual([{ name: SETTINGS_ACTIONS.openDiagnostics, route: "diagnostics" }]);
  });

  it("the Setup row emits openSetup → setup in both widths (UI-47)", async () => {
    const compact = mountScreen();
    await flush();
    const compactRow = row(compact.screen, "setup");
    expect(rowLabel(compactRow)).toBe("Setup");
    expect(compactRow.getAttribute("action")).toBe(SETTINGS_ACTIONS.openSetup);
    const compactOwn = captureOwn(compact);
    click(cardAction(compactRow));
    await flush();
    expect(compactOwn).toEqual([{ name: SETTINGS_ACTIONS.openSetup, route: "setup" }]);

    const wide = mountScreen({ wide: true });
    await flush();
    const wideOwn = captureOwn(wide);
    click(cardAction(row(wide.screen, "setup")));
    await flush();
    expect(wideOwn).toEqual([{ name: SETTINGS_ACTIONS.openSetup, route: "setup" }]);
  });

  it("a failed sync_status read is not the Settings error state: the rows stand with an empty value, the action routes", async () => {
    const mounted = mountScreen({ failSyncStatus: "sync store unavailable" });
    await flush();
    const screen = mounted.screen;
    expect(screen.error).toBeNull();
    expect(screen.syncReadFailed).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__body")?.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>('[data-section="sync"]')?.hidden).toBe(false);

    for (const destination of SYNC_DESTINATIONS) {
      const element = syncRow(screen, destination);
      expect(element.hidden).toBe(false);
      expect(rowValue(element)).toBe("");
      expect(element.querySelector<HTMLElement>(".sb-pref-row-phone__value")?.hidden).toBe(true);
      expect(rowState(element)).toBeNull();
    }
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__note")?.hidden).toBe(false);

    const own = captureOwn(mounted);
    click(cardAction(syncRow(screen, "intervals")));
    await flush();
    expect(own).toEqual([{ name: SETTINGS_ACTIONS.openSync, route: "sync" }]);

    // The other rows still render from their reads.
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");
  });

  it("keeps the SYNC section hidden while its read is pending, ignores the action and hides a cleared read", async () => {
    const mounted = mountScreen({ pendingReads: true, pendingSync: true });
    await flush();
    const screen = mounted.screen;
    const syncSection = screen.querySelector<HTMLElement>('[data-section="sync"]') as HTMLElement;
    expect(syncSection.hidden).toBe(true);
    for (const destination of SYNC_DESTINATIONS) {
      expect(syncRow(screen, destination).hidden).toBe(true);
    }

    // With the Settings DTO delivered but sync_status still pending the
    // section stays hidden and its row actions are ignored.
    Settings.update(measuredDto());
    await flush();
    expect(syncSection.hidden).toBe(true);
    const own = captureOwn(mounted);
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.openSync
    });
    click(cardAction(syncRow(screen, "intervals")));
    await flush();
    expect(own).toEqual([]);

    screen.syncStatus = freshSyncStatus();
    await flush();
    expect(syncSection.hidden).toBe(false);
    expect(syncRow(screen, "intervals").hidden).toBe(false);
    click(cardAction(syncRow(screen, "intervals")));
    await flush();
    expect(own).toEqual([{ name: SETTINGS_ACTIONS.openSync, route: "sync" }]);

    // A cleared read hides the section and disables the rows again.
    screen.syncStatus = null;
    await flush();
    expect(syncSection.hidden).toBe(true);
    expect(syncRow(screen, "intervals").hidden).toBe(true);
    click(cardAction(syncRow(screen, "intervals")));
    await flush();
    expect(own).toHaveLength(1);
  });

  it("drops a late sync_status answer or failure after unmount", async () => {
    const late = mountScreen({ deferSync: true });
    await flush();
    expect(late.pendingSync).toHaveLength(1);
    Settings.unmount();
    late.pendingSync[0]?.resolve(freshSyncStatus());
    await flush();
    expect(late.screen.syncStatus).toBeNull();
    expect(late.screen.syncReadFailed).toBe(false);

    const lateFail = mountScreen({ deferSync: true });
    await flush();
    expect(lateFail.pendingSync).toHaveLength(1);
    Settings.unmount();
    lateFail.pendingSync[0]?.reject({ message: "late failure", retryable: false });
    await flush();
    expect(lateFail.screen.syncStatus).toBeNull();
    expect(lateFail.screen.syncReadFailed).toBe(false);
  });
});

describe("UI-42: the Backup & restore card (DATA-10, WKT-25)", () => {
  it("formats the added/kept counts and tolerates a malformed DTO", () => {
    expect(starterRestoreText(starterAnswer())).toBe("2 added · 3 kept");
    expect(starterRestoreText({ added: [], kept: [] })).toBe("0 added · 0 kept");
    expect(
      starterRestoreText({ added: null, kept: undefined } as unknown as StarterRestoreDto)
    ).toBe("0 added · 0 kept");
  });

  it("opens the backup flow with `Back up now` and the restore flow with `Restore…`, and removes it on close", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    click(screen.querySelector(".sb-screen-settings__backup-actions [action='backupNow']"));
    await flush();
    let flow = screen.querySelector(BACKUP_FLOW_TAG);
    expect(flow).not.toBeNull();
    expect(flow?.getAttribute("mode")).toBe("backup");
    expect(flow?.classList.contains("sb-screen-settings__backup-flow")).toBe(true);
    expect(screen.backupFlowMode).toBe("backup");
    expect(screen.querySelectorAll(BACKUP_FLOW_TAG)).toHaveLength(1);
    // The flow is the screen's last child, on the host beside body/error view.
    expect(screen.lastElementChild).toBe(flow);

    // `Restore…` replaces the mounted flow with the restore mode.
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='restoreBackup']"));
    await flush();
    expect(screen.querySelectorAll(BACKUP_FLOW_TAG)).toHaveLength(1);
    flow = screen.querySelector(BACKUP_FLOW_TAG);
    expect(flow?.getAttribute("mode")).toBe("restore");
    expect(screen.backupFlowMode).toBe("restore");

    // The flow's own close action removes it and returns focus to the entry.
    emitAction(flow, { name: BACKUP_FLOW_CLOSE_ACTION });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();
    expect(screen.backupFlowMode).toBeNull();
    expect(document.activeElement).toBe(
      screen.querySelector(".sb-screen-settings__backup-actions [action='backupNow']")
    );

    // A close with nothing mounted is a no-op.
    emitAction(screen.querySelector(".sb-screen-settings__backup-actions"), {
      name: BACKUP_FLOW_CLOSE_ACTION
    });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();

    // A flow that removed itself before the next press is replaced cleanly.
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='backupNow']"));
    await flush();
    const selfRemoved = screen.querySelector(BACKUP_FLOW_TAG);
    selfRemoved?.remove();
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='restoreBackup']"));
    await flush();
    expect(screen.querySelectorAll(BACKUP_FLOW_TAG)).toHaveLength(1);
    expect(screen.querySelector(BACKUP_FLOW_TAG)?.getAttribute("mode")).toBe("restore");

    // A layout switch re-attaches the mounted flow instead of dropping it.
    screen.setAttribute("data-layout", "wide");
    Settings.update(freshDto());
    await flush();
    expect(screen.querySelectorAll(BACKUP_FLOW_TAG)).toHaveLength(1);
    expect(screen.backupFlowMode).toBe("restore");
  });

  it("ignores the flow entries and the starter action while the Settings read is pending", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const screen = mounted.screen;
    const backup = card(screen, "backup");
    emitAction(backup, { name: SETTINGS_ACTIONS.backupNow });
    emitAction(backup, { name: SETTINGS_ACTIONS.restoreStarters });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();
    expect(mounted.calls.filter((call) => call.command === "restore_starter_workouts")).toHaveLength(
      0
    );
    expect(screen.starterRestore).toBeNull();
  });

  it("calls restore_starter_workouts once and renders the added/kept counts", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    click(screen.querySelector(".sb-screen-settings__backup-actions [action='restoreStarters']"));
    await flush();
    const calls = mounted.calls.filter((call) => call.command === "restore_starter_workouts");
    expect(calls).toHaveLength(1);
    expect(calls[0]?.args).toBeUndefined();
    expect(screen.starterRestore).toEqual(starterAnswer());
    expect(screen.starterError).toBeNull();
    const status = screen.querySelector<HTMLElement>(".sb-screen-settings__starter-status");
    expect(status?.hidden).toBe(false);
    expect(status?.textContent).toBe("2 added · 3 kept");
    expect(status?.getAttribute("data-added")).toBe("2");
    expect(status?.getAttribute("data-kept")).toBe("3");
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__starter-error")?.hidden).toBe(
      true
    );
  });

  it("renders zero counts for a malformed answer", async () => {
    const mounted = mountScreen({
      starterAnswer: { added: null, kept: null } as unknown as StarterRestoreDto
    });
    await flush();
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='restoreStarters']"));
    await flush();
    const status = screen.querySelector<HTMLElement>(".sb-screen-settings__starter-status");
    expect(status?.textContent).toBe("0 added · 0 kept");
    expect(status?.getAttribute("data-added")).toBe("0");
    expect(status?.getAttribute("data-kept")).toBe("0");
  });

  it("shows the one-line reason when restore_starter_workouts fails", async () => {
    const mounted = mountScreen({ failRestoreStarters: "library folder is read-only" });
    await flush();
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='restoreStarters']"));
    await flush();
    expect(screen.starterRestore).toBeNull();
    expect(screen.starterError).toBe(
      "Could not restore the starter workouts (library folder is read-only)"
    );
    const error = screen.querySelector<HTMLElement>(".sb-screen-settings__starter-error");
    expect(error?.hidden).toBe(false);
    expect(error?.textContent).toBe(
      "Could not restore the starter workouts (library folder is read-only)"
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__starter-status")?.hidden).toBe(
      true
    );
  });

  it("guards against a double press and drops a late answer after unmount or a fresh read", async () => {
    const mounted = mountScreen({ deferRestoreStarters: true });
    await flush();
    const screen = mounted.screen;
    const button = screen.querySelector<HTMLButtonElement>(
      ".sb-screen-settings__backup-actions [action='restoreStarters']"
    );
    click(button);
    await flush();
    expect(button?.disabled).toBe(true);
    click(button);
    await flush();
    expect(mounted.calls.filter((call) => call.command === "restore_starter_workouts")).toHaveLength(
      1
    );
    expect(mounted.pendingStarter).toHaveLength(1);
    mounted.pendingStarter[0]?.resolve(starterAnswer());
    await flush();
    expect(screen.starterRestore).toEqual(starterAnswer());
    expect(button?.disabled).toBe(false);

    // A fresh Settings read supersedes an in-flight restore: its answer is
    // dropped and the last counts stay.
    const fresh = mountScreen({ deferRestoreStarters: true });
    await flush();
    click(
      fresh.screen.querySelector(".sb-screen-settings__backup-actions [action='restoreStarters']")
    );
    await flush();
    Settings.update(freshDto());
    await flush();
    fresh.pendingStarter[0]?.resolve(starterAnswer());
    await flush();
    expect(fresh.screen.starterRestore).toBeNull();

    // A late answer after unmount is dropped.
    const late = mountScreen({ deferRestoreStarters: true });
    await flush();
    click(
      late.screen.querySelector(".sb-screen-settings__backup-actions [action='restoreStarters']")
    );
    await flush();
    Settings.unmount();
    late.pendingStarter[0]?.resolve(starterAnswer());
    await flush();
    expect(late.screen.starterRestore).toBeNull();

    // A late failure after unmount is dropped too (not connected).
    const lateFail = mountScreen({ deferRestoreStarters: true });
    await flush();
    click(
      lateFail.screen.querySelector(
        ".sb-screen-settings__backup-actions [action='restoreStarters']"
      )
    );
    await flush();
    Settings.unmount();
    lateFail.pendingStarter[0]?.reject({ message: "late failure", retryable: false });
    await flush();
    expect(lateFail.screen.starterError).toBeNull();
    expect(lateFail.screen.starterRestore).toBeNull();

    // A stale failure after a fresh Settings read is dropped as well.
    const staleFail = mountScreen({ deferRestoreStarters: true });
    await flush();
    click(
      staleFail.screen.querySelector(
        ".sb-screen-settings__backup-actions [action='restoreStarters']"
      )
    );
    await flush();
    Settings.update(freshDto());
    await flush();
    staleFail.pendingStarter[0]?.reject({ message: "stale failure", retryable: false });
    await flush();
    expect(staleFail.screen.starterError).toBeNull();
    expect(staleFail.screen.starterRestore).toBeNull();
  });

  it("re-reads the Settings data when the backup flow closes after a restore, and only then (UI-44)", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    const reads = () => mounted.calls.filter((call) => call.command === "athlete_settings").length;
    const baseline = reads();

    // A plain close (no restored flag) drops the flow without a re-read.
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='backupNow']"));
    await flush();
    emitAction(screen.querySelector(BACKUP_FLOW_TAG), { name: BACKUP_FLOW_CLOSE_ACTION });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();
    expect(reads()).toBe(baseline);

    // A successful restore replaced the store: the close carries
    // `restored: true` and the screen re-reads its data once.
    click(screen.querySelector(".sb-screen-settings__backup-actions [action='restoreBackup']"));
    await flush();
    emitAction(screen.querySelector(BACKUP_FLOW_TAG), {
      name: BACKUP_FLOW_CLOSE_ACTION,
      restored: true
    });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();
    expect(reads()).toBe(baseline + 1);
    // The read answered again and the screen stayed usable.
    expect(screen.dto).not.toBeNull();
  });
});

describe("settings screen — edge paths", () => {
  it("rejects a non-numeric FTP parse", () => {
    expect(parseFtpW("abc")).toBeNull();
    expect(parseFtpW("200.5")).toBeNull();
    expect(parseFtpW("200")).toBe(200);
  });

  it("preserves the read error when the dto is cleared and tolerates a cleared retention", async () => {
    const mounted = mountScreen({ failRead: true });
    await flush();
    expect(mounted.screen.error).not.toBeNull();
    mounted.screen.dto = null;
    mounted.screen.retention = null;
    await flush();
    expect(mounted.screen.retention).toBeNull();
  });

  it("renders the wide error state without a header writer", async () => {
    const screen = document.createElement("sb-screen-settings") as ScreenSettings;
    screen.setAttribute("data-layout", "wide");
    document.body.append(screen);
    screen.error = { message: "store locked", retryable: true };
    await flush();
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.error?.message).toBe("store locked");
  });

  it("opens the athlete-name dialog with an empty draft for a non-string name", async () => {
    const store = freshDto();
    (store as unknown as { athleteName: unknown }).athleteName = 42;
    const mounted = mountScreen({ store });
    await flush();
    click(cardAction(card(mounted.screen, "athlete-name")));
    await flush();
    expect(athleteInputOf(mounted.screen).value).toBe("");
  });

  it("ignores the Sync, Diagnostics and Setup card actions while the read is pending", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const routed: unknown[] = [];
    mounted.root.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<Record<string, unknown>>).detail;
      if (detail !== null && typeof detail === "object" && "route" in detail) {
        routed.push(detail);
      }
    });
    for (const name of [
      SETTINGS_ACTIONS.openSync,
      SETTINGS_ACTIONS.openDiagnostics,
      SETTINGS_ACTIONS.openSetup
    ]) {
      emitAction(mounted.screen, { name });
    }
    await flush();
    expect(routed).toHaveLength(0);
  });

  it("drops the dialog focus restore when the screen was disconnected meanwhile", async () => {
    const mounted = mountScreen();
    await flush();
    click(cardAction(card(mounted.screen, "ftp")));
    mounted.screen.remove();
    await flush();
    expect(document.activeElement).not.toBe(mounted.screen);
  });

  it("ignores a non-numeric FTP draft step and stray non-object actions", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    click(cardAction(card(screen, "ftp")));
    await flush();
    setInput(ftpInputOf(screen), "abc");
    emitAction(screen.querySelector("sb-ftp-stepper"), {
      name: SETTINGS_ACTIONS.ftpIncrease,
      delta: 5
    });
    await flush();
    expect(ftpInputOf(screen).value).not.toBe("205");
    expect(screen.ftpError).toBeNull();
    emitAction(screen, 5);
    emitAction(screen, null);
    await flush();
  });

  it("ignores Escape when no dialog is open", async () => {
    const mounted = mountScreen();
    await flush();
    press(cardAction(card(mounted.screen, "ftp")), "Escape");
    await flush();
    expect(mounted.screen.openDialog).toBeNull();
  });

  it("ignores every dialog-entry action while the dto read is pending", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const own = captureOwn(mounted);
    const sections = mounted.screen.querySelector(".sb-screen-settings__sections");
    for (const name of [
      SETTINGS_ACTIONS.editAthleteName,
      SETTINGS_ACTIONS.editFtp,
      SETTINGS_ACTIONS.editMaxHr,
      SETTINGS_ACTIONS.editRetention,
      SETTINGS_ACTIONS.openConnectionLog,
      SETTINGS_ACTIONS.openDevices,
      SETTINGS_ACTIONS.openCluster,
      SETTINGS_ACTIONS.backupNow,
      SETTINGS_ACTIONS.deleteOld,
      SETTINGS_ACTIONS.deleteConfirm,
      SETTINGS_ACTIONS.deleteCancel,
      SETTINGS_ACTIONS.ftpSave,
      SETTINGS_ACTIONS.retentionApply,
      SETTINGS_ACTIONS.retentionCancel,
      SETTINGS_ACTIONS.restoreStarters,
      SETTINGS_ACTIONS.connRetry,
      SETTINGS_ACTIONS.connDone,
      SETTINGS_ACTIONS.connCancel
    ]) {
      emitAction(sections, { name });
    }
    emitAction(sections, { name: SETTINGS_ACTIONS.ftpDecrease, delta: 5 });
    await flush();
    expect(mounted.screen.openDialog).toBeNull();
    expect(mounted.screen.backupFlowMode).toBeNull();
    expect(own).toEqual([]);
  });

  it("reads an out-of-range whole number as no FTP and ignores a malformed policy row click", async () => {
    expect(parseFtpW("9".repeat(400))).toBeNull();
    const mounted = mountScreen();
    await flush();
    const policyRow = document.createElement("div");
    policyRow.className = "sb-screen-settings__policy-row";
    policyRow.setAttribute("data-policy", "bogus");
    mounted.screen.append(policyRow);
    click(policyRow);
    const closedRow = document.createElement("div");
    closedRow.className = "sb-screen-settings__policy-row";
    closedRow.setAttribute("data-policy", "months12");
    mounted.screen.append(closedRow);
    click(closedRow);
    await flush();
    expect(mounted.screen.openDialog).toBeNull();
  });

  it("mounts wide without a header writer and ignores a non-object update", async () => {
    const root = document.createElement("div");
    document.body.append(root);
    Settings.mount(root, { route: "settings", navigate: vi.fn(), wide: true });
    await flush();
    Settings.update("not-a-dto");
    Settings.update(null);
    await flush();
    expect(root.querySelector("sb-screen-settings")).not.toBeNull();
  });
});
