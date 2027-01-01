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
import clusterStateFixture from "../../tests/fixtures/cluster-state.json";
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
  RETENTION_POLICIES,
  SETTINGS_ACTIONS,
  SETTINGS_POLL_MS,
  ScreenSettings,
  parseFtpW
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
    /** UI-35: the devices_state answer and its failure. */
    devices?: DevicesDto;
    failDevices?: string;
    /** UI-46: the capability rows of the `diagnostics()` read (null = malformed) and its failure. */
    capabilities?: CapabilityRowDto[] | null;
    failDiagnostics?: string;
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

type CardRegion = "athlete-name" | "ftp" | "max-hr" | "power-zones" | "zones";

type RowRegion = "paired-devices" | "cluster" | "retention" | "backup" | "diagnostics" | "setup";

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

function backupDialog(screen: ScreenSettings): HTMLElement {
  const shell = screen.querySelector<HTMLElement>(
    "sb-dialog-shell.sb-screen-settings__backup-shell"
  );
  if (shell === null) throw new Error("backup dialog missing");
  return shell;
}

afterEach(() => {
  Settings.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("Settings hub: five sections, five cards and nine rows (fresh store)", () => {
  it("reads athlete_settings + retention_state + devices_state + diagnostics + sync_status once and renders the five sections", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;

    expect(mounted.calls.filter((call) => call.command === "athlete_settings")).toHaveLength(1);
    expect(mounted.calls.filter((call) => call.command === "retention_state")).toHaveLength(1);
    expect(mounted.calls.filter((call) => call.command === "devices_state")).toHaveLength(1);
    // UI-46: the one capability read for the Devices row's BLE statement.
    expect(mounted.calls.filter((call) => call.command === "diagnostics")).toHaveLength(1);
    // #411: the connection log left Settings — the hub never reads its preview.
    expect(
      mounted.calls.filter((call) => call.command === "connection_log_preview")
    ).toHaveLength(0);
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
    // whole hub carries five cards (the ATHLETE value cards only).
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
    expect(screen.querySelectorAll("sb-settings-card")).toHaveLength(5);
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

    // 5. DEVICES: two pref rows in the drawn order; the row is the control.
    //    #411: no Connection log row — the log is one entry under Diagnostics.
    const devices = sections[1] as HTMLElement;
    const deviceRows = [...devices.querySelectorAll<PrefRowElement>("sb-pref-row-phone")];
    expect(deviceRows).toHaveLength(2);
    expect(deviceRows.map(rowLabel)).toEqual(["Paired devices", "Cluster"]);
    expect(deviceRows.map(rowValue)).toEqual([
      "3 paired · BLE available",
      "1 paired · 1 connected · Synced"
    ]);
    expect(deviceRows.map((element) => element.getAttribute("action"))).toEqual([
      SETTINGS_ACTIONS.openDevices,
      SETTINGS_ACTIONS.openCluster
    ]);
    for (const element of deviceRows) {
      expect(element.getAttribute("role")).toBe("button");
      expect(element.getAttribute("tabindex")).toBe("0");
      expect(element.querySelector(".sb-pref-row-phone__chevron")?.textContent).toBe("›");
      expect(element.querySelector(".sb-pref-row-phone__rule")).not.toBeNull();
    }
    // Only the last visible row of a group carries no divider.
    expect(deviceRows.map((element) => element.hasAttribute("data-last"))).toEqual([false, true]);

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

    // 7. PRIVACY & DATA: the Retention row over the value-less Backup & restore
    //    row (issue 677 — no card in the section any more).
    const privacy = sections[3] as HTMLElement;
    const privacyRows = [...privacy.querySelectorAll<PrefRowElement>("sb-pref-row-phone")];
    expect(privacyRows.map(rowLabel)).toEqual(["Retention", "Backup & restore"]);
    const retention = row(screen, "retention");
    expect(rowLabel(retention)).toBe("Retention");
    expect(rowValue(retention)).toBe("Keep raw forever");
    expect(retention.getAttribute("action")).toBe(SETTINGS_ACTIONS.editRetention);
    expect(retention.hasAttribute("data-last")).toBe(false);
    expect(privacy.querySelector(".sb-screen-settings__delete-old")).toBeNull();

    const backupRow = row(screen, "backup");
    expect(backupRow.hidden).toBe(false);
    expect(rowLabel(backupRow)).toBe("Backup & restore");
    expect(rowValue(backupRow)).toBe("");
    expect(backupRow.querySelector<HTMLElement>(".sb-pref-row-phone__value")?.hidden).toBe(true);
    expect(backupRow.getAttribute("action")).toBe(SETTINGS_ACTIONS.openBackup);
    expect(backupRow.getAttribute("role")).toBe("button");
    expect(backupRow.hasAttribute("data-last")).toBe(true);
    expect(privacy.querySelector("sb-settings-card")).toBeNull();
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
    // Issue 497 / issue 677: the layout switch rebuilds the nine rows on the wide master.
    expect(screen.querySelectorAll("sb-pref-row-phone")).toHaveLength(0);
    expect(screen.querySelectorAll("sb-pref-row-wide")).toHaveLength(9);
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");
    expect(screen.querySelectorAll(".sb-screen-settings__sync-row")).toHaveLength(3);
    expect(rowLabel(row(screen, "backup"))).toBe("Backup & restore");
    expect(rowValue(row(screen, "backup"))).toBe("");

    screen.setAttribute("data-layout", "compact");
    screen.dto = measuredDto();
    await flush();
    expect(screen.querySelectorAll("sb-hr-zone-row")).toHaveLength(5);
    expect(screen.querySelectorAll(".sb-screen-settings__power-row")).toHaveLength(7);
    expect(screen.querySelectorAll("sb-pref-row-phone")).toHaveLength(9);
    expect(screen.querySelectorAll("sb-pref-row-wide")).toHaveLength(0);
    expect(rowValue(row(screen, "paired-devices"))).toBe("3 paired · BLE available");
    expect(rowLabel(row(screen, "backup"))).toBe("Backup & restore");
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
    // hidden (the PRIVACY & DATA section keeps standing for its value-less
    // Backup & restore row).
    expect(row(screen, "retention").hidden).toBe(true);
    expect(rowValue(row(screen, "retention"))).toBe("");
    expect(row(screen, "backup").hidden).toBe(false);
    expect(rowValue(row(screen, "backup"))).toBe("");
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
          ids.map((rideId) => ({
            rideId,
            deletedAtEpochMs: 1797445200000,
            remote: []
          }))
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
    expect(dialog.querySelectorAll(
        ".sb-dialog-form__actions sb-button-secondary, .sb-dialog-form__actions sb-button-primary"
      )).toHaveLength(2);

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
    // Issue 418: the confirmation states the consequence on this device and
    // asks no remote-delete question (Q48 = c is the single-ride delete only).
    expect(dialog.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "Deletes the 2 rides older than 12 months on this device."
    );
    expect(dialog.querySelector(".sb-delete-remote-option")).toBeNull();
    expect(dialog.querySelector(".sb-dialog-danger__slot")?.children.length).toBe(0);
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

describe("UI-35 the DEVICES rows (the connection log entry lives under Diagnostics, issue 411)", () => {

  it("renders both DEVICES rows from the reads and rebuilds them on the wide master", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    expect(screen.devices).toEqual(freshDevices());
    expect(screen.clusterInfo?.paired).toHaveLength(1);

    const devices = row(screen, "paired-devices");
    expect(devices.hidden).toBe(false);
    expect(rowLabel(devices)).toBe("Paired devices");
    expect(rowValue(devices)).toBe("3 paired · BLE available");
    expect(devices.getAttribute("action")).toBe(SETTINGS_ACTIONS.openDevices);

    const cluster = row(screen, "cluster");
    expect(cluster.hidden).toBe(false);
    expect(rowLabel(cluster)).toBe("Cluster");
    expect(rowValue(cluster)).toBe("1 paired · 1 connected · Synced");
    expect(cluster.getAttribute("action")).toBe(SETTINGS_ACTIONS.openCluster);

    // No inline control: the row itself is the only control.
    expect(devices.querySelector("input")).toBeNull();
    expect(cluster.querySelector("input")).toBeNull();

    // #411: the hub has no Connection log row and never reads the preview.
    expect(screen.querySelector(".sb-screen-settings__connection-log")).toBeNull();
    expect(
      mounted.calls.filter((call) => call.command === "connection_log_preview")
    ).toHaveLength(0);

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

  it("keeps the Cluster row and the DEVICES section standing from the first render; Paired devices still hides until devices_state answers", async () => {
    const mounted = mountScreen({ pendingReads: true });
    await flush();
    const screen = mounted.screen;
    const own = captureOwn(mounted);
    const sections = screen.querySelector(".sb-screen-settings__sections");
    expect(row(screen, "paired-devices").hidden).toBe(true);
    const cluster = row(screen, "cluster");
    expect(cluster.hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(false);
    emitAction(sections, { name: SETTINGS_ACTIONS.openDevices });
    await flush();
    expect(own).toEqual([]);
    expect(screen.openDialog).toBeNull();

    // With the dto rendered and the Cluster read still unanswered the row
    // shows `Checking…` and still routes to the Cluster screen (issue 759).
    Settings.update(measuredDto());
    await flush();
    screen.clusterInfo = null;
    await flush();
    expect(cluster.hidden).toBe(false);
    expect(cluster.dataset.state).toBe("pending");
    expect(rowValue(cluster)).toBe("Checking…");
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(false);
    click(cluster);
    await flush();
    expect(own).toContainEqual({ name: SETTINGS_ACTIONS.openCluster, route: "cluster" });

    screen.devices = freshDevices();
    await flush();
    expect(row(screen, "paired-devices").hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(false);
    click(cardAction(row(screen, "paired-devices")));
    await flush();
    expect(own).toEqual([
      { name: SETTINGS_ACTIONS.openCluster, route: "cluster" },
      { name: SETTINGS_ACTIONS.openDevices, route: "pair" }
    ]);

    // Clearing the devices read hides only the paired row; the section stays.
    screen.devices = null;
    await flush();
    expect(row(screen, "paired-devices").hidden).toBe(true);
    expect(row(screen, "cluster").hidden).toBe(false);
    expect(screen.querySelector<HTMLElement>('[data-section="devices"]')?.hidden).toBe(false);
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

  it("a failed devices_state or diagnostics read is the screen error state", async () => {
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
    expect(rowValue(row(screen, "cluster"))).toBe("1 paired · 1 connected · Synced");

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

  it("each Sync row emits openSync → sync with its own provider in both widths", async () => {
    const compact = mountScreen();
    await flush();
    const compactOwn = captureOwn(compact);
    click(cardAction(syncRow(compact.screen, "strava")));
    await flush();
    expect(compactOwn).toEqual([
      { name: SETTINGS_ACTIONS.openSync, route: "sync", provider: "strava" }
    ]);

    const wide = mountScreen({ wide: true });
    await flush();
    const wideRow = syncRow(wide.screen, "garmin");
    expect(wideRow.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    expect(rowValue(wideRow)).toBe("••••");
    const wideOwn = captureOwn(wide);
    click(cardAction(wideRow));
    await flush();
    expect(wideOwn).toEqual([
      { name: SETTINGS_ACTIONS.openSync, route: "sync", provider: "garmin" }
    ]);
  });

  it("an openSync action from no row (a text node target) opens the first connection", async () => {
    const mounted = mountScreen();
    await flush();
    const text = mounted.screen.querySelector(".sb-screen-settings__sections")?.firstChild;
    expect(text).not.toBeNull();
    const own = captureOwn(mounted);
    text?.dispatchEvent(
      new CustomEvent("sb-action", {
        bubbles: true,
        detail: { name: SETTINGS_ACTIONS.openSync }
      })
    );
    await flush();
    expect(own).toEqual([
      { name: SETTINGS_ACTIONS.openSync, route: "sync", provider: "intervals" }
    ]);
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
    expect(own).toEqual([
      { name: SETTINGS_ACTIONS.openSync, route: "sync", provider: "intervals" }
    ]);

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
    expect(own).toEqual([
      { name: SETTINGS_ACTIONS.openSync, route: "sync", provider: "intervals" }
    ]);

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

describe("issue 677: the Backup & restore row and dialog (DATA-10, WKT-25)", () => {
  it("opens the dialog from the row; Close, scrim and Escape close it and restore focus", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    const backupRow = row(screen, "backup");
    expect(shells(screen)).toHaveLength(0);

    click(backupRow);
    await flush();
    expect(screen.openDialog).toBe("backup");
    const shell = backupDialog(screen);
    expect(shells(screen)).toHaveLength(1);
    const dialog = form(screen);
    expect(text(dialog, ".sb-dialog-form__title")).toBe("Backup & restore");
    expect(text(dialog, ".sb-screen-settings__hint")).toBe(
      "A replica is not a backup: a deletion replicates."
    );
    const bodyButtons = [
      ...shell.querySelectorAll<HTMLElement>(".sb-screen-settings__backup-action")
    ];
    expect(bodyButtons.map((button) => button.getAttribute("label"))).toEqual([
      "Restore…",
      "Restore starter workouts"
    ]);
    expect(bodyButtons.map((button) => button.getAttribute("action"))).toEqual([
      SETTINGS_ACTIONS.restoreBackup,
      SETTINGS_ACTIONS.restoreStarters
    ]);
    expect(dialogButton(screen, "secondary").getAttribute("label")).toBe("Close");
    expect(dialogButton(screen, "secondary").getAttribute("action")).toBe(
      SETTINGS_ACTIONS.backupClose
    );
    expect(dialogButton(screen, "primary").getAttribute("label")).toBe("Back up now");
    expect(dialogButton(screen, "primary").getAttribute("action")).toBe(
      SETTINGS_ACTIONS.backupNow
    );
    expect(dialogButton(screen, "primary").hasAttribute("disabled")).toBe(false);
    expect(shell.querySelector<HTMLElement>(".sb-screen-settings__starter-status")?.hidden).toBe(
      true
    );
    expect(shell.querySelector<HTMLElement>(".sb-screen-settings__starter-error")?.hidden).toBe(
      true
    );
    expect(document.activeElement).toBe(dialogButton(screen, "primary"));

    // The Tab trap stays inside the backup shell.
    press(dialogButton(screen, "primary"), "Tab");
    expect(shell.contains(document.activeElement)).toBe(true);

    // Close (the action-row secondary) closes and puts focus on the row.
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    expect(document.activeElement).toBe(backupRow);

    // A scrim tap dismisses the shell (its dismiss-name is backupClose).
    click(backupRow);
    await flush();
    click(backupDialog(screen));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    expect(document.activeElement).toBe(backupRow);

    // Escape closes the dialog too.
    click(backupRow);
    await flush();
    press(screen, "Escape");
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(document.activeElement).toBe(backupRow);

    // A stray close with nothing open is a no-op.
    emitAction(screen.querySelector(".sb-screen-settings__sections"), {
      name: SETTINGS_ACTIONS.backupClose
    });
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
  });

  it("Back up now and Restore… close the dialog and mount the flow; the flow's close returns focus to the row", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    const backupRow = row(screen, "backup");
    const sections = screen.querySelector(".sb-screen-settings__sections");

    click(backupRow);
    await flush();
    click(dialogButton(screen, "primary"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(shells(screen)).toHaveLength(0);
    let flow = screen.querySelector(BACKUP_FLOW_TAG);
    expect(flow?.getAttribute("mode")).toBe("backup");
    expect(flow?.classList.contains("sb-screen-settings__backup-flow")).toBe(true);
    expect(screen.backupFlowMode).toBe("backup");
    expect(screen.querySelectorAll(BACKUP_FLOW_TAG)).toHaveLength(1);
    expect(screen.lastElementChild).toBe(flow);

    // The flow's own close removes it and returns focus to the row.
    emitAction(flow, { name: BACKUP_FLOW_CLOSE_ACTION });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();
    expect(screen.backupFlowMode).toBeNull();
    expect(document.activeElement).toBe(backupRow);

    // A close with nothing mounted is a no-op; a flow entry without the open
    // dialog mounts nothing.
    emitAction(sections, { name: BACKUP_FLOW_CLOSE_ACTION });
    emitAction(sections, { name: SETTINGS_ACTIONS.backupNow });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();

    // `Restore…` mounts the restore mode.
    click(backupRow);
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreBackup']"));
    await flush();
    expect(screen.openDialog).toBeNull();
    expect(screen.querySelector(BACKUP_FLOW_TAG)?.getAttribute("mode")).toBe("restore");
    expect(screen.backupFlowMode).toBe("restore");

    // A flow that removed itself before the next press is replaced cleanly.
    screen.querySelector(BACKUP_FLOW_TAG)?.remove();
    click(backupRow);
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreBackup']"));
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

  it("calls restore_starter_workouts once and renders the added/kept counts inside the dialog", async () => {
    const mounted = mountScreen();
    await flush();
    const screen = mounted.screen;
    const sections = screen.querySelector(".sb-screen-settings__sections");

    // The starter action is ignored outside the open dialog.
    emitAction(sections, { name: SETTINGS_ACTIONS.restoreStarters });
    await flush();
    expect(mounted.calls.filter((call) => call.command === "restore_starter_workouts")).toHaveLength(
      0
    );

    click(row(screen, "backup"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']"));
    await flush();
    const calls = mounted.calls.filter((call) => call.command === "restore_starter_workouts");
    expect(calls).toHaveLength(1);
    expect(calls[0]?.args).toBeUndefined();
    expect(screen.starterRestore).toEqual(starterAnswer());
    expect(screen.starterError).toBeNull();
    const shell = backupDialog(screen);
    const status = shell.querySelector<HTMLElement>(".sb-screen-settings__starter-status");
    expect(status?.hidden).toBe(false);
    expect(status?.textContent).toBe("2 added · 3 kept");
    expect(status?.getAttribute("data-added")).toBe("2");
    expect(status?.getAttribute("data-kept")).toBe("3");
    expect(shell.querySelector<HTMLElement>(".sb-screen-settings__starter-error")?.hidden).toBe(
      true
    );
  });

  it("renders zero counts for a malformed answer", async () => {
    const mounted = mountScreen({
      starterAnswer: { added: null, kept: null } as unknown as StarterRestoreDto
    });
    await flush();
    const screen = mounted.screen;
    click(row(screen, "backup"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']"));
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
    click(row(screen, "backup"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']"));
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
    expect(error?.getAttribute("role")).toBe("alert");
    expect(screen.querySelector<HTMLElement>(".sb-screen-settings__starter-status")?.hidden).toBe(
      true
    );
    // The dialog's inline error class stays free for the settings dialogs.
    expect(screen.querySelector(".sb-screen-settings__error-text")).toBeNull();
  });

  it("locks all three actions while restore_starter_workouts is in flight and drops late answers", async () => {
    const mounted = mountScreen({ deferRestoreStarters: true });
    await flush();
    const screen = mounted.screen;
    click(row(screen, "backup"));
    await flush();
    const shell = backupDialog(screen);
    const starters = shell.querySelector<HTMLElement>(
      ".sb-screen-settings__backup-action[action='restoreStarters']"
    );
    const restore = shell.querySelector<HTMLElement>(
      ".sb-screen-settings__backup-action[action='restoreBackup']"
    );
    const primary = dialogButton(screen, "primary");
    const close = dialogButton(screen, "secondary");

    click(starters);
    await flush();
    expect(starters?.hasAttribute("disabled")).toBe(true);
    expect(restore?.hasAttribute("disabled")).toBe(true);
    expect(primary.hasAttribute("disabled")).toBe(true);
    expect(close.hasAttribute("disabled")).toBe(false);
    click(starters);
    click(primary);
    click(restore);
    emitAction(shell, { name: SETTINGS_ACTIONS.restoreStarters });
    emitAction(shell, { name: SETTINGS_ACTIONS.backupNow });
    await flush();
    expect(mounted.calls.filter((call) => call.command === "restore_starter_workouts")).toHaveLength(
      1
    );
    expect(mounted.pendingStarter).toHaveLength(1);
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();

    mounted.pendingStarter[0]?.resolve(starterAnswer());
    await flush();
    expect(screen.starterRestore).toEqual(starterAnswer());
    expect(starters?.hasAttribute("disabled")).toBe(false);
    expect(restore?.hasAttribute("disabled")).toBe(false);
    expect(primary.hasAttribute("disabled")).toBe(false);

    // Reopening shows no count from the previous open.
    click(close);
    await flush();
    click(row(screen, "backup"));
    await flush();
    expect(screen.starterRestore).toBeNull();
    expect(
      backupDialog(screen).querySelector<HTMLElement>(".sb-screen-settings__starter-status")?.hidden
    ).toBe(true);

    // A close during a pending call drops the late answer.
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']"));
    await flush();
    expect(mounted.pendingStarter).toHaveLength(2);
    click(dialogButton(screen, "secondary"));
    await flush();
    expect(shells(screen)).toHaveLength(0);
    mounted.pendingStarter[1]?.resolve(starterAnswer());
    await flush();
    expect(screen.starterRestore).toBeNull();
    expect(screen.starterError).toBeNull();

    // A fresh Settings read drops the in-flight answer too.
    click(row(screen, "backup"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']"));
    await flush();
    expect(mounted.pendingStarter).toHaveLength(3);
    Settings.update(freshDto());
    await flush();
    expect(screen.openDialog).toBeNull();
    mounted.pendingStarter[2]?.resolve(starterAnswer());
    await flush();
    expect(screen.starterRestore).toBeNull();
  });

  it("drops late starter answers after unmount or a fresh read", async () => {
    // A late answer after unmount is dropped.
    const late = mountScreen({ deferRestoreStarters: true });
    await flush();
    click(row(late.screen, "backup"));
    await flush();
    click(late.screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']"));
    await flush();
    Settings.unmount();
    late.pendingStarter[0]?.resolve(starterAnswer());
    await flush();
    expect(late.screen.starterRestore).toBeNull();

    // A late failure after unmount is dropped too (not connected).
    const lateFail = mountScreen({ deferRestoreStarters: true });
    await flush();
    click(row(lateFail.screen, "backup"));
    await flush();
    click(
      lateFail.screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']")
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
    click(row(staleFail.screen, "backup"));
    await flush();
    click(
      staleFail.screen.querySelector(".sb-screen-settings__backup-action[action='restoreStarters']")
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
    click(row(screen, "backup"));
    await flush();
    click(dialogButton(screen, "primary"));
    await flush();
    emitAction(screen.querySelector(BACKUP_FLOW_TAG), { name: BACKUP_FLOW_CLOSE_ACTION });
    await flush();
    expect(screen.querySelector(BACKUP_FLOW_TAG)).toBeNull();
    expect(reads()).toBe(baseline);

    // A successful restore replaced the store: the close carries
    // `restored: true` and the screen re-reads its data once.
    click(row(screen, "backup"));
    await flush();
    click(screen.querySelector(".sb-screen-settings__backup-action[action='restoreBackup']"));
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
      SETTINGS_ACTIONS.openBackup,
      SETTINGS_ACTIONS.openDevices,
      SETTINGS_ACTIONS.backupNow,
      SETTINGS_ACTIONS.restoreBackup,
      SETTINGS_ACTIONS.deleteOld,
      SETTINGS_ACTIONS.deleteConfirm,
      SETTINGS_ACTIONS.deleteCancel,
      SETTINGS_ACTIONS.ftpSave,
      SETTINGS_ACTIONS.retentionApply,
      SETTINGS_ACTIONS.retentionCancel,
      SETTINGS_ACTIONS.restoreStarters,
      SETTINGS_ACTIONS.backupClose
    ]) {
      emitAction(sections, { name });
    }
    emitAction(sections, { name: SETTINGS_ACTIONS.ftpDecrease, delta: 5 });
    await flush();
    expect(mounted.screen.openDialog).toBeNull();
    expect(mounted.screen.backupFlowMode).toBeNull();
    expect(own).toEqual([]);
    // The Cluster row is present from the first render and always routes
    // (issue 759), even before the dto read answered.
    emitAction(sections, { name: SETTINGS_ACTIONS.openCluster });
    await flush();
    expect(own).toEqual([{ name: SETTINGS_ACTIONS.openCluster, route: "cluster" }]);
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

// ---- Issue 692: an open Settings screen reflects replicated changes ----------

describe("Settings live refresh (issue 692)", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  interface Live {
    root: HTMLElement;
    screen: ScreenSettings;
    calls: Call[];
    setDto(next: AthleteSettingsDto): void;
    setRetention(next: RetentionStateDto): void;
    setSync(next: SyncStatusDto): void;
    setCluster(next: unknown): void;
    setFail(next: boolean): void;
  }

  function liveMounted(): Live {
    const calls: Call[] = [];
    let dto = freshDto();
    let retention: RetentionStateDto = {
      policy: "keepForever",
      preview: { policy: "keepForever", rideCount: 0 }
    };
    let sync = freshSyncStatus();
    let cluster = structuredClone(clusterStateFixture) as unknown;
    let fail = false;
    const inner = createFixtureTransport("default");
    setTransport((command, args) => {
      calls.push({ command, args });
      if (fail) return Promise.reject({ message: "poll failed", retryable: true });
      switch (command) {
        case "athlete_settings":
          return Promise.resolve(structuredClone(dto));
        case "retention_state":
          return Promise.resolve(structuredClone(retention));
        case "sync_status":
          return Promise.resolve(structuredClone(sync));
        case "cluster_state":
          return Promise.resolve(structuredClone(cluster));
        default:
          return inner(command, args);
      }
    });
    const root = document.createElement("div");
    document.body.append(root);
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    return {
      root,
      screen,
      calls,
      setDto: (next) => {
        dto = next;
      },
      setRetention: (next) => {
        retention = next;
      },
      setSync: (next) => {
        sync = next;
      },
      setCluster: (next) => {
        cluster = next;
      },
      setFail: (next) => {
        fail = next;
      }
    };
  }

  const ftpNumber = (screen: ScreenSettings): string | null =>
    text(screen, ".sb-screen-settings__ftp .sb-settings-card__number");

  it("an open settings screen shows a replicated change within one poll", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    expect(ftpNumber(live.screen)).toBe("200");

    const changed = freshDto();
    changed.ftpW = 245;
    changed.ftpIsDefault = false;
    changed.effectiveFtpW = 245;
    live.setDto(changed);
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();

    expect(live.screen.dto?.ftpW).toBe(245);
    expect(ftpNumber(live.screen)).toBe("245");
    expect(live.root.querySelector("sb-screen-settings")).toBe(live.screen);
  });

  it("a poll never closes an open dialog or overwrites its draft", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    click(cardAction(card(live.screen, "ftp")));
    await flush();
    setInput(ftpInputOf(live.screen), "250");

    const changed = freshDto();
    changed.ftpW = 230;
    changed.ftpIsDefault = false;
    changed.effectiveFtpW = 230;
    live.setDto(changed);
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();

    expect(live.screen.openDialog).toBe("ftp");
    expect(ftpInputOf(live.screen).value).toBe("250");
    expect(live.screen.dto?.ftpW).toBe(200);

    press(ftpInputOf(live.screen), "Escape");
    await flush();
    expect(live.screen.openDialog).toBeNull();
    expect(live.screen.dto?.ftpW).toBe(230);
    expect(ftpNumber(live.screen)).toBe("230");
  });

  it("keeps a pending retention refresh until the open dialog closes", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    click(cardAction(card(live.screen, "ftp")));
    await flush();

    live.setRetention({
      policy: "months12",
      preview: { policy: "months12", rideCount: 3 }
    });
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS * 10);
    await flush();
    expect(live.screen.openDialog).toBe("ftp");
    expect(live.screen.retention?.policy).toBe("keepForever");

    press(ftpInputOf(live.screen), "Escape");
    await flush();
    expect(live.screen.retention?.policy).toBe("months12");
  });

  it("a poll with an unchanged answer renders nothing", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    const render = vi.spyOn(
      ScreenSettings.prototype as unknown as { render: () => void },
      "render"
    );
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS * 10);
    await flush();
    expect(render).not.toHaveBeenCalled();
    render.mockRestore();
    expect(live.screen.error).toBeNull();
  });

  it("a hidden document skips the poll tick and resumes when visible", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    const athleteReads = (): number =>
      live.calls.filter((call) => call.command === "athlete_settings").length;
    expect(athleteReads()).toBe(1);

    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    try {
      await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS * 3);
      await flush();
      expect(athleteReads()).toBe(1);
    } finally {
      delete (document as unknown as { hidden?: unknown }).hidden;
    }

    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();
    expect(athleteReads()).toBe(2);
  });

  it("unmount stops the poll and drops a late poll answer", async () => {
    vi.useFakeTimers();
    const inner = createFixtureTransport("default");
    const calls: string[] = [];
    let reads = 0;
    let answer: ((dto: AthleteSettingsDto) => void) | null = null;
    setTransport((command, args) => {
      calls.push(command);
      if (command === "athlete_settings") {
        reads += 1;
        if (reads === 1) return Promise.resolve(freshDto());
        return new Promise<AthleteSettingsDto>((resolve) => {
          answer = resolve;
        });
      }
      return inner(command, args);
    });
    const root = document.createElement("div");
    document.body.append(root);
    Settings.mount(root, { route: "settings", navigate: vi.fn() });
    const screen = root.querySelector("sb-screen-settings") as ScreenSettings;
    await flush();

    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();
    expect(reads).toBe(2);
    // A second tick while the first poll is in flight is skipped.
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();
    expect(reads).toBe(2);

    Settings.unmount();
    await flush();
    (answer as unknown as (dto: AthleteSettingsDto) => void)?.(measuredDto());
    await flush();
    expect(screen.dto?.ftpW).toBe(200);

    const after = calls.length;
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS * 3);
    await flush();
    expect(calls).toHaveLength(after);
  });

  it("refreshes the cluster row every tick and retention/sync every tenth tick", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    const count = (command: string): number =>
      live.calls.filter((call) => call.command === command).length;
    expect(count("cluster_state")).toBe(1);
    expect(count("retention_state")).toBe(1);
    expect(count("sync_status")).toBe(1);

    const changedCluster = structuredClone(clusterStateFixture) as {
      thisDevice: { name: string };
    };
    changedCluster.thisDevice.name = "LP-NEW";
    live.setCluster(changedCluster);
    const changedSync = freshSyncStatus();
    changedSync.lastSyncedAtEpochMs = 1797449999000;
    live.setSync(changedSync);
    live.setRetention({ policy: "months6", preview: { policy: "months6", rideCount: 2 } });

    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();
    expect(count("cluster_state")).toBe(2);
    expect(count("retention_state")).toBe(1);
    expect(count("sync_status")).toBe(1);
    expect(live.screen.clusterInfo?.thisDevice.name).toBe("LP-NEW");
    expect(live.screen.syncStatus?.lastSyncedAtEpochMs).not.toBe(1797449999000);
    expect(live.screen.retention?.policy).toBe("keepForever");

    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS * 8);
    await flush();
    expect(count("cluster_state")).toBe(10);
    expect(count("retention_state")).toBe(1);
    expect(count("sync_status")).toBe(1);
    expect(live.screen.syncStatus?.lastSyncedAtEpochMs).not.toBe(1797449999000);
    expect(live.screen.retention?.policy).toBe("keepForever");

    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();
    expect(count("cluster_state")).toBe(11);
    expect(count("retention_state")).toBe(2);
    expect(count("sync_status")).toBe(2);
    expect(live.screen.clusterInfo?.thisDevice.name).toBe("LP-NEW");
    expect(live.screen.syncStatus?.lastSyncedAtEpochMs).toBe(1797449999000);
    expect(live.screen.retention?.policy).toBe("months6");
  });

  it("flips the Cluster row to failed on a failed poll and recovers on the next good tick", async () => {
    vi.useFakeTimers();
    const live = liveMounted();
    await flush();
    live.setFail(true);
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS * 10);
    await flush();

    expect(live.screen.error).toBeNull();
    expect(live.screen.dto?.ftpW).toBe(200);
    expect(live.screen.retention?.policy).toBe("keepForever");
    expect(live.screen.syncStatus).not.toBeNull();
    expect(live.screen.clusterInfo).toBeNull();
    expect(live.screen.clusterReadFailed).toBe(true);
    const cluster = row(live.screen, "cluster");
    expect(cluster.hidden).toBe(false);
    expect(cluster.dataset.state).toBe("failed");
    expect(rowValue(cluster)).toBe("Could not read");

    live.setFail(false);
    await vi.advanceTimersByTimeAsync(SETTINGS_POLL_MS);
    await flush();
    expect(live.screen.clusterReadFailed).toBe(false);
    expect(row(live.screen, "cluster").dataset.state).toBe("ready");
    expect(rowValue(row(live.screen, "cluster"))).toBe("1 paired · 1 connected · Synced");
  });
});
