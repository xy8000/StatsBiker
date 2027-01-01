// <sb-screen-pair> DOM tests (UI-33, BLE plan order 11): the capability state
// rows from the one capability read (`diagnostics().capabilities`, UI-46), the
// scan and its scanning state, the mixed
// nearby list, the trainer confirm sheet (pair_device only on confirm), the
// direct sensor pair, the connected device, the nothing-found / failed /
// capabilities-only states, `Scan again`, the pre-ride 3 + 1 return, the wide
// composition and the module lifecycle.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import devicesEmptyFixture from "../../tests/fixtures/devices-empty.json";
import devicesStateFixture from "../../tests/fixtures/devices-state.json";
import diagnosticsFixture from "../../tests/fixtures/diagnostics.json";
import scanResultFixture from "../../tests/fixtures/scan-result.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import {
  setTransport,
  type CapabilityRowDto,
  type DevicesDto,
  type DiagnosticsDto,
  type ScanResultDto,
  type Transport
} from "../ipc";
import {
  PAIR_ACTIONS,
  PAIR_FAILURE_DEADLINE_MS,
  PAIR_SCAN_TIMEOUT_MS,
  ScreenPair,
  connectingLabel,
  deviceKindLabel,
  isConnectedRow,
  pairCapabilities,
  pairReasonKey,
  pairReasonText,
  pairTimeoutError,
  pairingLabel,
  sourceRowState,
  sourceStateLabel,
  tileState,
  tileStatusLabel
} from "./Pair";
import * as Pair from "./Pair";
import type { RouteName, ScreenContext } from "./screen";

const flush = async (turns = 30): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

interface Mounted {
  root: HTMLElement;
  screen: ScreenPair;
  headers: Array<{ title: string; subtitle: string }>;
  footers: Array<{ label: string; action: string; disabled: boolean }>;
  routed: Array<Record<string, unknown>>;
  own: Array<Record<string, unknown>>;
}

function scanDto(): ScanResultDto {
  return structuredClone(scanResultFixture) as ScanResultDto;
}

function devicesDto(): DevicesDto {
  return structuredClone(devicesStateFixture) as unknown as DevicesDto;
}

/** An empty `devices_state` answer (no connected device). */
function emptyDevicesDto(): DevicesDto {
  return structuredClone(devicesEmptyFixture) as unknown as DevicesDto;
}

/** `devices_state` with the default rows' states replaced in order. */
function devicesWithStates(...states: Array<[string, boolean?]>): DevicesDto {
  const dto = devicesDto();
  dto.devices = dto.devices.map((row, index) => {
    const entry = states[index];
    if (entry === undefined) return row;
    const [state, ready] = entry;
    return { ...row, line: { ...row.line, state, ready: ready ?? state === "ready" } };
  });
  return dto;
}

/** The four capability rows of the one capability read from the BLE / ANT+ flags. */
function capabilityRows(ble: boolean, ant: boolean): CapabilityRowDto[] {
  return [
    { row: "ble", state: ble ? "available" : "notOnThisDevice" },
    { row: "ant", state: ant ? "available" : "notOnThisDevice" },
    { row: "backgroundRecording", state: "notOnThisDevice" },
    { row: "notifications", state: "allowed" }
  ];
}

/** A `diagnostics` answer carrying the given capability rows (the one capability read). */
function diagnosticsWith(rows: CapabilityRowDto[] = capabilityRows(true, false)): DiagnosticsDto {
  const base = structuredClone(diagnosticsFixture) as DiagnosticsDto;
  return { ...base, capabilities: rows };
}

/** A `pair_device` answer carrying the paired device's ready device row. */
function pairedAnswer(
  id: string,
  name: string,
  kind: string,
  role: string
): DevicesDto {
  const dto = devicesDto();
  const base = dto.devices[0];
  if (base === undefined) throw new Error("devices fixture is empty");
  dto.devices = [
    {
      ...base,
      line: { ...base.line, id, name, role, state: "ready", ready: true },
      kind,
      signal: "good"
    }
  ];
  return dto;
}

/** A transport over the default fixture set with per-command overrides. */
function transportWith(
  handler: (
    command: string,
    args: Record<string, unknown> | undefined
  ) => Promise<unknown> | undefined
): { calls: Call[]; transport: Transport } {
  const inner = createFixtureTransport("default");
  const calls: Call[] = [];
  const transport: Transport = (command, args) => {
    calls.push({ command, args });
    const answer = handler(command, args);
    return answer === undefined ? inner(command, args) : answer;
  };
  return { calls, transport };
}

function deferred<T>(): {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
} {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

interface MountOptions {
  readonly wide?: boolean;
  readonly origin?: RouteName | null;
  readonly header?: boolean;
  readonly footer?: boolean;
}

function mountScreen(options: MountOptions = {}): Mounted {
  const root = document.createElement("div");
  document.body.append(root);
  const headers: Array<{ title: string; subtitle: string }> = [];
  const footers: Array<{ label: string; action: string; disabled: boolean }> = [];
  const routed: Array<Record<string, unknown>> = [];
  const own: Array<Record<string, unknown>> = [];
  const ctx: ScreenContext = {
    route: "pair",
    navigate: vi.fn(),
    wide: options.wide === true,
    ...(options.header === false
      ? {}
      : { setHeader: (title: string, subtitle: string) => headers.push({ title, subtitle }) }),
    ...(options.footer === false
      ? {}
      : {
          setFooterAction: (label: string, actionName: string, disabled = false) =>
            footers.push({ label, action: actionName, disabled })
        }),
    ...(options.origin === undefined || options.origin === null
      ? {}
      : { origin: options.origin })
  };
  Pair.mount(root, ctx);
  const screen = root.querySelector("sb-screen-pair") as ScreenPair;
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<Record<string, unknown>>).detail;
    if (detail === null || typeof detail !== "object") return;
    if ("route" in detail) routed.push({ ...detail, target: event.target });
    if (event.target === screen) own.push({ ...detail });
  });
  return { root, screen, headers, footers, routed, own };
}

/** Mount with a recording transport and return both. */
async function mountReady(
  handler: (
    command: string,
    args: Record<string, unknown> | undefined
  ) => Promise<unknown> | undefined,
  options: MountOptions = {}
): Promise<Mounted & { calls: Call[] }> {
  const { calls, transport } = transportWith(handler);
  setTransport(transport);
  const mounted = mountScreen(options);
  await flush();
  return { ...mounted, calls };
}

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function action(element: Element | null | undefined, detail?: unknown): void {
  if (element === null || element === undefined) throw new Error("action target missing");
  const init: CustomEventInit = { bubbles: true, cancelable: true };
  if (detail !== undefined) init.detail = detail;
  element.dispatchEvent(new CustomEvent("sb-action", init));
}

function tile(screen: ScreenPair, id: string): HTMLElement {
  const element = screen.querySelector<HTMLElement>(
    `.sb-screen-pair__device[data-device-id="${id}"]`
  );
  if (element === null) throw new Error(`tile missing: ${id}`);
  return element;
}

function clickTile(screen: ScreenPair, id: string): void {
  click(tile(screen, id).querySelector("sb-list-tile"));
}

function primaryButton(screen: ScreenPair): HTMLButtonElement {
  const button = screen.querySelector<HTMLButtonElement>(
    "sb-bottom-bar-two-action .sb-bottom-bar__slot--primary"
  );
  if (button === null) throw new Error("bar primary missing");
  return button;
}

function secondaryButton(screen: ScreenPair): HTMLButtonElement {
  const button = screen.querySelector<HTMLButtonElement>(
    "sb-bottom-bar-two-action .sb-bottom-bar__slot--secondary"
  );
  if (button === null) throw new Error("bar secondary missing");
  return button;
}

function sheet(screen: ScreenPair): HTMLElement | null {
  return screen.querySelector<HTMLElement>("sb-dialog-shell.sb-screen-pair__sheet-shell");
}

/** The failed phase's shared error dialog (F3); throws while it is closed. */
function errorDialog(screen: ScreenPair): HTMLElement {
  const dialog = screen.querySelector<HTMLElement>("sb-error-dialog");
  if (dialog === null) throw new Error("error dialog missing");
  return dialog;
}

/** The error dialog's text of one region (title, body, note). */
function errorText(screen: ScreenPair, selector: string): string {
  return errorDialog(screen).querySelector(selector)?.textContent ?? "";
}

function errorPrimary(screen: ScreenPair): HTMLElement {
  const button = errorDialog(screen).querySelector<HTMLElement>("sb-button-primary");
  if (button === null) throw new Error("error primary missing");
  return button;
}

function errorSecondary(screen: ScreenPair): HTMLElement {
  const button = errorDialog(screen).querySelector<HTMLElement>("sb-button-secondary");
  if (button === null) throw new Error("error secondary missing");
  return button;
}

function confirmPrimary(screen: ScreenPair): HTMLElement {
  const button = screen.querySelector<HTMLElement>(".sb-screen-pair__sheet sb-button-primary");
  if (button === null) throw new Error("sheet primary missing");
  return button;
}

function confirmCancel(screen: ScreenPair): HTMLElement {
  const button = screen.querySelector<HTMLElement>(".sb-screen-pair__sheet sb-button-secondary");
  if (button === null) throw new Error("sheet cancel missing");
  return button;
}

const TRAINER = "ble:aa:bb:cc:dd:ee:ff";
const TICKR = "ble:66:77:88:99:aa:bb";
// The same id the `devices_state` fixture uses for Assioma Duo, so the
// default `pair_device` answer carries the paired row (HR-Tracker, ISSUE-236).
const POWER = "ble:11:22:33:44:55:66";
const SPEED = "ble:33:44:55:66:77:88";
/** The remembered-but-asleep Garmin strap of the default scan fixture. */
const STRAP = "ble:44:55:66:77:88:99";

afterEach(() => {
  Pair.unmount();
  document.body.replaceChildren();
  setTransport(null);
});

describe("pair helpers", () => {
  it("labels the four kind words and prints an unknown word as-is", () => {
    expect(deviceKindLabel("trainer")).toBe(t("screens.pair.kind.trainer"));
    expect(deviceKindLabel("heartRate")).toBe(t("screens.pair.kind.heartRate"));
    expect(deviceKindLabel("cyclingPower")).toBe(t("screens.pair.kind.cyclingPower"));
    expect(deviceKindLabel("speedCadence")).toBe(t("screens.pair.kind.speedCadence"));
    expect(deviceKindLabel("somethingElse")).toBe("somethingElse");
  });

  it("composes the pairing progress caption from the device list", () => {
    expect(pairingLabel(scanDto().devices, POWER)).toBe(
      `${t("screens.pair.pairing")} Assioma Duo`
    );
    expect(pairingLabel(scanDto().devices, "ble:gone")).toBe(t("screens.pair.pairing"));
    expect(connectingLabel(scanDto().devices, STRAP)).toBe(
      `${t("screens.pair.connecting")} HRM-Pro Plus:123456`
    );
    expect(connectingLabel(scanDto().devices, "ble:gone")).toBe(t("screens.pair.connecting"));
    expect(PAIR_SCAN_TIMEOUT_MS).toBe(12000);
  });

  it("derives the trailing state word of a discovered tile (ISSUE-236)", () => {
    const [trainer, ready, asleep, power] = scanDto().devices;
    expect(tileState(trainer!)).toBe("pair");
    expect(tileStatusLabel(trainer!)).toBe(t("screens.pair.pair"));
    expect(tileState(ready!)).toBe("paired");
    expect(tileStatusLabel(ready!)).toBe(t("screens.pair.paired"));
    expect(tileState(asleep!)).toBe("connect");
    expect(tileStatusLabel(asleep!)).toBe(t("screens.pair.connect"));
    expect(tileState(power!)).toBe("pair");
  });

  it("names the failure reason from the vocabulary and never the raw message (F3)", () => {
    expect(pairReasonKey(null)).toBe("screens.pair.reason.unknown");
    expect(pairReasonText(null)).toBe(t("screens.pair.reason.unknown"));
    expect(
      pairReasonKey({
        message: "ble: D-Bus error",
        retryable: true,
        reason: "timeout",
        copyKey: "screens.pair.reason.timeout"
      })
    ).toBe("screens.pair.reason.timeout");
    // Without a copy key the reason word still names the sentence.
    expect(pairReasonText({ message: "raw", retryable: true, reason: "timeout" })).toBe(
      t("screens.pair.reason.timeout")
    );
    // An unknown copy key or word falls back to the `unknown` sentence.
    expect(
      pairReasonKey({
        message: "raw",
        retryable: false,
        reason: "somethingElse",
        copyKey: "screens.pair.reason.nope"
      })
    ).toBe("screens.pair.reason.unknown");
    expect(pairReasonText({ message: "raw", retryable: false })).toBe(
      t("screens.pair.reason.unknown")
    );
    // Every word of the nine-word vocabulary has its own sentence.
    const keys = [
      "screens.pair.reason.notFound",
      "screens.pair.reason.noAdapter",
      "screens.pair.reason.permissionDenied",
      "screens.pair.reason.busyOtherProgram",
      "screens.pair.reason.outOfSlots",
      "screens.pair.reason.timeout",
      "screens.pair.reason.unsupported",
      "screens.pair.reason.deviceRejected",
      "screens.pair.reason.unknown"
    ] as const;
    for (const key of keys) {
      const word = key.slice("screens.pair.reason.".length);
      expect(pairReasonText({ message: "raw", retryable: false, reason: word })).toBe(t(key));
    }
    expect(PAIR_FAILURE_DEADLINE_MS).toBe(95000);
    expect(pairTimeoutError()).toEqual({
      message: t("screens.pair.reason.timeout"),
      retryable: true,
      reason: "timeout",
      copyKey: "screens.pair.reason.timeout"
    });
  });
});

describe("pair screen capability state and scan", () => {
  it("reads the diagnostics capability rows then scans with the 12 s timeout and renders the mixed list", async () => {
    const mounted = await mountReady(() => undefined);
    const { screen, calls, headers } = mounted;

    expect(calls.map((call) => call.command)).toEqual([
      "diagnostics",
      "devices_state",
      "scan_devices",
      "devices_state"
    ]);
    const scans = calls.filter((call) => call.command === "scan_devices");
    expect(scans).toHaveLength(1);
    expect(scans[0]?.args).toEqual({ timeoutMs: PAIR_SCAN_TIMEOUT_MS });
    expect(headers).toEqual([]);
    expect(screen.phase).toBe("nearby");
    expect(screen.capabilities?.ble).toBe(true);
    expect(screen.devices).toHaveLength(5);
    expect(screen.getAttribute("data-route")).toBe("pair");
    expect(screen.getAttribute("data-layout")).toBe("compact");
    expect(screen.querySelector("sb-screen-header-phone h1")?.textContent).toBe(
      t("screens.pair.title")
    );
    expect(screen.querySelector("sb-tab-bar")).toBeNull();

    // Capability rows from the one capability read at mount.
    const ble = screen.querySelector<HTMLElement>('[data-capability="ble"]');
    const ant = screen.querySelector<HTMLElement>('[data-capability="ant"]');
    expect(ble?.textContent).toContain(t("screens.pair.capability.ble"));
    expect(ble?.textContent).toContain(t("screens.pair.capability.available"));
    expect(ant?.textContent).toContain(t("screens.pair.capability.ant"));
    expect(ant?.textContent).toContain(t("screens.pair.capability.notAvailable"));
    expect(screen.querySelector(".sb-screen-pair__capabilities")?.hasAttribute("hidden")).toBe(
      false
    );

    // The mixed nearby list: one tile per discovered device with its kind word.
    const rows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-pair__device")];
    expect(rows.map((row) => row.getAttribute("data-kind"))).toEqual([
      "trainer",
      "heartRate",
      "heartRate",
      "cyclingPower",
      "speedCadence"
    ]);
    expect(rows.map((row) => row.getAttribute("data-paired"))).toEqual([
      "false",
      "true",
      "true",
      "false",
      "false"
    ]);
    expect(rows.map((row) => row.getAttribute("data-ready"))).toEqual([
      "false",
      "true",
      "false",
      "false",
      "false"
    ]);
    const metas = rows.map(
      (row) => row.querySelector(".sb-list-tile__meta")?.textContent ?? ""
    );
    expect(metas).toEqual([
      t("screens.pair.kind.trainer"),
      t("screens.pair.kind.heartRate"),
      t("screens.pair.kind.heartRate"),
      t("screens.pair.kind.cyclingPower"),
      t("screens.pair.kind.speedCadence")
    ]);
    // An already-paired device that is connected right now reads `Paired` and
    // is not a button; the others carry the `Pair` link and are the tile
    // button; a remembered-but-off strap reads `Connect` (HR-Tracker).
    const pairedTile = tile(screen, TICKR).querySelector("sb-list-tile");
    // issue 732: every scan tile's title is a one-line name cell with the full
    // device name in title.
    for (const row of rows) {
      const title = row.querySelector<HTMLElement>(".sb-list-tile__title");
      expect(title?.classList.contains("sb-name-cell")).toBe(true);
      expect(title?.getAttribute("title")).toBe(title?.textContent);
    }
    expect(pairedTile?.getAttribute("role")).toBeNull();
    expect(pairedTile?.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.pair.paired")
    );
    const connectTile = tile(screen, STRAP).querySelector("sb-list-tile");
    expect(connectTile?.getAttribute("role")).toBe("button");
    expect(connectTile?.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.pair.connect")
    );
    const openTile = tile(screen, TRAINER).querySelector("sb-list-tile");
    expect(openTile?.getAttribute("role")).toBe("button");
    expect(openTile?.getAttribute("tabindex")).toBe("0");
    expect(openTile?.querySelector(".sb-list-tile__status")?.textContent).toBe(
      t("screens.pair.pair")
    );

    // The master's trainer note and the bottom bar.
    expect(screen.querySelector(".sb-screen-pair__note")?.textContent).toBe(
      t("screens.pair.trainerNote")
    );
    expect(screen.querySelector(".sb-screen-pair__note")?.hasAttribute("hidden")).toBe(false);
    expect(primaryButton(screen).textContent).toBe(t("screens.pair.scanAgain"));
    expect(primaryButton(screen).disabled).toBe(false);
    expect(secondaryButton(screen).textContent).toBe(t("common.back"));
    expect(secondaryButton(screen).disabled).toBe(false);
    // No wide actions row in the body: the wide primary lives in the shell
    // footer now (ISSUE-249) and compact never writes a footer.
    expect(screen.querySelector(".sb-screen-pair__wide-actions")).toBeNull();
    expect(mounted.footers).toEqual([]);
    // A render with the same device list reuses the rows (signature guard).
    screen.wide = false;
    await flush();
    expect(screen.querySelectorAll(".sb-screen-pair__device")).toHaveLength(5);
  });

  it("shows the spinner in the available Scan-sources row while scanning and never on the unavailable one (ISSUE-255/268)", async () => {
    const pending = deferred<ScanResultDto>();
    const { calls, transport } = transportWith((command) =>
      command === "scan_devices" ? pending.promise : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    expect(screen.phase).toBe("scanning");
    // ISSUE-255/268: the scanning state lives on the capability (Scan sources)
    // rows — the BLE source is available and scans; ANT+ is not available on
    // this platform and never animates. The per-kind scan block is gone and
    // the 4 px track below the row is gone; the spinner sits in the row.
    expect(screen.querySelector(".sb-screen-pair__scan")).toBeNull();
    expect(screen.querySelectorAll("[class*='sb-screen-pair__scan']")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-pair__source-track")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-pair__source-fill")).toHaveLength(0);
    const ble = screen.querySelector<HTMLElement>(
      '.sb-screen-pair__source[data-capability="ble"]'
    );
    const ant = screen.querySelector<HTMLElement>(
      '.sb-screen-pair__source[data-capability="ant"]'
    );
    expect(ble?.getAttribute("data-state")).toBe("scanning");
    expect(ble?.textContent).toContain(t("screens.pair.capability.ble"));
    expect(ble?.textContent).toContain(t("screens.pair.capability.scanning"));
    // The spinner is in the row (before the PrefRow) and only the scanning
    // state shows it; the unavailable ANT+ row keeps its spinner hidden.
    const bleSpinner = ble?.querySelector(".sb-screen-pair__spinner");
    expect(bleSpinner).not.toBeNull();
    expect(bleSpinner?.getAttribute("aria-hidden")).toBe("true");
    expect(ble?.firstElementChild).toBe(bleSpinner);
    expect(screen.querySelectorAll(".sb-screen-pair__source .sb-screen-pair__spinner")).toHaveLength(2);
    expect(screen.querySelectorAll(".sb-screen-pair__progress-fill")).toHaveLength(1);
    expect(ant?.getAttribute("data-state")).toBe("unavailable");
    expect(ant?.textContent).toContain(t("screens.pair.capability.ant"));
    expect(ant?.textContent).toContain(t("screens.pair.capability.notAvailable"));
    expect(ant?.getAttribute("data-state")).not.toBe("scanning");
    // The single pairing/connecting progress line stays hidden while scanning.
    expect(screen.querySelector<HTMLElement>(".sb-screen-pair__progress")?.hasAttribute("hidden")).toBe(
      true
    );
    const hint = screen.querySelector<HTMLElement>(".sb-screen-pair__hint");
    expect(hint?.hasAttribute("hidden")).toBe(false);
    expect(hint?.textContent).toContain(t("screens.pair.hint.label"));
    expect(hint?.textContent).toContain(t("screens.pair.hint.body"));
    expect(primaryButton(screen).textContent).toBe(t("screens.pair.stopScan"));
    expect(primaryButton(screen).disabled).toBe(false);
    // The capability card itself is there while scanning.
    expect(screen.querySelector(".sb-screen-pair__capabilities")?.hasAttribute("hidden")).toBe(
      false
    );

    // Stop scan cancels the running scan through `stop_scan`, once (a second
    // press is ignored) and keeps the pending answer: the scan resolves with
    // what it saw so far and that list renders (ISSUE-235).
    click(primaryButton(screen));
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    expect(screen.phase).toBe("scanning");
    expect(primaryButton(screen).disabled).toBe(true);
    action(screen.querySelector(".sb-screen-pair__capabilities"), {
      name: PAIR_ACTIONS.stop
    });
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    pending.resolve(scanDto());
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelector<HTMLElement>(".sb-screen-pair__progress")?.hasAttribute("hidden")).toBe(
      true
    );
    // After the window the available row returns to `Available` (the
    // spinner's CSS hides it by data-state); the unavailable row keeps its
    // word and never scanned.
    expect(ble?.getAttribute("data-state")).toBe("idle");
    expect(ble?.textContent).toContain(t("screens.pair.capability.available"));
    expect(ble?.textContent).not.toContain(t("screens.pair.capability.scanning"));
    expect(screen.querySelectorAll(".sb-screen-pair__source-track")).toHaveLength(0);
    expect(screen.querySelectorAll(".sb-screen-pair__source-fill")).toHaveLength(0);
    expect(ant?.getAttribute("data-state")).toBe("unavailable");
    expect(ant?.textContent).toContain(t("screens.pair.capability.notAvailable"));
    expect(ant?.getAttribute("data-state")).not.toBe("scanning");
    expect(hint?.hasAttribute("hidden")).toBe(true);
    expect(screen.querySelectorAll(".sb-screen-pair__device")).toHaveLength(5);
    expect(primaryButton(screen).textContent).toBe(t("screens.pair.scanAgain"));
    expect(primaryButton(screen).disabled).toBe(false);
  });

  it("derives the Scan-sources row state and word from availability and the scan phase (ISSUE-255)", () => {
    expect(sourceRowState(true, true)).toBe("scanning");
    expect(sourceRowState(true, false)).toBe("idle");
    expect(sourceRowState(false, true)).toBe("unavailable");
    expect(sourceRowState(false, false)).toBe("unavailable");
    expect(sourceStateLabel("scanning")).toBe(t("screens.pair.capability.scanning"));
    expect(sourceStateLabel("idle")).toBe(t("screens.pair.capability.available"));
    expect(sourceStateLabel("unavailable")).toBe(t("screens.pair.capability.notAvailable"));
  });

  it("derives the pair capability statements from the capability matrix rows (UI-46)", () => {
    expect(pairCapabilities(capabilityRows(true, false))).toEqual({ ble: true, ant: false });
    expect(pairCapabilities(capabilityRows(false, true))).toEqual({ ble: false, ant: true });
    // `allowed` is the permitted word of the matrix (background recording,
    // notifications) and counts as usable like `available`.
    expect(
      pairCapabilities([
        { row: "ble", state: "allowed" },
        { row: "ant", state: "denied" }
      ])
    ).toEqual({ ble: true, ant: false });
    expect(
      pairCapabilities([
        { row: "ble", state: "notAsked" },
        { row: "ant", state: "notOnThisDevice" }
      ])
    ).toEqual({ ble: false, ant: false });
    // A malformed or missing list never reads as available.
    expect(pairCapabilities([])).toEqual({ ble: false, ant: false });
    expect(pairCapabilities(null)).toEqual({ ble: false, ant: false });
    expect(pairCapabilities(undefined)).toEqual({ ble: false, ant: false });
    expect(
      pairCapabilities([null as unknown as CapabilityRowDto, { row: "ble", state: "  " }])
    ).toEqual({ ble: false, ant: false });
  });

  it("renders its capability rows from the diagnostics capability matrix and re-renders a flipped capability (UI-46)", async () => {
    let rows = capabilityRows(true, false);
    const { calls, transport } = transportWith((command) =>
      command === "diagnostics" ? Promise.resolve(diagnosticsWith(rows)) : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    // The pair surface reads the same `diagnostics` DTO the diagnostics
    // screen prints — there is no `capabilities()` probe call.
    expect(calls.map((call) => call.command)).toEqual([
      "diagnostics",
      "devices_state",
      "scan_devices",
      "devices_state"
    ]);
    expect(calls.filter((call) => call.command === "capabilities")).toHaveLength(0);
    expect(screen.phase).toBe("nearby");
    expect(screen.capabilityRows).toEqual(rows);
    const ble = screen.querySelector<HTMLElement>('[data-capability="ble"]');
    const ant = screen.querySelector<HTMLElement>('[data-capability="ant"]');
    expect(ble?.textContent).toContain(t("screens.pair.capability.available"));
    expect(ant?.textContent).toContain(t("screens.pair.capability.notAvailable"));

    // The capability flips: the next read re-renders both rows from the DTO.
    rows = capabilityRows(false, true);
    screen.begin(null);
    await flush();
    expect(screen.phase).toBe("unavailable");
    expect(screen.capabilities).toEqual({ ble: false, ant: true });
    expect(
      screen.querySelector<HTMLElement>('[data-capability="ble"]')?.textContent
    ).toContain(t("screens.pair.capability.notAvailable"));
    expect(
      screen.querySelector<HTMLElement>('[data-capability="ant"]')?.textContent
    ).toContain(t("screens.pair.capability.available"));
  });

  it("reads a diagnostics answer without a capability array as an empty matrix (UI-46)", async () => {
    const { transport } = transportWith((command) =>
      command === "diagnostics"
        ? Promise.resolve({
            ...diagnosticsWith(),
            capabilities: null as unknown as CapabilityRowDto[]
          })
        : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("unavailable");
    expect(screen.capabilityRows).toEqual([]);
    expect(screen.capabilities).toEqual({ ble: false, ant: false });
    expect(
      screen.querySelector<HTMLElement>('[data-capability="ble"]')?.textContent
    ).toContain(t("screens.pair.capability.notAvailable"));
    expect(
      screen.querySelector<HTMLElement>('[data-capability="ant"]')?.textContent
    ).toContain(t("screens.pair.capability.notAvailable"));
  });

  it("has no capability statement while the diagnostics read is in flight (UI-46)", async () => {
    const pending = deferred<DiagnosticsDto>();
    setTransport(
      transportWith((command) => (command === "diagnostics" ? pending.promise : undefined)).transport
    );
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("loading");
    expect(screen.capabilities).toBeNull();
    expect(screen.capabilityRows).toBeNull();
    pending.resolve(diagnosticsWith());
    await flush();
    expect(screen.capabilities).toEqual({ ble: true, ant: false });
  });

  it("animates every available source row when the platform reports it (ANT+ available)", async () => {
    const pending = deferred<ScanResultDto>();
    const { transport } = transportWith((command) => {
      if (command === "diagnostics") return Promise.resolve(diagnosticsWith(capabilityRows(true, true)));
      if (command === "scan_devices") return pending.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("scanning");
    const sources = [...screen.querySelectorAll<HTMLElement>(".sb-screen-pair__source")];
    expect(sources.map((row) => row.getAttribute("data-capability"))).toEqual(["ble", "ant"]);
    expect(sources.map((row) => row.getAttribute("data-state"))).toEqual(["scanning", "scanning"]);
    expect(screen.querySelectorAll(".sb-screen-pair__source .sb-screen-pair__spinner")).toHaveLength(2);
    pending.resolve({ devices: [] });
    await flush();
    expect(screen.phase).toBe("nothing");
    expect(
      sources.map((row) => row.getAttribute("data-state"))
    ).toEqual(["idle", "idle"]);
    expect(screen.querySelectorAll(".sb-screen-pair__source-track")).toHaveLength(0);
  });

  it("pins the scan-spinner slot and no-track CSS contract (ISSUE-268, issue 499)", () => {
    const css = readFileSync(resolve(process.cwd(), "src/screens/Pair.css"), "utf8");
    expect(css).toContain(".sb-screen-pair__spinner");
    // The ring itself is the shared `.sb-spinner` (ui/src/lib/spinner.css): the
    // Pair sheet keeps the slot class and the gate, never a second spinner.
    expect(css).not.toContain("@keyframes sb-pair-spin");
    const shared = readFileSync(resolve(process.cwd(), "src/lib/spinner.css"), "utf8");
    expect(shared).toContain(".sb-spinner");
    expect(shared).toContain("@keyframes sb-spin");
    expect(css).not.toContain(".sb-screen-pair__source-track");
    expect(css).not.toContain(".sb-screen-pair__source-fill");
    // The reduced-motion resting picture is the global base.css rule: the
    // spinner never adds its own override that would keep turning.
    const base = readFileSync(resolve(process.cwd(), "src/theme/base.css"), "utf8");
    expect(base).toContain("prefers-reduced-motion: reduce");
  });

  it("indents only the Scan-sources row and leaves the PrefRow divider full width (ISSUE-284)", () => {
    const css = readFileSync(resolve(process.cwd(), "src/screens/Pair.css"), "utf8");
    // The spinner slot indent sits on the row (label/value); the PrefRow host
    // is not padded, so the component's own divider starts at the card
    // content edge and spans the full card content width.
    expect(css).toMatch(
      /\.sb-screen-pair__source \.sb-pref-row__row\s*\{\s*padding-inline-start:\s*var\(--space-5\);/
    );
    expect(css).not.toMatch(/\.sb-screen-pair__source \.sb-pref-row\s*\{/);
    // The contract component's stylesheet keeps its unprefixed, full-width
    // row — the indent is screen-local, never moved into PrefRow.
    const prefRow = readFileSync(resolve(process.cwd(), "src/components/PrefRow.css"), "utf8");
    expect(prefRow).not.toContain("padding-inline-start");
  });

  it("drops a late scan rejection after the screen unmounted and ignores a paired tile press", async () => {
    const pending = deferred<ScanResultDto>();
    const { transport } = transportWith((command) =>
      command === "scan_devices" ? pending.promise : undefined
    );
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("scanning");
    // Unmount while the scan is open: the late rejection is dropped.
    screen.remove();
    pending.reject(new Error("late scan failure"));
    await flush();
    expect(screen.phase).toBe("scanning");

    // A synthetic press on an already paired (inert) tile does nothing.
    const ready = await mountReady(() => undefined);
    await flush();
    const pairedRow = tile(ready.screen, "ble:66:77:88:99:aa:bb");
    expect(pairedRow.getAttribute("data-paired")).toBe("true");
    expect(pairedRow.getAttribute("data-ready")).toBe("true");
    action(pairedRow.querySelector("sb-list-tile"), { name: PAIR_ACTIONS.device });
    await flush();
    expect(ready.calls.filter((call) => call.command === "pair_device")).toHaveLength(0);
    expect(ready.screen.confirmDevice).toBeNull();
  });

  it("re-enables Stop scan when the cancel itself fails and still renders the scan answer", async () => {
    const pending = deferred<ScanResultDto>();
    const { calls, transport } = transportWith((command) => {
      if (command === "scan_devices") return pending.promise;
      if (command === "stop_scan") return Promise.reject(new Error("no scan running"));
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("scanning");

    click(primaryButton(screen));
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    expect(screen.phase).toBe("scanning");
    expect(primaryButton(screen).disabled).toBe(false);

    // The operator can press Stop scan again; the scan's own answer decides
    // the state as before.
    click(primaryButton(screen));
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(2);
    pending.resolve({ devices: [] });
    await flush();
    expect(screen.phase).toBe("nothing");
    expect(screen.querySelector(".sb-screen-pair__empty")?.hasAttribute("hidden")).toBe(false);
  });

  it("disables the scan with ble: false, names the reason and never calls scan_devices", async () => {
    const mounted = await mountReady((command) =>
      command === "diagnostics" ? Promise.resolve(diagnosticsWith(capabilityRows(false, true))) : undefined
    );
    const { screen, calls } = mounted;

    expect(calls.map((call) => call.command)).toEqual(["diagnostics", "devices_state"]);
    expect(screen.phase).toBe("unavailable");
    const ble = screen.querySelector<HTMLElement>('[data-capability="ble"]');
    const ant = screen.querySelector<HTMLElement>('[data-capability="ant"]');
    expect(ble?.textContent).toContain(t("screens.pair.capability.notAvailable"));
    expect(ant?.textContent).toContain(t("screens.pair.capability.available"));

    const empty = screen.querySelector<HTMLElement>(".sb-screen-pair__empty");
    expect(empty?.hasAttribute("hidden")).toBe(false);
    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("screens.pair.unavailable.title")
    );
    expect(empty?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      t("screens.pair.unavailable.body")
    );
    expect(primaryButton(screen).textContent).toBe(t("screens.pair.scanAgain"));
    expect(primaryButton(screen).disabled).toBe(true);
    // The disabled bar button cannot be activated, and the scan action is a
    // no-op with ble: false — scan_devices is never called.
    click(primaryButton(screen));
    action(screen.querySelector(".sb-screen-pair__capabilities"), {
      name: PAIR_ACTIONS.scan
    });
    await flush();
    expect(calls.filter((call) => call.command === "scan_devices")).toHaveLength(0);
    expect(screen.phase).toBe("unavailable");
  });

  it("renders the nothing-found empty state with the 60 s note and Scan again", async () => {
    const mounted = await mountReady((command) =>
      command === "scan_devices" ? Promise.resolve({ devices: [] }) : undefined
    );
    const { screen, calls } = mounted;
    expect(screen.phase).toBe("nothing");
    const empty = screen.querySelector<HTMLElement>(".sb-screen-pair__empty");
    expect(empty?.hasAttribute("hidden")).toBe(false);
    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      t("screens.pair.nothing.title")
    );
    expect(empty?.querySelector(".sb-empty-state__body")?.hasAttribute("hidden")).toBe(true);
    expect(empty?.querySelector(".sb-empty-state__action")?.hasAttribute("hidden")).toBe(true);
    expect(screen.querySelector(".sb-screen-pair__nearby")?.textContent).toContain(
      t("screens.pair.nothing.label")
    );
    expect(screen.querySelector(".sb-screen-pair__device-list")?.hasAttribute("hidden")).toBe(
      true
    );
    expect(screen.querySelector(".sb-screen-pair__note")?.textContent).toBe(
      t("screens.pair.nothing.note")
    );
    expect(screen.querySelector(".sb-screen-pair__note")?.hasAttribute("hidden")).toBe(false);

    // Scan again re-runs scan_devices(12000).
    click(primaryButton(screen));
    await flush();
    const scans = calls.filter((call) => call.command === "scan_devices");
    expect(scans).toHaveLength(2);
    expect(scans[1]?.args).toEqual({ timeoutMs: PAIR_SCAN_TIMEOUT_MS });
  });

  it("treats a scan answer without a device array as nothing found", async () => {
    const mounted = await mountReady((command) =>
      command === "scan_devices" ? Promise.resolve({}) : undefined
    );
    expect(mounted.screen.phase).toBe("nothing");
  });

  it("re-reads the diagnostics capability rows first when the capability read failed, then scans on Scan again", async () => {
    let capabilitiesCalls = 0;
    const mounted = await mountReady((command) => {
      if (command !== "diagnostics") return undefined;
      capabilitiesCalls += 1;
      if (capabilitiesCalls === 1) return Promise.reject(new Error("probe failed"));
      return Promise.resolve(diagnosticsWith());
    });
    const { screen, calls } = mounted;

    expect(screen.phase).toBe("failed");
    expect(calls.map((call) => call.command)).toEqual(["diagnostics", "devices_state"]);
    // F3: the failure is the shared error dialog — title by the command, the
    // vocabulary's reason sentence (a DTO without a reason word prints
    // `unknown`), never the raw message the DTO carries.
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.scan"));
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(t("screens.pair.reason.unknown"));
    expect(errorDialog(screen).textContent).not.toContain("probe failed");
    expect(screen.error?.message).toBe("probe failed");
    expect(screen.querySelector(".sb-screen-pair__capabilities")?.hasAttribute("hidden")).toBe(
      true
    );
    // The scan was never tried and the dialog offers Scan again (not retryable).
    expect(calls.filter((call) => call.command === "scan_devices")).toHaveLength(0);
    expect(primaryButton(screen).textContent).toBe(t("screens.pair.scanAgain"));
    expect(primaryButton(screen).disabled).toBe(false);
    expect(errorPrimary(screen).textContent).toBe(t("screens.pair.scanAgain"));

    click(errorPrimary(screen));
    await flush();
    expect(calls.map((call) => call.command)).toEqual([
      "diagnostics",
      "devices_state",
      "diagnostics",
      "devices_state",
      "scan_devices",
      "devices_state"
    ]);
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
  });

  it("renders a rejected scan with its reason and a working Scan again", async () => {
    let scanCalls = 0;
    const mounted = await mountReady((command) => {
      if (command !== "scan_devices") return undefined;
      scanCalls += 1;
      if (scanCalls === 1) return Promise.reject(new Error("adapter busy"));
      return Promise.resolve(scanDto());
    });
    const { screen, calls } = mounted;

    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.scan"));
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(t("screens.pair.reason.unknown"));
    expect(errorDialog(screen).textContent).not.toContain("adapter busy");
    // No dead rows: the failed view carries no option row, only the reason.
    expect(screen.querySelectorAll("sb-list-tile")).toHaveLength(0);

    click(errorPrimary(screen));
    await flush();
    const scans = calls.filter((call) => call.command === "scan_devices");
    expect(scans).toHaveLength(2);
    expect(scans[1]?.args).toEqual({ timeoutMs: PAIR_SCAN_TIMEOUT_MS });
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelectorAll(".sb-screen-pair__device")).toHaveLength(5);
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
  });

  it("stops a rescan through stop_scan and renders the partial list the scan answers", async () => {
    let scanCalls = 0;
    const secondScan = deferred<ScanResultDto>();
    const { calls, transport } = transportWith((command) => {
      if (command !== "scan_devices") return undefined;
      scanCalls += 1;
      return scanCalls === 1 ? Promise.resolve(scanDto()) : secondScan.promise;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("nearby");

    // Scan again enters the scanning state with the previous list still known.
    click(primaryButton(screen));
    await flush();
    expect(screen.phase).toBe("scanning");
    expect(primaryButton(screen).textContent).toBe(t("screens.pair.stopScan"));
    click(primaryButton(screen));
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    // The cancelled scan answers what it saw so far (nothing here): the
    // nothing-found state renders instead of the previous list.
    secondScan.resolve({ devices: [] });
    await flush();
    expect(screen.phase).toBe("nothing");
    expect(screen.querySelectorAll(".sb-screen-pair__device")).toHaveLength(0);
    expect(screen.querySelector(".sb-screen-pair__empty")?.hasAttribute("hidden")).toBe(false);
  });

  it("ignores scan actions while loading and stop actions while not scanning", async () => {
    const pendingCaps = deferred<DiagnosticsDto>();
    setTransport(
      transportWith((command) =>
        command === "diagnostics" ? pendingCaps.promise : undefined
      ).transport
    );
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("loading");
    action(screen.querySelector(".sb-screen-pair__capabilities"), {
      name: PAIR_ACTIONS.scan
    });
    await flush();
    expect(screen.phase).toBe("loading");
    pendingCaps.resolve(diagnosticsWith());
    await flush();
    expect(screen.phase).toBe("nearby");

    // Stop scan outside the scanning state is a no-op.
    action(screen.querySelector(".sb-screen-pair__capabilities"), {
      name: PAIR_ACTIONS.stop
    });
    await flush();
    expect(screen.phase).toBe("nearby");
  });

  it("leaves quietly when the cancel on unmount fails", async () => {
    const pending = deferred<ScanResultDto>();
    const { calls, transport } = transportWith((command) => {
      if (command === "scan_devices") return pending.promise;
      if (command === "stop_scan") return Promise.reject(new Error("bridge gone"));
      return undefined;
    });
    setTransport(transport);
    const mounted = mountScreen();
    await flush();
    expect(mounted.screen.phase).toBe("scanning");
    expect(() => Pair.unmount()).not.toThrow();
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    expect(mounted.root.querySelector("sb-screen-pair")).toBeNull();
  });

  it("ignores late capability and scan answers after unmount", async () => {
    const pendingCaps = deferred<DiagnosticsDto>();
    setTransport(
      transportWith((command) =>
        command === "diagnostics" ? pendingCaps.promise : undefined
      ).transport
    );
    const first = mountScreen();
    await flush();
    Pair.unmount();
    pendingCaps.reject(new Error("late failure"));
    await flush();
    expect(first.screen.phase).toBe("loading");

    const pendingScan = deferred<ScanResultDto>();
    const { calls, transport } = transportWith((command) =>
      command === "scan_devices" ? pendingScan.promise : undefined
    );
    setTransport(transport);
    const second = mountScreen();
    await flush();
    expect(second.screen.phase).toBe("scanning");
    // Leaving while a scan runs releases the backend scan once.
    Pair.unmount();
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    pendingScan.resolve(scanDto());
    await flush();
    expect(second.screen.phase).toBe("scanning");
  });

  it("ignores a capability answer overtaken by a new pair surface begin()", async () => {
    const first = deferred<DiagnosticsDto>();
    let capCalls = 0;
    setTransport(
      transportWith((command) => {
        if (command !== "diagnostics") return undefined;
        capCalls += 1;
        return capCalls === 1 ? first.promise : Promise.resolve(diagnosticsWith());
      }).transport
    );
    const { screen } = mountScreen();
    await flush();
    // A second begin() (fresh mount of the route) supersedes the first read.
    screen.begin(null);
    await flush();
    expect(screen.phase).toBe("nearby");
    first.resolve(diagnosticsWith(capabilityRows(false, false)));
    await flush();
    expect(screen.phase).toBe("nearby");
  });

  it("ignores a rejected capability answer overtaken by a new begin()", async () => {
    const first = deferred<DiagnosticsDto>();
    let capCalls = 0;
    setTransport(
      transportWith((command) => {
        if (command !== "diagnostics") return undefined;
        capCalls += 1;
        return capCalls === 1 ? first.promise : Promise.resolve(diagnosticsWith());
      }).transport
    );
    const { screen } = mountScreen();
    await flush();
    screen.begin(null);
    await flush();
    expect(screen.phase).toBe("nearby");
    first.reject(new Error("late failure"));
    await flush();
    expect(screen.phase).toBe("nearby");
  });
});

describe("pair screen nearby list and pairing", () => {
  it("opens the confirm sheet for a trainer and calls pair_device only on confirm", async () => {
    const { screen, calls } = await mountReady(() => undefined);

    clickTile(screen, TRAINER);
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.confirmDevice?.id).toBe(TRAINER);
    let shell = sheet(screen);
    expect(shell).not.toBeNull();
    expect(shell?.querySelector(".sb-dialog-form__title")?.textContent).toBe(
      t("screens.pair.confirm.title")
    );
    expect(shell?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      `Wahoo Kickr · ${t("screens.pair.confirm.line")}`
    );
    expect(confirmPrimary(screen).textContent).toBe(t("screens.pair.confirm.primary"));
    expect(confirmCancel(screen).textContent).toBe(t("screens.pair.confirm.cancel"));
    // Nothing is sent while the sheet is only open.
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    // Cancel closes without pairing.
    click(confirmCancel(screen));
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(screen.confirmDevice).toBeNull();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    // A scrim tap cancels too.
    clickTile(screen, TRAINER);
    await flush();
    shell = sheet(screen);
    click(shell);
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    // Escape cancels; another key does not.
    clickTile(screen, TRAINER);
    await flush();
    screen.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true }));
    await flush();
    expect(sheet(screen)).not.toBeNull();
    screen.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })
    );
    await flush();
    expect(sheet(screen)).toBeNull();

    // The close control cancels as well.
    clickTile(screen, TRAINER);
    await flush();
    const close = screen.querySelector<HTMLButtonElement>(".sb-dialog-form__close");
    expect(close).not.toBeNull();
    click(close);
    await flush();
    expect(sheet(screen)).toBeNull();

    // Confirm calls pair_device with the device id and shows the connected device.
    clickTile(screen, TRAINER);
    await flush();
    click(confirmPrimary(screen));
    await flush();
    const pairCalls = calls.filter((call) => call.command === "pair_device");
    expect(pairCalls).toHaveLength(1);
    expect(pairCalls[0]?.args).toEqual({ deviceId: TRAINER });
    expect(sheet(screen)).toBeNull();
    expect(screen.phase).toBe("paired");
    const connected = screen.querySelector<HTMLElement>(".sb-screen-pair__connected");
    expect(connected?.hasAttribute("hidden")).toBe(false);
    expect(connected?.textContent).toContain("Connected");
    const row = connected?.querySelector(".sb-screen-pair__connected-row");
    expect(row?.getAttribute("data-device-id")).toBe(TRAINER);
    expect(row?.getAttribute("data-ready")).toBe("true");
    expect(row?.querySelector(".sb-device-row__name")?.textContent).toBe("Wahoo Kickr");
    const connectedName = row?.querySelector<HTMLElement>(".sb-device-row__name");
    expect(connectedName?.classList.contains("sb-name-cell")).toBe(true);
    expect(connectedName?.getAttribute("title")).toBe("Wahoo Kickr");
    expect(row?.querySelector(".sb-device-row__meta")?.textContent).toBe(
      t("screens.pair.kind.trainer")
    );
    expect(row?.querySelector(".sb-device-row__state")?.textContent).toBe("Ready");
    // The list is hidden now; the paired device is marked paired.
    expect(screen.querySelector(".sb-screen-pair__nearby")?.hasAttribute("hidden")).toBe(true);
    expect(tile(screen, TRAINER).getAttribute("data-paired")).toBe("true");
    // A render with the same connected rows reuses them (signature guard).
    screen.wide = true;
    await flush();
    screen.wide = false;
    await flush();
    // The default `devices_state` fixture has three connected devices; the
    // paired trainer is one row of that list, not a duplicate.
    expect(screen.querySelectorAll(".sb-screen-pair__connected-row")).toHaveLength(3);
    expect(
      screen.querySelectorAll(
        `.sb-screen-pair__connected-row[data-device-id="${TRAINER}"]`
      )
    ).toHaveLength(1);
  });

  it("pairs a sensor directly without opening the sheet and shows its connected row", async () => {
    const mounted = await mountReady((command) =>
      command === "pair_device"
        ? Promise.resolve(pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power"))
        : undefined
    );
    const { screen, calls } = mounted;
    clickTile(screen, POWER);
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(screen.confirmDevice).toBeNull();
    const pairCalls = calls.filter((call) => call.command === "pair_device");
    expect(pairCalls).toHaveLength(1);
    expect(pairCalls[0]?.args).toEqual({ deviceId: POWER });
    expect(screen.phase).toBe("paired");
    const row = screen.querySelector(
      `.sb-screen-pair__connected-row[data-device-id="${POWER}"]`
    );
    expect(row?.querySelector(".sb-device-row__name")?.textContent).toBe("Assioma Duo");
    expect(row?.querySelector(".sb-device-row__meta")?.textContent).toBe(
      t("screens.pair.kind.cyclingPower")
    );
    expect(row?.querySelector(".sb-device-row__state")?.textContent).toBe("Ready");
  });

  it("falls back to the nearby list marked paired but not connected when the pair answer carries no row", async () => {
    const mounted = await mountReady((command) => {
      if (command === "pair_device") return Promise.resolve({});
      if (command === "devices_state") return Promise.resolve(emptyDevicesDto());
      return undefined;
    });
    const { screen } = mounted;
    clickTile(screen, SPEED);
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.connectedDevices).toEqual([]);
    expect(screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")).toBe(true);
    expect(tile(screen, SPEED).getAttribute("data-paired")).toBe("true");
    // No row proved the link: the tile stays actionable as `Connect`, never a
    // false `Paired` (HR-Tracker, ISSUE-236).
    expect(tile(screen, SPEED).getAttribute("data-ready")).toBe("false");
    expect(
      tile(screen, SPEED)
        .querySelector("sb-list-tile")
        ?.querySelector(".sb-list-tile__status")
        ?.textContent
    ).toBe(t("screens.pair.connect"));
  });

  it("connects a remembered, asleep strap directly with the Connecting caption (ISSUE-236)", async () => {
    const pending = deferred<DevicesDto>();
    const { calls, transport } = transportWith((command) =>
      command === "pair_device" ? pending.promise : undefined
    );
    setTransport(transport);
    const { screen, own } = mountScreen();
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(tile(screen, STRAP).getAttribute("data-paired")).toBe("true");
    expect(tile(screen, STRAP).getAttribute("data-ready")).toBe("false");

    clickTile(screen, STRAP);
    await flush();
    // No confirm sheet: the remembered strap reconnects on its own id.
    expect(sheet(screen)).toBeNull();
    expect(screen.confirmDevice).toBeNull();
    const pairCalls = calls.filter((call) => call.command === "pair_device");
    expect(pairCalls).toHaveLength(1);
    expect(pairCalls[0]?.args).toEqual({ deviceId: STRAP });
    const progress = screen.querySelector<HTMLElement>(".sb-screen-pair__progress");
    expect(progress?.hasAttribute("hidden")).toBe(false);
    expect(progress?.getAttribute("data-mode")).toBe("connecting");
    expect(screen.querySelector(".sb-screen-pair__progress-label")?.textContent).toBe(
      `${t("screens.pair.connecting")} HRM-Pro Plus:123456`
    );

    pending.resolve(pairedAnswer(STRAP, "HRM-Pro Plus:123456", "heartRate", "heartRate"));
    await flush();
    expect(screen.phase).toBe("paired");
    const row = screen.querySelector(
      `.sb-screen-pair__connected-row[data-device-id="${STRAP}"]`
    );
    expect(row?.getAttribute("data-ready")).toBe("true");
    expect(row?.querySelector(".sb-device-row__name")?.textContent).toBe("HRM-Pro Plus:123456");
    expect(row?.querySelector(".sb-device-row__state")?.textContent).toBe("Ready");
    // The rail refreshes in place and the tile is now the inert `Paired`.
    expect(own.some((detail) => detail.name === "devicesChanged")).toBe(true);
    expect(tile(screen, STRAP).getAttribute("data-ready")).toBe("true");
    expect(
      tile(screen, STRAP).querySelector(".sb-list-tile__status")?.textContent
    ).toBe(t("screens.pair.paired"));
  });

  it("titles a rejected connect Connection failed and hints the strap's open connection type", async () => {
    const mounted = await mountReady((command) =>
      command === "pair_device"
        ? Promise.reject(new Error("GATT 0x2A37 refused"))
        : undefined
    );
    const { screen } = mounted;
    clickTile(screen, STRAP);
    await flush();
    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.connect"));
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(t("screens.pair.reason.unknown"));
    expect(errorDialog(screen).textContent).not.toContain("GATT 0x2A37 refused");
    // The chest-strap hint is the dialog's note line (not a body note behind it).
    expect(errorText(screen, ".sb-error-dialog__note")).toBe(t("screens.pair.failed.strapSecure"));
    expect(screen.querySelector(".sb-screen-pair__note")?.textContent).toBe("");
    // A non-retryable failure offers Scan again alone (the secondary hides).
    expect(errorSecondary(screen).hasAttribute("hidden")).toBe(true);
    expect(errorPrimary(screen).textContent).toBe(t("screens.pair.scanAgain"));
    click(errorPrimary(screen));
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
  });

  it("shows the secure hint under a failed pair of a chest strap only", async () => {
    const scan = scanDto();
    const tickr = scan.devices.find((device) => device.id === TICKR);
    if (tickr === undefined) throw new Error("scan fixture is missing the TICKR");
    tickr.paired = false;
    tickr.ready = false;
    const mounted = await mountReady((command) => {
      if (command === "scan_devices") return Promise.resolve(scan);
      if (command === "pair_device") return Promise.reject(new Error("pair refused"));
      return undefined;
    });
    const { screen } = mounted;
    clickTile(screen, TICKR);
    await flush();
    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.pair"));
    expect(errorText(screen, ".sb-error-dialog__note")).toBe(t("screens.pair.failed.strapSecure"));

    // A rejected pair of a power meter carries no strap hint.
    click(errorPrimary(screen));
    await flush();
    expect(screen.phase).toBe("nearby");
    clickTile(screen, POWER);
    await flush();
    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.pair"));
    expect(
      errorDialog(screen).querySelector<HTMLElement>(".sb-error-dialog__note")?.hidden
    ).toBe(true);
  });

  it("keeps the tip card in the nothing state and hides the trainer note for a strap-only list", async () => {
    const empty = await mountReady((command) =>
      command === "scan_devices" ? Promise.resolve({ devices: [] }) : undefined
    );
    expect(empty.screen.phase).toBe("nothing");
    const hint = empty.screen.querySelector<HTMLElement>(".sb-screen-pair__hint");
    expect(hint?.hasAttribute("hidden")).toBe(false);
    expect(hint?.textContent).toContain(t("screens.pair.hint.label"));
    expect(hint?.textContent).toContain(t("screens.pair.hint.body"));
    expect(t("screens.pair.hint.body")).toContain("wet the electrodes");

    // A strap-only nearby list carries no trainer note.
    const straps = scanDto().devices.filter((device) => device.kind === "heartRate");
    const second = await mountReady((command) =>
      command === "scan_devices" ? Promise.resolve({ devices: straps }) : undefined
    );
    expect(second.screen.phase).toBe("nearby");
    expect(
      second.screen.querySelector<HTMLElement>(".sb-screen-pair__note")?.hasAttribute("hidden")
    ).toBe(true);
  });

  it("shows a not-ready connected device row with its state word", async () => {
    const answer = pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power");
    const base = answer.devices[0];
    if (base === undefined) throw new Error("devices fixture is empty");
    base.line.ready = false;
    base.line.state = "degraded";
    const mounted = await mountReady((command) => {
      if (command === "pair_device" || command === "devices_state") {
        return Promise.resolve(structuredClone(answer));
      }
      return undefined;
    });
    clickTile(mounted.screen, POWER);
    await flush();
    // F3: only a ready row reports `paired`; a degraded row (ready: false)
    // stays on the nearby list while the Connected section still lists it.
    expect(mounted.screen.phase).toBe("nearby");
    const row = mounted.screen.querySelector(
      `.sb-screen-pair__connected-row[data-device-id="${POWER}"]`
    );
    expect(row?.getAttribute("data-ready")).toBe("false");
    expect(row?.querySelector(".sb-device-row__state")?.textContent).toBe("Degraded");
  });

  it("shows the pairing progress line while pair_device is in flight and blocks a second pair", async () => {
    const pending = deferred<DevicesDto>();
    const pendingScan = deferred<ScanResultDto>();
    pendingScan.resolve(scanDto());
    const { calls, transport } = transportWith((command) => {
      if (command === "scan_devices") return pendingScan.promise;
      if (command === "pair_device") return pending.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("nearby");

    clickTile(screen, POWER);
    await flush();
    expect(screen.phase).toBe("nearby");
    const progress = screen.querySelector<HTMLElement>(".sb-screen-pair__progress");
    expect(progress?.hasAttribute("hidden")).toBe(false);
    expect(progress?.getAttribute("data-mode")).toBe("pairing");
    expect(screen.querySelector(".sb-screen-pair__progress-label")?.textContent).toBe(
      `${t("screens.pair.pairing")} Assioma Duo`
    );
    expect(primaryButton(screen).disabled).toBe(true);

    // A second tile press or a scan action while pairing is in flight is ignored.
    clickTile(screen, SPEED);
    action(screen.querySelector(".sb-screen-pair__capabilities"), {
      name: PAIR_ACTIONS.scan
    });
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(1);
    expect(calls.filter((call) => call.command === "scan_devices")).toHaveLength(1);

    pending.resolve(pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power"));
    await flush();
    expect(screen.phase).toBe("paired");
    expect(progress?.hasAttribute("hidden")).toBe(true);
  });

  it("renders a rejected pair with the reason and lets Scan again recover", async () => {
    const mounted = await mountReady((command) =>
      command === "pair_device"
        ? Promise.reject(new Error("Control Point refused"))
        : undefined
    );
    const { screen } = mounted;
    clickTile(screen, POWER);
    await flush();
    expect(screen.phase).toBe("failed");
    expect(screen.error?.message).toBe("Control Point refused");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.pair"));
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(t("screens.pair.reason.unknown"));
    expect(errorDialog(screen).textContent).not.toContain("Control Point refused");
    expect(screen.querySelector(".sb-screen-pair__note")?.hasAttribute("hidden")).toBe(true);
    expect(errorDialog(screen).querySelector<HTMLElement>(".sb-error-dialog__note")?.hidden).toBe(
      true
    );

    click(errorPrimary(screen));
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
  });

  it("ignores paired tiles, missing rows, unknown id, unknown actions and empty details", async () => {
    const { screen, calls } = await mountReady(() => undefined);

    // A paired tile offers no action (the tile is inert).
    clickTile(screen, TICKR);
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    // An action without a device row, an unknown device id and unknown names
    // are all ignored.
    const stray = document.createElement("span");
    screen.append(stray);
    action(stray, { name: PAIR_ACTIONS.device });
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    const fakeRow = document.createElement("div");
    fakeRow.setAttribute("data-device-id", "ble:unknown");
    const fakeChild = document.createElement("span");
    fakeRow.append(fakeChild);
    screen.append(fakeRow);
    action(fakeChild, { name: PAIR_ACTIONS.device });
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    action(stray, { name: "somethingElse" });
    action(stray, { name: PAIR_ACTIONS.confirm });
    action(stray, { name: PAIR_ACTIONS.cancel });
    action(stray);
    stray.dispatchEvent(new CustomEvent("sb-action", { bubbles: true }));
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.confirmDevice).toBeNull();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(0);

    // Escape outside an open sheet is ignored.
    screen.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await flush();
    expect(screen.confirmDevice).toBeNull();
  });

  it("ignores late pair answers after unmount and after a new begin()", async () => {
    const pendingPair = deferred<DevicesDto>();
    setTransport(
      transportWith((command) =>
        command === "pair_device" ? pendingPair.promise : undefined
      ).transport
    );
    const first = mountScreen();
    await flush();
    clickTile(first.screen, POWER);
    await flush();
    expect(first.screen.phase).toBe("nearby");
    // A new begin() supersedes the pending pair (generation).
    first.screen.begin(null);
    await flush();
    expect(first.screen.phase).toBe("nearby");
    pendingPair.resolve(devicesDto());
    await flush();
    expect(first.screen.phase).toBe("nearby");

    const pendingAgain = deferred<DevicesDto>();
    setTransport(
      transportWith((command) =>
        command === "pair_device" ? pendingAgain.promise : undefined
      ).transport
    );
    const second = mountScreen();
    await flush();
    clickTile(second.screen, POWER);
    await flush();
    Pair.unmount();
    pendingAgain.reject(new Error("late failure"));
    await flush();
    expect(second.screen.phase).toBe("nearby");
  });
});

describe("pair screen connected section and async pairing (ISSUE-272/273)", () => {
  it("lists every connected device while scanning, nearby and nothing (ISSUE-273)", async () => {
    const firstScan = deferred<ScanResultDto>();
    let scans = 0;
    const { transport } = transportWith((command) => {
      if (command !== "scan_devices") return undefined;
      scans += 1;
      if (scans === 1) return firstScan.promise;
      if (scans === 2) return Promise.resolve(scanDto());
      return Promise.resolve({ devices: [] });
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();

    expect(screen.phase).toBe("scanning");
    const section = screen.querySelector<HTMLElement>(".sb-screen-pair__connected");
    const ids = (): Array<string | null> =>
      [...screen.querySelectorAll<HTMLElement>(".sb-screen-pair__connected-row")].map(
        (row) => row.getAttribute("data-device-id")
      );
    const connectedIds = [
      "ble:aa:bb:cc:dd:ee:ff",
      "ble:11:22:33:44:55:66",
      "ble:44:55:66:77:88:99"
    ];
    expect(section?.hasAttribute("hidden")).toBe(false);
    expect(ids()).toEqual(connectedIds);

    firstScan.resolve(scanDto());
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(section?.hasAttribute("hidden")).toBe(false);
    expect(ids()).toEqual(connectedIds);

    click(primaryButton(screen));
    await flush();
    expect(screen.phase).toBe("nearby");
    click(primaryButton(screen));
    await flush();
    expect(screen.phase).toBe("nothing");
    expect(section?.hasAttribute("hidden")).toBe(false);
    expect(ids()).toEqual(connectedIds);
  });

  it("hides the Connected section only without a ready or degraded row and filters DEV-05 states (ISSUE-273)", async () => {
    expect(
      isConnectedRow(
        devicesWithStates(["ready", true]).devices[0] as DevicesDto["devices"][number]
      )
    ).toBe(true);
    expect(
      isConnectedRow(
        devicesWithStates(["degraded", false]).devices[0] as DevicesDto["devices"][number]
      )
    ).toBe(true);
    for (const state of ["idle", "scanning", "connecting", "reconnecting", "lost", "closed"]) {
      expect(
        isConnectedRow(
          devicesWithStates([state, false]).devices[0] as DevicesDto["devices"][number]
        )
      ).toBe(false);
    }

    // One ready, one degraded, one lost: the first two list, the lost one
    // does not; the degraded device keeps its word and the warning tone.
    const mixed = devicesWithStates(["ready", true], ["degraded", false], ["lost", false]);
    const filtered = await mountReady((command) =>
      command === "devices_state" ? Promise.resolve(structuredClone(mixed)) : undefined
    );
    const rows = [
      ...filtered.screen.querySelectorAll<HTMLElement>(".sb-screen-pair__connected-row")
    ];
    expect(rows.map((row) => row.getAttribute("data-device-id"))).toEqual([
      "ble:aa:bb:cc:dd:ee:ff",
      "ble:11:22:33:44:55:66"
    ]);
    expect(rows[1]?.getAttribute("data-ready")).toBe("false");
    const degradedRow = rows[1]?.querySelector<HTMLElement>("sb-device-row");
    expect(degradedRow?.querySelector(".sb-device-row__state")?.textContent).toBe("Degraded");
    expect(degradedRow?.getAttribute("data-tone")).toBe("warning");
    expect(
      filtered.screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")
    ).toBe(false);

    // Nothing connected: no empty box, the list is empty.
    const none = devicesWithStates(["idle", false], ["lost", false], ["closed", false]);
    const hidden = await mountReady((command) =>
      command === "devices_state" ? Promise.resolve(structuredClone(none)) : undefined
    );
    expect(hidden.screen.connectedDevices).toEqual([]);
    expect(
      hidden.screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")
    ).toBe(true);
    expect(hidden.screen.querySelectorAll(".sb-screen-pair__connected-row")).toHaveLength(0);
  });

  it("re-reads devices_state after pair_device resolve and reject (ISSUE-273)", async () => {
    let reads = 0;
    const first = await mountReady((command) => {
      if (command === "devices_state") {
        reads += 1;
        // The mount/then-scan reads see nothing connected; the read after the
        // pair answer sees the paired device.
        return Promise.resolve(
          structuredClone(reads >= 3 ? devicesDto() : emptyDevicesDto())
        );
      }
      if (command === "pair_device") {
        return Promise.resolve(pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power"));
      }
      return undefined;
    });
    expect(first.screen.connectedDevices).toEqual([]);
    expect(
      first.screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")
    ).toBe(true);
    const before = reads;
    clickTile(first.screen, POWER);
    await flush();
    expect(first.screen.phase).toBe("paired");
    expect(reads).toBeGreaterThan(before);
    expect(
      first.screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")
    ).toBe(false);
    expect(
      first.screen.querySelector(
        `.sb-screen-pair__connected-row[data-device-id="${POWER}"]`
      )
    ).not.toBeNull();

    // A rejected pair re-reads as well.
    let rejectReads = 0;
    const second = await mountReady((command) => {
      if (command === "devices_state") {
        rejectReads += 1;
        return Promise.resolve(emptyDevicesDto());
      }
      if (command === "pair_device") return Promise.reject(new Error("pair refused"));
      return undefined;
    });
    const beforeReject = rejectReads;
    clickTile(second.screen, POWER);
    await flush();
    expect(second.screen.phase).toBe("failed");
    expect(rejectReads).toBe(beforeReject + 1);
  });

  it("swallows a rejected devices_state read and keeps the scan state (ISSUE-273)", async () => {
    const mounted = await mountReady((command) =>
      command === "devices_state" ? Promise.reject(new Error("read failed")) : undefined
    );
    expect(mounted.screen.phase).toBe("nearby");
    expect(mounted.screen.connectedDevices).toEqual([]);
    expect(
      mounted.screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")
    ).toBe(true);
    expect(mounted.screen.querySelector("sb-error-dialog")).toBeNull();
    expect(mounted.screen.error).toBeNull();

    // An answer without a device array is treated as nothing connected.
    const odd = await mountReady((command) =>
      command === "devices_state" ? Promise.resolve({}) : undefined
    );
    expect(odd.screen.phase).toBe("nearby");
    expect(odd.screen.connectedDevices).toEqual([]);
    expect(
      odd.screen.querySelector(".sb-screen-pair__connected")?.hasAttribute("hidden")
    ).toBe(true);
  });

  it("orders the body capabilities, progress, connected, hint, nearby (ISSUE-273)", async () => {
    const { screen } = await mountReady(() => undefined);
    const body = screen.querySelector(".sb-screen-pair__body");
    const order = [...(body?.children ?? [])].map((element) => {
      const own = [...element.classList].find((name) => name.startsWith("sb-screen-pair__"));
      return own ?? element.tagName;
    });
    expect(order).toEqual([
      "sb-screen-pair__capabilities",
      "sb-screen-pair__progress",
      "sb-screen-pair__connected",
      "sb-screen-pair__hint",
      "sb-screen-pair__nearby",
      "sb-screen-pair__empty",
      "sb-screen-pair__note"
    ]);
  });

  it("marks the pairing tile busy with a spinner and releases it after the answer (ISSUE-272)", async () => {
    const pending = deferred<DevicesDto>();
    const { calls, transport } = transportWith((command) => {
      if (command === "pair_device") return pending.promise;
      if (command === "devices_state") return Promise.resolve(emptyDevicesDto());
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    expect(screen.phase).toBe("nearby");

    clickTile(screen, POWER);
    await flush();
    const row = tile(screen, POWER);
    expect(row.getAttribute("data-pairing")).toBe("true");
    expect(row.getAttribute("aria-busy")).toBe("true");
    const tileElement = row.querySelector<HTMLElement>("sb-list-tile");
    expect(tileElement?.getAttribute("role")).toBeNull();
    expect(tileElement?.getAttribute("tabindex")).toBeNull();
    expect(tileElement?.getAttribute("action")).toBeNull();
    expect(tileElement?.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(true);
    expect(row.querySelector(".sb-screen-pair__spinner")).not.toBeNull();
    expect(screen.querySelector(".sb-screen-pair__progress-label")?.textContent).toBe(
      `${t("screens.pair.pairing")} Assioma Duo`
    );

    // Which tile (and how) or a second `pair()` call is ignored while busy.
    clickTile(screen, POWER);
    clickTile(screen, SPEED);
    action(screen.querySelector(".sb-screen-pair__capabilities"), {
      name: PAIR_ACTIONS.device
    });
    (
      screen as unknown as { pair(id: string, connect: boolean): void }
    ).pair(POWER, false);
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(1);

    // The answer without a row releases the tile: it is a `Connect` button again.
    pending.resolve({} as unknown as DevicesDto);
    await flush();
    expect(screen.phase).toBe("nearby");
    const released = tile(screen, POWER);
    expect(released.getAttribute("data-pairing")).toBeNull();
    expect(released.getAttribute("aria-busy")).toBeNull();
    const releasedTile = released.querySelector<HTMLElement>("sb-list-tile");
    expect(releasedTile?.getAttribute("role")).toBe("button");
    expect(releasedTile?.getAttribute("action")).toBe(PAIR_ACTIONS.device);
    expect(
      releasedTile?.querySelector(".sb-list-tile__status")?.textContent
    ).toBe(t("screens.pair.connect"));
  });

  it("releases the pairing tile after a rejected pair (ISSUE-272)", async () => {
    const pending = deferred<DevicesDto>();
    const { transport } = transportWith((command) => {
      if (command === "pair_device") return pending.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    clickTile(screen, POWER);
    await flush();
    expect(tile(screen, POWER).getAttribute("data-pairing")).toBe("true");

    pending.reject(new Error("Control Point refused"));
    await flush();
    expect(screen.phase).toBe("failed");
    const row = tile(screen, POWER);
    expect(row.getAttribute("data-pairing")).toBeNull();
    expect(row.getAttribute("aria-busy")).toBeNull();
    expect(row.querySelector("sb-list-tile")?.getAttribute("role")).toBe("button");
    expect(row.querySelector<HTMLElement>(".sb-list-tile__status")?.hidden).toBe(false);
    expect(
      screen.querySelector(".sb-screen-pair__progress")?.hasAttribute("hidden")
    ).toBe(true);
  });

  it("keeps the confirm sheet open with a disabled primary and spinner until the answer (ISSUE-272)", async () => {
    const pending = deferred<DevicesDto>();
    const { calls, transport } = transportWith((command) => {
      if (command === "pair_device") return pending.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    clickTile(screen, TRAINER);
    await flush();
    const primary = confirmPrimary(screen);
    expect(primary.getAttribute("aria-disabled")).not.toBe("true");

    click(primary);
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(1);
    // The sheet stays open and carries the busy state.
    expect(sheet(screen)).not.toBeNull();
    expect(screen.confirmDevice?.id).toBe(TRAINER);
    expect(confirmPrimary(screen).getAttribute("aria-disabled")).toBe("true");
    expect(confirmPrimary(screen).querySelector(".sb-screen-pair__spinner")).not.toBeNull();
    expect(tile(screen, TRAINER).getAttribute("data-pairing")).toBe("true");
    // A re-render while busy (the composition switch) keeps exactly one
    // spinner in the primary.
    screen.wide = true;
    await flush();
    expect(
      confirmPrimary(screen).querySelectorAll(".sb-screen-pair__spinner")
    ).toHaveLength(1);
    screen.wide = false;
    await flush();
    expect(sheet(screen)).not.toBeNull();

    // A second confirm press, Cancel, the close control, a scrim tap and
    // Escape are all ineffective while the pair is in flight.
    click(confirmPrimary(screen));
    click(confirmCancel(screen));
    click(screen.querySelector(".sb-dialog-form__close"));
    click(sheet(screen));
    screen.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })
    );
    action(sheet(screen), { name: PAIR_ACTIONS.cancel });
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(1);
    expect(sheet(screen)).not.toBeNull();

    pending.resolve(pairedAnswer(TRAINER, "Wahoo Kickr", "trainer", "control"));
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(screen.confirmDevice).toBeNull();
    expect(screen.phase).toBe("paired");
    expect(tile(screen, TRAINER).getAttribute("data-pairing")).toBeNull();
  });

  it("closes the confirm sheet and releases the tile on a rejected pair (ISSUE-272)", async () => {
    const pending = deferred<DevicesDto>();
    const { transport } = transportWith((command) => {
      if (command === "pair_device") return pending.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    clickTile(screen, TRAINER);
    await flush();
    click(confirmPrimary(screen));
    await flush();
    expect(sheet(screen)).not.toBeNull();

    pending.reject(new Error("control refused"));
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(screen.confirmDevice).toBeNull();
    expect(screen.phase).toBe("failed");
    const row = tile(screen, TRAINER);
    expect(row.getAttribute("data-pairing")).toBeNull();
    expect(row.getAttribute("aria-busy")).toBeNull();
    expect(row.querySelector("sb-list-tile")?.getAttribute("role")).toBe("button");

    // Re-opening the sheet after the failed pair starts clean: the spinner
    // of the previous busy sheet is removed from the primary.
    click(primaryButton(screen));
    await flush();
    expect(screen.phase).toBe("nearby");
    clickTile(screen, TRAINER);
    await flush();
    expect(sheet(screen)).not.toBeNull();
    expect(
      confirmPrimary(screen).querySelector(".sb-screen-pair__spinner")
    ).toBeNull();
    expect(confirmPrimary(screen).getAttribute("aria-disabled")).not.toBe("true");
  });

  it("drops late devices_state, stop_scan and pair answers after begin() or unmount (ISSUE-273)", async () => {
    // 1. A stop_scan answer overtaken by a new begin() does not refresh.
    const pendingScan = deferred<ScanResultDto>();
    const pendingStop = deferred<unknown>();
    const { calls, transport } = transportWith((command) => {
      if (command === "scan_devices") return pendingScan.promise;
      if (command === "stop_scan") return pendingStop.promise;
      return undefined;
    });
    setTransport(transport);
    const first = mountScreen();
    await flush();
    click(primaryButton(first.screen));
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    first.screen.begin(null);
    await flush();
    const readsAfterBegin = calls.filter((call) => call.command === "devices_state").length;
    pendingStop.resolve(null);
    await flush();
    expect(calls.filter((call) => call.command === "devices_state")).toHaveLength(
      readsAfterBegin
    );

    // 2. A stop_scan answer after unmount does not refresh either.
    const pendingScanTwo = deferred<ScanResultDto>();
    const pendingStopTwo = deferred<unknown>();
    const second = transportWith((command) => {
      if (command === "scan_devices") return pendingScanTwo.promise;
      if (command === "stop_scan") return pendingStopTwo.promise;
      return undefined;
    });
    setTransport(second.transport);
    const two = mountScreen();
    await flush();
    click(primaryButton(two.screen));
    await flush();
    Pair.unmount();
    const readsAfterUnmount = second.calls.filter(
      (call) => call.command === "devices_state"
    ).length;
    pendingStopTwo.resolve(null);
    await flush();
    expect(second.calls.filter((call) => call.command === "devices_state")).toHaveLength(
      readsAfterUnmount
    );

    // 3. A devices_state answer overtaken by a new begin() is dropped.
    const pendingDevices = deferred<DevicesDto>();
    let deviceReads = 0;
    setTransport(
      transportWith((command) => {
        if (command !== "devices_state") return undefined;
        deviceReads += 1;
        return deviceReads === 1 ? pendingDevices.promise : Promise.resolve(emptyDevicesDto());
      }).transport
    );
    const three = mountScreen();
    await flush();
    three.screen.begin(null);
    await flush();
    expect(three.screen.connectedDevices).toEqual([]);
    pendingDevices.resolve(devicesDto());
    await flush();
    expect(three.screen.connectedDevices).toEqual([]);

    // 4. A devices_state answer after unmount is dropped too.
    const pendingLate = deferred<DevicesDto>();
    let lateReads = 0;
    setTransport(
      transportWith((command) => {
        if (command !== "devices_state") return undefined;
        lateReads += 1;
        return lateReads === 1 ? pendingLate.promise : Promise.resolve(emptyDevicesDto());
      }).transport
    );
    const four = mountScreen();
    await flush();
    Pair.unmount();
    pendingLate.resolve(devicesDto());
    await flush();
    expect(four.screen.connectedDevices).toEqual([]);

    // 5. A rejected pair answer overtaken by a new begin() stays dropped.
    const pendingPair = deferred<DevicesDto>();
    setTransport(
      transportWith((command) =>
        command === "pair_device" ? pendingPair.promise : undefined
      ).transport
    );
    const five = mountScreen();
    await flush();
    clickTile(five.screen, POWER);
    await flush();
    five.screen.begin(null);
    await flush();
    expect(five.screen.phase).toBe("nearby");
    pendingPair.reject(new Error("late pair failure"));
    await flush();
    expect(five.screen.phase).toBe("nearby");
    expect(five.screen.error).toBeNull();
  });
});

describe("pair failure dialog and bounded wait (F3)", () => {
  it("shows the named reason in the dialog and retries the same device", async () => {
    let pairCalls = 0;
    const mounted = await mountReady((command) => {
      if (command !== "pair_device") return undefined;
      pairCalls += 1;
      if (pairCalls === 1) {
        return Promise.reject({
          message: "ble: D-Bus error: org.freedesktop.DBus.Error.NoReply",
          retryable: true,
          reason: "busyOtherProgram",
          copyKey: "screens.pair.reason.busyOtherProgram"
        });
      }
      return Promise.resolve(pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power"));
    });
    const { screen, calls } = mounted;
    clickTile(screen, POWER);
    await flush();

    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.pair"));
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(
      t("screens.pair.reason.busyOtherProgram")
    );
    expect(errorDialog(screen).textContent).not.toContain("D-Bus");
    expect(errorPrimary(screen).textContent).toBe(t("screens.pair.failed.retry"));
    expect(errorSecondary(screen).textContent).toBe(t("screens.pair.scanAgain"));

    // Retry re-runs pair_device(id) on the same device and lands on paired.
    click(errorPrimary(screen));
    await flush();
    const pairCalls2 = calls.filter((call) => call.command === "pair_device");
    expect(pairCalls2).toHaveLength(2);
    expect(pairCalls2[1]?.args).toEqual({ deviceId: POWER });
    expect(screen.phase).toBe("paired");
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
  });

  it("scans again from the retryable failure dialog", async () => {
    let scans = 0;
    const mounted = await mountReady((command) => {
      if (command === "pair_device") {
        return Promise.reject({
          message: "raw busy text",
          retryable: true,
          reason: "busyOtherProgram",
          copyKey: "screens.pair.reason.busyOtherProgram"
        });
      }
      if (command === "scan_devices") {
        scans += 1;
        return Promise.resolve(scanDto());
      }
      return undefined;
    });
    const { screen, calls } = mounted;
    clickTile(screen, POWER);
    await flush();
    expect(screen.phase).toBe("failed");

    click(errorSecondary(screen));
    await flush();
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
    const scans2 = calls.filter((call) => call.command === "scan_devices");
    expect(scans2).toHaveLength(2);
    expect(scans2[1]?.args).toEqual({ timeoutMs: PAIR_SCAN_TIMEOUT_MS });
    expect(scans).toBe(2);
  });

  it("offers Scan again alone for a non-retryable reason and ignores a stray Retry", async () => {
    const mounted = await mountReady((command) =>
      command === "pair_device"
        ? Promise.reject({
            message: "raw rejected text",
            retryable: false,
            reason: "deviceRejected",
            copyKey: "screens.pair.reason.deviceRejected"
          })
        : undefined
    );
    const { screen, calls } = mounted;
    clickTile(screen, POWER);
    await flush();

    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(
      t("screens.pair.reason.deviceRejected")
    );
    expect(errorPrimary(screen).textContent).toBe(t("screens.pair.scanAgain"));
    expect(errorSecondary(screen).hasAttribute("hidden")).toBe(true);
    // A stray Retry action (no error / scan failure / non-retryable) sends nothing.
    action(screen, { name: PAIR_ACTIONS.retry });
    await flush();
    expect(calls.filter((call) => call.command === "pair_device")).toHaveLength(1);
  });

  it("moves a pair still pending at the deadline to the failed dialog (F3)", async () => {
    vi.useFakeTimers();
    try {
      const first = deferred<DevicesDto>();
      const second = deferred<DevicesDto>();
      let pairCalls = 0;
      const { calls, transport } = transportWith((command) => {
        if (command !== "pair_device") return undefined;
        pairCalls += 1;
        return pairCalls === 1 ? first.promise : second.promise;
      });
      setTransport(transport);
      const { screen } = mountScreen();
      await flush();
      expect(screen.phase).toBe("nearby");

      clickTile(screen, POWER);
      await flush();
      expect(screen.phase).toBe("nearby");
      expect(screen.querySelector(".sb-screen-pair__progress")?.hasAttribute("hidden")).toBe(false);

      await vi.advanceTimersByTimeAsync(PAIR_FAILURE_DEADLINE_MS - 1);
      await flush();
      expect(screen.phase).toBe("nearby");
      expect(screen.querySelector("sb-error-dialog")).toBeNull();

      await vi.advanceTimersByTimeAsync(1);
      await flush();
      expect(screen.phase).toBe("failed");
      expect(screen.error?.reason).toBe("timeout");
      expect(screen.error?.copyKey).toBe("screens.pair.reason.timeout");
      expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.pair"));
      expect(errorText(screen, ".sb-dialog-form__body")).toBe(t("screens.pair.reason.timeout"));
      expect(screen.querySelector(".sb-screen-pair__progress")?.hasAttribute("hidden")).toBe(true);

      // The late Ok answer is dropped: the failed dialog stays.
      first.resolve(pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power"));
      await flush();
      expect(screen.phase).toBe("failed");
      expect(errorDialog(screen).textContent).toContain(t("screens.pair.reason.timeout"));

      // Retry starts a fresh pair of the same device.
      click(errorPrimary(screen));
      await flush();
      expect(screen.phase).toBe("nearby");
      expect(screen.querySelector("sb-error-dialog")).toBeNull();
      const pairCallsNow = calls.filter((call) => call.command === "pair_device");
      expect(pairCallsNow).toHaveLength(2);
      expect(pairCallsNow[1]?.args).toEqual({ deviceId: POWER });

      second.resolve(pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power"));
      await flush();
      expect(screen.phase).toBe("paired");
    } finally {
      vi.useRealTimers();
    }
  });

  it("clears the pending pair deadline when the screen unmounts", async () => {
    vi.useFakeTimers();
    try {
      const pending = deferred<DevicesDto>();
      const { transport } = transportWith((command) =>
        command === "pair_device" ? pending.promise : undefined
      );
      setTransport(transport);
      const { screen } = mountScreen();
      await flush();
      clickTile(screen, POWER);
      await flush();
      expect(screen.querySelector(".sb-screen-pair__progress")?.hasAttribute("hidden")).toBe(false);

      Pair.unmount();
      await vi.advanceTimersByTimeAsync(PAIR_FAILURE_DEADLINE_MS);
      await flush();
      expect(screen.phase).toBe("nearby");
      expect(screen.querySelector("sb-error-dialog")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("does not report paired when the pair answer carries a non-ready row (F3)", async () => {
    const answer = pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power");
    const row = answer.devices[0];
    if (row === undefined) throw new Error("devices fixture is empty");
    row.line.ready = false;
    row.line.state = "lost";
    const mounted = await mountReady((command) =>
      command === "pair_device" ? Promise.resolve(answer) : undefined
    );
    const { screen } = mounted;
    clickTile(screen, POWER);
    await flush();

    expect(screen.phase).toBe("nearby");
    expect(screen.querySelector("sb-error-dialog")).toBeNull();
    expect(tile(screen, POWER).getAttribute("data-paired")).toBe("true");
    expect(tile(screen, POWER).getAttribute("data-ready")).toBe("false");
    expect(
      tile(screen, POWER).querySelector(".sb-list-tile__status")?.textContent
    ).toBe(t("screens.pair.connect"));
  });

  it("falls back to the unknown reason when the failed device left the list", async () => {
    const mounted = await mountReady((command) =>
      command === "pair_device" ? Promise.reject(new Error("gone")) : undefined
    );
    const { screen } = mounted;
    (screen as unknown as { pair(id: string, connect: boolean): void }).pair(
      "ble:vanished",
      false
    );
    await flush();

    expect(screen.phase).toBe("failed");
    expect(errorText(screen, ".sb-dialog-form__title")).toBe(t("screens.pair.failed.pair"));
    expect(errorText(screen, ".sb-dialog-form__body")).toBe(t("screens.pair.reason.unknown"));
    expect(
      errorDialog(screen).querySelector<HTMLElement>(".sb-error-dialog__note")?.hidden
    ).toBe(true);
  });

  it("keeps the error dialog motion-free and its actions at the 44 px floor (F3, NFR-63)", () => {
    const css = readFileSync(resolve(process.cwd(), "src/lib/errorDialog.css"), "utf8");
    expect(css).not.toMatch(/animation\s*:/);
    expect(css).not.toMatch(/transition\s*:/);
    expect(css).toContain("--density-target-min");
    // Reduced motion: the shared ring's rotation is frozen by base.css.
    const base = readFileSync(resolve(process.cwd(), "src/theme/base.css"), "utf8");
    expect(base).toContain("prefers-reduced-motion: reduce");
  });
});

describe("pair screen wide composition and module", () => {
  it("attaches only the body in the wide composition and writes the shell footer (ISSUE-249)", async () => {
    const { screen, headers, footers } = await mountReady(() => undefined, { wide: true });
    expect(headers[headers.length - 1]).toEqual({
      title: t("screens.pair.title"),
      subtitle: ""
    });
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.getAttribute("wide")).toBe("");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).toBeNull();
    // No wide actions row in the body: the wide primary is the shell footer.
    expect(screen.querySelector(".sb-screen-pair__wide-actions")).toBeNull();
    expect(screen.querySelector(".sb-screen-pair__wide-scan")).toBeNull();
    expect(footers.length).toBeGreaterThan(0);
    expect(footers.at(-1)).toEqual({
      label: t("screens.pair.scanAgain"),
      action: PAIR_ACTIONS.scan,
      disabled: false
    });
    expect(screen.querySelectorAll(".sb-screen-pair__device")).toHaveLength(5);

    // The confirm sheet opens over the wide body and closes again.
    clickTile(screen, TRAINER);
    await flush();
    expect(sheet(screen)).not.toBeNull();
    expect(screen.firstElementChild?.classList.contains("sb-screen-pair__body")).toBe(true);
    click(confirmCancel(screen));
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(screen.firstElementChild?.classList.contains("sb-screen-pair__body")).toBe(true);
  });

  it("re-runs scan_devices when the wide footer Scan again answers", async () => {
    const { screen, calls, footers } = await mountReady(() => undefined, { wide: true });
    expect(calls.filter((call) => call.command === "scan_devices")).toHaveLength(1);
    expect(footers.at(-1)).toEqual({
      label: t("screens.pair.scanAgain"),
      action: PAIR_ACTIONS.scan,
      disabled: false
    });

    // ISSUE-237 (L2) / ISSUE-249: the shell forwards its footer primary's
    // sb-action `{ name: "scanAgain" }` (no route) to the mounted screen; the
    // click sends the same 12 s scan_devices as the compact footer primary
    // and renders the returned list.
    action(screen, { name: PAIR_ACTIONS.scan });
    await flush();

    const scans = calls.filter((call) => call.command === "scan_devices");
    expect(scans).toHaveLength(2);
    expect(scans[1]?.args).toEqual({ timeoutMs: PAIR_SCAN_TIMEOUT_MS });
    expect(screen.phase).toBe("nearby");
    expect(screen.querySelectorAll(".sb-screen-pair__device")).toHaveLength(5);
    expect(footers.at(-1)?.action).toBe(PAIR_ACTIONS.scan);
  });

  it("updates the wide footer primary to Stop scan and disables it while cancelling", async () => {
    const pending = deferred<ScanResultDto>();
    const stop = deferred<unknown>();
    const { calls, transport } = transportWith((command) => {
      if (command === "scan_devices") return pending.promise;
      if (command === "stop_scan") return stop.promise;
      return undefined;
    });
    setTransport(transport);
    const { screen, footers } = mountScreen({ wide: true });
    await flush();
    expect(screen.phase).toBe("scanning");
    expect(footers.at(-1)).toEqual({
      label: t("screens.pair.stopScan"),
      action: PAIR_ACTIONS.stop,
      disabled: false
    });

    action(screen, { name: PAIR_ACTIONS.stop });
    await flush();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(1);
    expect(footers.at(-1)).toEqual({
      label: t("screens.pair.stopScan"),
      action: PAIR_ACTIONS.stop,
      disabled: true
    });

    pending.resolve({ devices: [] });
    await flush();
    expect(screen.phase).toBe("nothing");
    expect(footers.at(-1)).toEqual({
      label: t("screens.pair.scanAgain"),
      action: PAIR_ACTIONS.scan,
      disabled: false
    });
    stop.resolve({});
    await flush();
    // The footer writer clears on unmount and the call without a writer is safe.
    Pair.unmount();
    expect(footers.at(-1)).toEqual({ label: "", action: "", disabled: false });
  });

  it("switches between the compact and wide compositions, also with the sheet open", async () => {
    const { screen, footers } = await mountReady(() => undefined);
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).not.toBeNull();
    expect(footers).toEqual([]);

    // Open the sheet in compact, then switch wide: the sheet stays attached.
    clickTile(screen, TRAINER);
    await flush();
    screen.wide = true;
    await flush();
    expect(screen.wide).toBe(true);
    expect(screen.getAttribute("data-layout")).toBe("wide");
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).toBeNull();
    expect(sheet(screen)).not.toBeNull();
    expect(footers.at(-1)).toEqual({
      label: t("screens.pair.scanAgain"),
      action: PAIR_ACTIONS.scan,
      disabled: false
    });

    // Assigning the same value is a no-op; back to compact re-attaches chrome.
    screen.wide = true;
    await flush();
    screen.wide = false;
    await flush();
    expect(screen.wide).toBe(false);
    expect(screen.hasAttribute("wide")).toBe(false);
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
    expect(screen.querySelector("sb-bottom-bar-two-action")).not.toBeNull();
    expect(sheet(screen)).not.toBeNull();
    click(confirmCancel(screen));
    await flush();
    expect(sheet(screen)).toBeNull();
    expect(screen.querySelector("sb-screen-header-phone")).not.toBeNull();
  });

  it("reports the routed return to preRide only when entered from the pre-ride check", async () => {
    const pairAnswer = () => pairedAnswer(POWER, "Assioma Duo", "cyclingPower", "power");
    const fromCheck = await mountReady(
      (command) => (command === "pair_device" ? Promise.resolve(pairAnswer()) : undefined),
      { origin: "preRide" }
    );
    clickTile(fromCheck.screen, POWER);
    await flush();
    expect(fromCheck.screen.phase).toBe("paired");
    expect(fromCheck.routed).toEqual([
      { name: PAIR_ACTIONS.paired, route: "preRide", target: fromCheck.screen }
    ]);
    Pair.unmount();
    document.body.replaceChildren();

    const elsewhere = await mountReady((command) =>
      command === "pair_device" ? Promise.resolve(pairAnswer()) : undefined
    );
    clickTile(elsewhere.screen, POWER);
    await flush();
    expect(elsewhere.screen.phase).toBe("paired");
    expect(elsewhere.routed).toEqual([]);
  });

  it("tolerates a missing setHeader and setFooterAction in the wide composition", async () => {
    const mounted = await mountReady(() => undefined, { wide: true, header: false, footer: false });
    expect(mounted.screen.phase).toBe("nearby");
    expect(mounted.headers).toEqual([]);
    expect(mounted.footers).toEqual([]);
  });

  it("mounts, accepts update() and unmounts idempotently", async () => {
    const { root, screen, calls } = await mountReady(() => undefined);
    expect(() => Pair.update({ state: "running" })).not.toThrow();
    expect(screen.phase).toBe("nearby");
    Pair.unmount();
    expect(calls.filter((call) => call.command === "stop_scan")).toHaveLength(0);
    expect(root.querySelector("sb-screen-pair")).toBeNull();
    expect(() => Pair.unmount()).not.toThrow();
  });
});

describe("pair busy ring node identity (issue 731)", () => {
  it("keeps the pairing tile and its ring node across a re-render", async () => {
    const pending = deferred<DevicesDto>();
    const { transport } = transportWith((command) => {
      if (command === "pair_device") return pending.promise;
      if (command === "devices_state") return Promise.resolve(emptyDevicesDto());
      return undefined;
    });
    setTransport(transport);
    const { screen } = mountScreen();
    await flush();
    clickTile(screen, POWER);
    await flush();
    const row = tile(screen, POWER);
    const ring = row.querySelector(".sb-screen-pair__spinner");
    expect(ring).not.toBeNull();

    // A re-render while the pair is in flight keeps the row and its ring node.
    screen.wide = true;
    await flush();
    expect(tile(screen, POWER)).toBe(row);
    expect(tile(screen, POWER).querySelector(".sb-screen-pair__spinner")).toBe(ring);
    screen.wide = false;
    await flush();
    expect(tile(screen, POWER)).toBe(row);

    pending.resolve({} as unknown as DevicesDto);
    await flush();
  });
});
