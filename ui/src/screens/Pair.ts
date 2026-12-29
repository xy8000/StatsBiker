// <sb-screen-pair> — the Pair device route (UI-33, BLE plan order 11;
// DEV-01, DEV-02, PLT-12, PLT-15, NFR-31; the route scaffolding landed with
// UI-32).
//
// The surface is built from the frozen record — `10 Pair device`,
// `DSN-01 · Pair — scanning`, `Pair — nearby and role`, `Pair — nothing
// found`, `Pair — failed`, `sheet / Pair as control — phone`, `DSN-01 · Add
// device — laptop`, `sheet / Add device — laptop` and `sheet / Pair as
// control — laptop` — with Penpot out of the infrastructure (2026-12-20), so
// the written docs (`docs/penpot/dsn-01-pair-copy.md`,
// `dsn-01-cap01-cap02-states.md`, `responsive.md` §DSN-01 pairing) and
// `docs/style-guide.md` are the design input.
//
// States (all DTO-driven; the screen computes nothing — ADR-0006):
//   - mount → `diagnostics()` → the capability rows of the one capability read
//     (`DiagnosticsDto.capabilities`, RC-12 / BE-78; UI-46: the same DTO the
//     diagnostics screen prints — no second source of capability truth) →
//     `scan_devices(12000)`. The `ble` row (`available` / `allowed`) gates the
//     scan: a `ble` row that is not available disables the scan, names the
//     reason and never calls `scan_devices`;
//   - `scanning` — the capability rows (`Scan sources`: while the scan window
//     runs every available source row — BLE, ANT+ … — reads `Scanning` and
//     carries a spinner in the row itself; an unavailable source stays
//     `Not available on this device` and never animates — ISSUE-255/268,
//     operator decision 2026-12-21) and the `IF A SENSOR IS MISSING` tip card
//     (dsn-01-pair-copy §4); Back / `Stop scan`;
//   - `nearby` — one ListTile per `DiscoveredDeviceDto` (name, the kind word
//     and the trailing state word of the tile: `Pair` for an unpaired
//     device, `Paired` (inert) for a remembered device that is connected
//     right now, `Connect` for a remembered device that is not connected —
//     HR-Tracker, ISSUE-236). A controllable (trainer) tile opens the `Pair
//     as control` confirm sheet (DialogShell + DialogForm) and `pair_device(id)`
//     runs only on confirm; a sensor pairs directly; a remembered-but-off
//     device (`paired && !ready`) calls `pair_device(id)` directly, without
//     the sheet (no second `Pair as control`), with the caption `Connecting
//     <name>` while it runs — the Garmin everyday case "app is open, strap
//     goes on afterwards". The master's `Only one trainer can control at a
//     time.` note only renders when at least one tile is controllable;
//   - `paired` — the connected device (DeviceRow) from the `pair_device`
//     answer (`DevicesDto`), and — when the surface was entered from the
//     pre-ride check (the §8.6 3 + 1 entry) — a routed return to `preRide`,
//     whose mount re-reads `pre_ride_check`;
//   - the `Connected` section (ISSUE-273) lists every device whose
//     `devices_state` line is `ready` or `degraded`, in every phase
//     (`loading` excepted while the first read runs); it is hidden only when
//     nothing is connected. `devices_state()` is re-read after the
//     capabilities read, after every scan answer, after the `stop_scan`
//     answer and after each `pair_device` settles (success and failure); a
//     failed side read is swallowed and keeps the list it had;
//   - pairing (ISSUE-272): while `pair_device` is in flight the triggering
//     tile carries `data-pairing="true"` + `aria-busy="true"`, its ListTile
//     is inert (`action`/`status` cleared) and a spinner sits in the row; the
//     confirm sheet stays open with its primary disabled + spinner and
//     ignores cancel/Escape/scrim until the answer (success or failure)
//     clears `#confirm` and releases the tile. The wait is bounded (F3): a
//     pair that has not settled after `PAIR_FAILURE_DEADLINE_MS` (95 s — the
//     core's own 90 s device-lane wait plus the adapter's 30 s connect call
//     answer the named `timeout` reason first) moves to the failed dialog
//     with the vocabulary's `timeout` sentence and a late answer is dropped;
//   - `nothing` — the contract EmptyState (`No devices found`, body hidden
//     since the copy pass), the scan-finished label, the `IF A SENSOR IS
//     MISSING` tip card (a sleeping strap produces exactly this empty
//     result, ISSUE-236 — the frozen frame draws no card here) and the 60 s
//     note at the foot (dsn-01-pair-copy §2); Back / `Scan again`;
//   - `failed` — the titled error dialog (F3, device report 2026-12-28: „Schöner
//     Dialog (Fehler)"): the one shared `ErrorDialog` (`sb-error-dialog`,
//     DialogShell + DialogForm, style-guide §18) over the real screen. Its
//     title is `Scan failed` / `Pairing failed` / `Connection failed` by the
//     command that failed, its reason line is the copy sentence of the core's
//     device-failure vocabulary (`screens.pair.reason.<word>`, never the raw
//     `ErrorDto.message`), and its actions are `Retry` (a retryable pair /
//     connect of a known device: `pair_device(id)` again) plus `Scan again`,
//     or `Scan again` alone when the reason is not retryable or the scan
//     failed. Under a failed pair or connect of a chest strap the dialog's
//     note line is the secure-connection hint (the double press that switches
//     an HRM 200/600 to the open connection type); the dead `Pair as power
//     only ›` row of the drawn frame is not rendered (no command carries it —
//     dsn-01-pair-copy §5's rule: no dead rows).
//
// `Scan again` re-runs `scan_devices(12000)`; when the capability read itself
// failed it re-reads `diagnostics()` first. `Stop scan` cancels the running
// scan through `stop_scan` (ISSUE-235): the pending `scan_devices` answers
// with what it saw so far and that answer is rendered (nearby / nothing) —
// the stop is not "ignore the late answer". Late answers after a new mount,
// a new `begin()` or an unmount are dropped via a generation token and
// `isConnected` (the Settings / ChooseWorkout rule).
//
// Compact/medium: the contract ScreenHeaderPhone (`Add device`, back) over
// the body and the contract BottomBarTwoAction (`Back` | `Scan again` /
// `Stop scan`). Wide (≥ 1200 px): the LaptopShell owns the header (`Add
// device`, back chevron, rail `devices` active) and the footer bar, where
// the screen puts its one primary (`Scan again` / `Stop scan`) through
// ScreenContext.setFooterAction (ISSUE-249); the screen attaches only its
// body in the 1152 content column. The confirm sheet is the contract
// DialogShell + DialogForm in both compositions (the 406 px `Pair as control
// — laptop` card).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no new token, no component added under components/.

import "./Pair.css";
import "../lib/compactFooterBar.css";
import { BottomBarTwoAction } from "../components/BottomBarTwoAction";
import { DeviceRow } from "../components/DeviceRow";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { ListTile } from "../components/ListTile";
import { PrefRow } from "../components/PrefRow";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  diagnostics,
  devicesState,
  pairDevice,
  scanDevices,
  stopScan as requestStopScan,
  toErrorDto,
  type CapabilityRowDto,
  type DevicesDto,
  type DeviceRowDto,
  type DiscoveredDeviceDto,
  type ErrorDto
} from "../ipc";
import { capabilityAvailable } from "../lib/capabilities";
import { SbElement } from "../lib/element";
import { ErrorDialog } from "../lib/errorDialog";
import { createSpinner as createBusyRing } from "../lib/spinner";
import { deviceStateBusy, deviceStateLabel, deviceTone } from "../lib/deviceStatus";
import type { RouteName, ScreenContext } from "./screen";

/** The sb-action names the pair screen handles (and the shell observes). */
export const PAIR_ACTIONS = {
  /** ListTile action of one nearby tile (resolved to the device id on the row). */
  device: "pairDevice",
  /** `Scan again` — re-runs `scan_devices(12000)`. */
  scan: "scanAgain",
  /** `Stop scan` of the scanning state — cancels the running scan (`stop_scan`). */
  stop: "stopScan",
  /** The confirm sheet's primary: `pair_device(id)`. */
  confirm: "confirmPair",
  /** Cancel / close / scrim of the confirm sheet. */
  cancel: "cancelPair",
  /** The error dialog's `Retry` (a retryable pair / connect of the same device). */
  retry: "retryPair",
  /** The routed return after a successful pair from the pre-ride check. */
  paired: "paired"
} as const;

/** The scan timeout the card and the frame label fix (`12 s`). */
export const PAIR_SCAN_TIMEOUT_MS = 12000;

/**
 * The bounded wait of a `pair_device` call (F3): the core's device-lane wait
 * is 90 s (`DEVICE_LANE_CALL_WAIT`, F1) and the adapter's own connect call
 * times out at 30 s, so 95 s lets the core's named `timeout` reason arrive
 * first; past this the UI moves the pending pair to the failed dialog itself
 * instead of leaving an endless spinner (device report F3).
 */
export const PAIR_FAILURE_DEADLINE_MS = 95000;

/**
 * The reason-line copy key of one word of the core's device-failure
 * vocabulary (`screens.pair.reason.<word>`; the BE reason contract, F3).
 */
const REASON_WORD_KEYS: Readonly<Record<string, StringKey>> = {
  notFound: "screens.pair.reason.notFound",
  noAdapter: "screens.pair.reason.noAdapter",
  permissionDenied: "screens.pair.reason.permissionDenied",
  busyOtherProgram: "screens.pair.reason.busyOtherProgram",
  outOfSlots: "screens.pair.reason.outOfSlots",
  timeout: "screens.pair.reason.timeout",
  unsupported: "screens.pair.reason.unsupported",
  deviceRejected: "screens.pair.reason.deviceRejected",
  unknown: "screens.pair.reason.unknown"
};

/** The nine copy keys a device-failure `ErrorDto` may carry. */
const REASON_COPY_KEYS: Readonly<Record<string, StringKey>> = {
  "screens.pair.reason.notFound": "screens.pair.reason.notFound",
  "screens.pair.reason.noAdapter": "screens.pair.reason.noAdapter",
  "screens.pair.reason.permissionDenied": "screens.pair.reason.permissionDenied",
  "screens.pair.reason.busyOtherProgram": "screens.pair.reason.busyOtherProgram",
  "screens.pair.reason.outOfSlots": "screens.pair.reason.outOfSlots",
  "screens.pair.reason.timeout": "screens.pair.reason.timeout",
  "screens.pair.reason.unsupported": "screens.pair.reason.unsupported",
  "screens.pair.reason.deviceRejected": "screens.pair.reason.deviceRejected",
  "screens.pair.reason.unknown": "screens.pair.reason.unknown"
};

/**
 * The copy key of a failure's reason line: the DTO's `copyKey` when it is one
 * of the vocabulary's nine keys, else the key of its `reason` word, else
 * `unknown` — the raw `ErrorDto.message` never reaches the dialog.
 */
export function pairReasonKey(error: ErrorDto | null): StringKey {
  if (error !== null) {
    const copyKey = typeof error.copyKey === "string" ? error.copyKey : "";
    const byCopyKey = REASON_COPY_KEYS[copyKey];
    if (byCopyKey !== undefined) return byCopyKey;
    const word = typeof error.reason === "string" ? error.reason : "";
    const byWord = REASON_WORD_KEYS[word];
    if (byWord !== undefined) return byWord;
  }
  return "screens.pair.reason.unknown";
}

/** The reason line of a pairing failure in athlete language (PLT-19). */
export function pairReasonText(error: ErrorDto | null): string {
  return t(pairReasonKey(error));
}

/**
 * The failure the UI answers itself when a pair is still pending at the
 * deadline (F3): the vocabulary's `timeout` word — the same AnswerDto the
 * core sends when its own bounded wait expires, built from the copy table.
 */
export function pairTimeoutError(): ErrorDto {
  return {
    message: t("screens.pair.reason.timeout"),
    retryable: true,
    reason: "timeout",
    copyKey: "screens.pair.reason.timeout"
  };
}

/**
 * The bubbling `sb-action` a device-changing command emits after it succeeded
 * (ISSUE-234): `pair_device` here, `set_device_role` / `set_source_priority` /
 * `forget_device` in the Devices screen. The shell answers it with one
 * `devices_state()` re-read for the rail foot — the screens keep their own
 * re-read for their surface.
 */
export const DEVICES_CHANGED_ACTION = "devicesChanged";

const KIND_KEYS: Readonly<Record<string, StringKey>> = {
  trainer: "screens.pair.kind.trainer",
  heartRate: "screens.pair.kind.heartRate",
  cyclingPower: "screens.pair.kind.cyclingPower",
  speedCadence: "screens.pair.kind.speedCadence"
};

/**
 * The state of one `Scan sources` row (ISSUE-255, operator decision
 * 2026-12-21): `scanning` while the scan window runs on an available source,
 * `idle` (the `Available` word) otherwise and `unavailable` for a source the
 * platform does not offer — an unavailable source never animates.
 */
export type PairSourceState = "scanning" | "idle" | "unavailable";

/** The state of one capability (Scan sources) row for the current phase. */
export function sourceRowState(available: boolean, scanning: boolean): PairSourceState {
  if (!available) return "unavailable";
  return scanning ? "scanning" : "idle";
}

/** The two Scan-sources capability statements of the pair surface (PLT-12). */
export interface PairCapabilities {
  readonly ble: boolean;
  readonly ant: boolean;
}

/**
 * Derive the pair surface's two capability statements from the capability
 * rows of the one capability read (`DiagnosticsDto.capabilities`, UI-46): the
 * `ble` and `ant` rows are usable when the matrix states `available` /
 * `allowed`; every other state (or a missing row) reads as not available.
 */
export function pairCapabilities(
  rows: readonly CapabilityRowDto[] | null | undefined
): PairCapabilities {
  return { ble: capabilityAvailable(rows, "ble"), ant: capabilityAvailable(rows, "ant") };
}

/** The value word of one capability (Scan sources) row. */
export function sourceStateLabel(state: PairSourceState): string {
  if (state === "scanning") return t("screens.pair.capability.scanning");
  return t(
    state === "idle"
      ? "screens.pair.capability.available"
      : "screens.pair.capability.notAvailable"
  );
}

/**
 * A device row counts as connected for the `Connected` section (ISSUE-273):
 * the same rail-foot definition — a live link is `ready` or `degraded`; every
 * other DEV-05 state (`idle`, `scanning`, `connecting`, `reconnecting`,
 * `lost`, `closed`) is not listed. A degraded device stays visible with its
 * word (`Degraded`).
 */
export function isConnectedRow(row: DeviceRowDto): boolean {
  return row.line.state === "ready" || row.line.state === "degraded";
}

/**
 * The Pair slot of the shared busy ring (`ui/src/lib/spinner.ts`, issue 499):
 * all three slots (the scanning row, the pairing tile and the sheet primary)
 * carry the one ring and the Pair slot class that positions it; `aria-hidden`
 * comes with the ring.
 */
function createSpinner(): HTMLSpanElement {
  return createBusyRing("sb-screen-pair__spinner");
}

/** The catalogue label of a discovered kind word; an unknown word prints as-is. */
export function deviceKindLabel(kind: string): string {
  const key = KIND_KEYS[kind];
  return key === undefined ? kind : t(key);
}

/** The progress caption while `pair_device(id)` is in flight. */
export function pairingLabel(devices: readonly DiscoveredDeviceDto[], id: string): string {
  const device = devices.find((candidate) => candidate.id === id);
  return device === undefined
    ? t("screens.pair.pairing")
    : `${t("screens.pair.pairing")} ${device.name}`;
}

/** The progress caption while a remembered device's `Connect` is in flight. */
export function connectingLabel(devices: readonly DiscoveredDeviceDto[], id: string): string {
  const device = devices.find((candidate) => candidate.id === id);
  return device === undefined
    ? t("screens.pair.connecting")
    : `${t("screens.pair.connecting")} ${device.name}`;
}

/** The trailing word (and action) of one discovered tile. */
export type TileState = "pair" | "paired" | "connect";

/**
 * The tile state of a discovered device (HR-Tracker, ISSUE-236): `pair` for
 * an unpaired device, `paired` (inert) for a remembered device that is
 * connected right now, `connect` for a remembered device that is not — the
 * tile then offers the `Connect` action on the already registered id.
 */
export function tileState(device: DiscoveredDeviceDto): TileState {
  if (!device.paired) return "pair";
  return device.ready ? "paired" : "connect";
}

/** The trailing state word of a discovered tile. */
export function tileStatusLabel(device: DiscoveredDeviceDto): string {
  const state = tileState(device);
  if (state === "paired") return t("screens.pair.paired");
  return state === "connect" ? t("screens.pair.connect") : t("screens.pair.pair");
}

/** The phase the screen is in (tests / a11y hooks). */
export type PairPhase =
  | "loading"
  | "scanning"
  | "nearby"
  | "nothing"
  | "failed"
  | "unavailable"
  | "paired";

interface SourceRowParts {
  readonly item: HTMLLIElement;
  readonly row: PrefRow;
}

interface PairParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  capSection: HTMLElement;
  bleSource: SourceRowParts;
  antSource: SourceRowParts;
  progress: HTMLDivElement;
  progressLabel: HTMLParagraphElement;
  hint: HTMLElement;
  nearbySection: HTMLElement;
  nearbyLabel: SectionLabel;
  deviceList: HTMLUListElement;
  connectedSection: HTMLElement;
  connectedList: HTMLUListElement;
  empty: EmptyState;
  errorDialog: ErrorDialog;
  note: HTMLParagraphElement;
  footer: BottomBarTwoAction;
  sheetShell: DialogShell;
  sheetForm: DialogForm;
}

/** The device id a tile action carries: the nearest `[data-device-id]` row. */
function deviceIdFrom(event: Event): string | null {
  const row = (event.target as Element).closest("[data-device-id]");
  return row === null ? null : row.getAttribute("data-device-id");
}

export class ScreenPair extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #arrangement = "";
  #parts: PairParts | null = null;
  #phase: PairPhase = "loading";
  /** The capability rows of the last `diagnostics()` read, or null before it answered. */
  #capabilityRows: CapabilityRowDto[] | null = null;
  #devices: DiscoveredDeviceDto[] = [];
  /** Every currently connected device row (`ready` | `degraded`), ISSUE-273. */
  #connectedRows: DeviceRowDto[] = [];
  #confirm: DiscoveredDeviceDto | null = null;
  #pairingId: string | null = null;
  /** True while the in-flight `pair_device` is a `Connect` of a remembered device. */
  #pairingConnect = false;
  #error: ErrorDto | null = null;
  #failedFrom: "scan" | "pair" | "connect" = "scan";
  /** The kind word of the device whose pair / connect failed ("" after a scan failure). */
  #failedKind = "";
  /** The device id whose pair / connect failed ("" after a scan failure) — the Retry target. */
  #failedDeviceId = "";
  #origin: RouteName | null = null;
  #generation = 0;
  #scanToken = 0;
  /** Identifies the in-flight pair attempt; a deadline or new attempt bumps it. */
  #pairToken = 0;
  /** The UI deadline timer of the in-flight pair, or null. */
  #pairDeadline: ReturnType<typeof setTimeout> | null = null;
  /** True between pressing `Stop scan` and the scan's answer (double-press guard). */
  #stopping = false;

  /**
   * Report the wide LaptopShell header (title, subtitle) — set by mount from
   * ScreenContext.setHeader; null in compact.
   */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /**
   * The wide shell footer writer (mount passes ScreenContext.setFooterAction):
   * the wide composition's one primary (`Scan again` / `Stop scan`) sits in
   * the LaptopShell footer bar (ISSUE-249).
   */
  public setFooterAction:
    | ((label: string, actionName: string, disabled?: boolean) => void)
    | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
    this.addEventListener("keydown", this.onKeydown);
  }

  /** Leaving the DOM releases the pending pair deadline (unmount / route change). */
  disconnectedCallback(): void {
    this.clearPairDeadline();
  }

  /** True when the screen draws its wide composition (the LaptopShell route). */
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

  /** The phase currently rendered (tests / diagnostics). */
  get phase(): PairPhase {
    return this.#phase;
  }

  /**
   * The capability statements read at mount from the `diagnostics` capability
   * rows (the one capability read, UI-46), or null before it answered.
   */
  get capabilities(): PairCapabilities | null {
    return this.#capabilityRows === null ? null : pairCapabilities(this.#capabilityRows);
  }

  /** The raw capability rows of the last `diagnostics()` answer (tests). */
  get capabilityRows(): readonly CapabilityRowDto[] | null {
    return this.#capabilityRows;
  }

  /** The discovered devices of the last scan answer. */
  get devices(): readonly DiscoveredDeviceDto[] {
    return this.#devices;
  }

  /** The connected device rows of the last `devices_state` read. */
  get connectedDevices(): readonly DeviceRowDto[] {
    return this.#connectedRows;
  }

  /** The device whose `Pair as control` confirm sheet is open, or null. */
  get confirmDevice(): DiscoveredDeviceDto | null {
    return this.#confirm;
  }

  /** The last failed command's ErrorDto, or null. */
  get error(): ErrorDto | null {
    return this.#error;
  }

  /**
   * Start the surface: remember where the route was entered from (the shell's
   * pair origin — `preRide` is the §8.6 3 + 1 entry), reset the state and read
   * the capability rows through `diagnostics()`; with the `ble` row available
   * the scan starts next, otherwise the scan stays unused and the reason is
   * named.
   */
  begin(origin: RouteName | null = null): void {
    this.#origin = origin;
    this.#generation += 1;
    this.#scanToken += 1;
    this.#stopping = false;
    this.#devices = [];
    this.#connectedRows = [];
    this.#confirm = null;
    this.#pairingId = null;
    this.#pairingConnect = false;
    this.#failedFrom = "scan";
    this.#failedKind = "";
    this.#failedDeviceId = "";
    this.#pairToken += 1;
    this.clearPairDeadline();
    this.loadCapabilities();
  }

  protected render(): void {
    this.classList.add("sb-screen-pair");
    this.setAttribute("data-layout", this.#wide ? "wide" : "compact");
    const parts = this.ensureParts();

    parts.header.applyProps({ title: t("screens.pair.title"), back: true });
    if (this.#wide) this.setHeader?.(t("screens.pair.title"), "");

    this.renderCapabilities(parts);
    this.renderProgress(parts);
    this.renderNearby(parts);
    this.renderConnected(parts);
    this.renderStates(parts);
    this.renderActions(parts);
    this.renderSheet(parts);
    this.renderError(parts);
    this.compose(parts);
  }

  // ---- reads / commands -----------------------------------------------------

  /** Read `diagnostics()`; an available `ble` row starts the scan, else the reason is named. */
  private loadCapabilities(): void {
    this.#phase = "loading";
    this.#capabilityRows = null;
    this.#error = null;
    this.#scanToken += 1;
    this.requestRender();
    const generation = this.#generation;
    diagnostics().then(
      (dto) => {
        if (generation !== this.#generation || !this.isConnected) return;
        const rows = Array.isArray(dto.capabilities) ? dto.capabilities : [];
        this.#capabilityRows = rows;
        // ISSUE-273: the connected list is read in every phase (also the
        // capabilities-only one), before the scan starts.
        this.refreshConnected();
        if (!capabilityAvailable(rows, "ble")) {
          this.#phase = "unavailable";
          this.requestRender();
          return;
        }
        this.startScan();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#capabilityRows = null;
        this.#failedFrom = "scan";
        this.#failedDeviceId = "";
        const failure = toErrorDto(error);
        this.#error = failure;
        this.#phase = "failed";
        this.refreshConnected();
        this.requestRender();
      }
    );
  }

  /** Run one `scan_devices(12000)`; the scanning state renders before it answers. */
  private startScan(): void {
    const token = ++this.#scanToken;
    this.#stopping = false;
    this.#phase = "scanning";
    this.#error = null;
    this.requestRender();
    scanDevices(PAIR_SCAN_TIMEOUT_MS).then(
      (result) => {
        if (token !== this.#scanToken || !this.isConnected) return;
        this.#stopping = false;
        this.#devices = Array.isArray(result.devices) ? result.devices : [];
        this.#phase = this.#devices.length === 0 ? "nothing" : "nearby";
        this.refreshConnected();
        this.requestRender();
      },
      (error: unknown) => {
        if (token !== this.#scanToken || !this.isConnected) return;
        this.#stopping = false;
        this.#devices = [];
        this.#failedFrom = "scan";
        this.#failedDeviceId = "";
        const failure = toErrorDto(error);
        this.#error = failure;
        this.#phase = "failed";
        this.refreshConnected();
        this.requestRender();
      }
    );
  }

  /** `Scan again`: scan devices again, or re-read the capability rows first. */
  private scanAgain(): void {
    if (this.#pairingId !== null) return;
    if (this.#phase === "loading" || this.#phase === "scanning") return;
    const rows = this.#capabilityRows;
    if (rows === null) {
      // The capability read itself failed: re-read it before scanning.
      this.loadCapabilities();
      return;
    }
    if (!capabilityAvailable(rows, "ble")) return;
    this.startScan();
  }

  /**
   * `Stop scan`: cancel the running scan through `stop_scan` (ISSUE-235). The
   * pending `scan_devices` call answers with what advertised so far and that
   * answer is rendered (nearby or the nothing-found state); the scan token is
   * not bumped, so the answer is wanted, not thrown away. A second press while
   * the cancel is in flight is ignored.
   */
  private stopScan(): void {
    if (this.#phase !== "scanning" || this.#stopping) return;
    this.#stopping = true;
    this.requestRender();
    const generation = this.#generation;
    requestStopScan().then(
      () => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.refreshConnected();
      },
      () => {
        // The cancel itself failed: the scan still answers on its own; let the
        // operator press Stop scan again instead of a permanently disabled bar.
        this.#stopping = false;
        this.requestRender();
      }
    );
  }

  /**
   * Re-read `devices_state()` for the `Connected` section (ISSUE-273). A
   * failed side read is swallowed: the list keeps what it had and the scan /
   * pair / connect failure surface of this screen stays untouched. A late
   * answer after a new `begin()` or an unmount is dropped via the generation
   * token and `isConnected`.
   */
  private refreshConnected(): void {
    const generation = this.#generation;
    devicesState().then(
      (dto) => {
        if (generation !== this.#generation || !this.isConnected) return;
        const rows = Array.isArray(dto.devices) ? dto.devices : [];
        this.#connectedRows = rows.filter(isConnectedRow);
        this.requestRender();
      },
      () => {
        // Side read failed: keep the rows the section already showed.
      }
    );
  }

  /**
   * Leave the surface while a scan runs (`unmount`): release the backend scan
   * promptly so the next screen's reads do not wait behind it (ISSUE-235).
   */
  public cancelScan(): void {
    if (this.#phase !== "scanning") return;
    requestStopScan().catch(() => {
      // Unmounted: a failed cancel has nowhere to surface.
    });
  }

  /** A tile press: a controllable device confirms first, a sensor pairs directly. */
  private chooseDevice(id: string | null): void {
    if (id === null || this.#pairingId !== null) return;
    const device = this.#devices.find((candidate) => candidate.id === id);
    if (device === undefined) return;
    const state = tileState(device);
    if (state === "paired") return;
    if (state === "connect") {
      // A remembered device that is not connected: reconnect on the
      // registered id without the confirm sheet (HR-Tracker, ISSUE-236).
      this.pair(device.id, true);
      return;
    }
    if (device.controllable) {
      this.#confirm = device;
      this.requestRender();
      return;
    }
    this.pair(device.id, false);
  }

  /** Close the confirm sheet without pairing (nothing is sent). */
  private closeConfirm(): void {
    if (this.#confirm === null) return;
    // ISSUE-272: the sheet carries the busy state while `pair_device` runs —
    // cancel, Escape and the scrim do nothing until the answer clears it.
    if (this.#pairingId !== null) return;
    this.#confirm = null;
    this.requestRender();
  }

  /** The sheet's primary: `pair_device(id)` runs only here. */
  private confirmPair(): void {
    const device = this.#confirm;
    if (device === null || this.#pairingId !== null) return;
    // The sheet stays open (primary disabled + spinner) until `pair()`'s
    // success or failure callback clears `#confirm` (ISSUE-272).
    this.pair(device.id, false);
  }

  /**
   * Call `pair_device(id)` and render its `DevicesDto` answer. The wait is
   * bounded (F3): `PAIR_FAILURE_DEADLINE_MS` moves a still-pending pair to the
   * failed dialog with the `timeout` reason and drops the late answer.
   */
  private pair(id: string, connect: boolean): void {
    if (this.#pairingId !== null) return;
    const generation = this.#generation;
    const token = ++this.#pairToken;
    this.#pairingId = id;
    this.#pairingConnect = connect;
    this.#error = null;
    this.requestRender();
    this.armPairDeadline(id, connect);
    pairDevice(id).then(
      (dto) => {
        if (token !== this.#pairToken || generation !== this.#generation || !this.isConnected) {
          return;
        }
        this.clearPairDeadline();
        this.#pairingId = null;
        this.#pairingConnect = false;
        this.#confirm = null;
        this.applyPairAnswer(dto, id);
      },
      (error: unknown) => {
        if (token !== this.#pairToken || generation !== this.#generation || !this.isConnected) {
          return;
        }
        this.clearPairDeadline();
        this.failPair(error, id, connect);
      }
    );
  }

  /** Start the UI deadline of one pair attempt (F3). */
  private armPairDeadline(id: string, connect: boolean): void {
    this.clearPairDeadline();
    this.#pairDeadline = setTimeout(() => {
      this.#pairDeadline = null;
      // The attempt is over for the UI: bumping the pair token drops the late
      // answer of the promise like a late answer after a new begin().
      this.#pairToken += 1;
      this.failPair(pairTimeoutError(), id, connect);
    }, PAIR_FAILURE_DEADLINE_MS);
  }

  /** Release the pending pair deadline timer, if any. */
  private clearPairDeadline(): void {
    if (this.#pairDeadline === null) return;
    clearTimeout(this.#pairDeadline);
    this.#pairDeadline = null;
  }

  /** Move a failed pair / connect to the failed dialog (F3). */
  private failPair(error: unknown, id: string, connect: boolean): void {
    const kind = this.#devices.find((candidate) => candidate.id === id)?.kind ?? "";
    this.#pairingId = null;
    this.#pairingConnect = false;
    this.#confirm = null;
    this.#failedFrom = connect ? "connect" : "pair";
    this.#failedKind = kind;
    this.#failedDeviceId = id;
    this.#error = toErrorDto(error);
    this.#phase = "failed";
    // The last connected list may be stale after a failed connect too.
    this.refreshConnected();
    this.requestRender();
  }

  /** The dialog's `Retry`: `pair_device(id)` again on the failed device. */
  private retryPair(): void {
    if (this.#pairingId !== null || !this.canRetryPair()) return;
    const connect = this.#failedFrom === "connect";
    this.#phase = "nearby";
    this.#error = null;
    this.pair(this.#failedDeviceId, connect);
  }

  /** True when the failed dialog offers `Retry` (retryable pair/connect of a known device). */
  private canRetryPair(): boolean {
    return (
      this.#error?.retryable === true && this.#failedFrom !== "scan" && this.#failedDeviceId !== ""
    );
  }

  /**
   * Mark the paired device in the list and show the connected devices from
   * `devices_state()`. Only a ready row counts as paired (F3): a row that is
   * not ready (or a missing row) returns to the nearby list with the tile
   * offering `Connect`. Entered from the pre-ride check the screen returns to
   * `preRide` (the §8.6 3 + 1 entry; the check re-reads on mount).
   */
  private applyPairAnswer(dto: DevicesDto, id: string): void {
    const rows = Array.isArray(dto.devices) ? dto.devices : [];
    const row = rows.find((candidate) => candidate.line.id === id) ?? null;
    const ready = row?.line.ready ?? false;
    this.#devices = this.#devices.map((device) =>
      device.id === id ? { ...device, paired: true, ready } : device
    );
    this.#phase = ready ? "paired" : "nearby";
    // ISSUE-273: the connected section lists `devices_state`, re-read after
    // the pair answer (the promise has settled, the shell lock is released).
    this.refreshConnected();
    this.requestRender();
    // The rail foot is fed from `devices_state()`: tell the shell the paired
    // set changed (ISSUE-234) so it re-reads the rows in place.
    this.emit("sb-action", { name: DEVICES_CHANGED_ACTION });
    if (this.#origin === "preRide") {
      this.emit("sb-action", { name: PAIR_ACTIONS.paired, route: "preRide" });
    }
  }

  // ---- rendering ------------------------------------------------------------

  private renderCapabilities(parts: PairParts): void {
    const rows = this.#capabilityRows;
    parts.capSection.hidden = rows === null;
    if (rows === null) return;
    const scanning = this.#phase === "scanning";
    this.renderSource(parts.bleSource, "screens.pair.capability.ble", capabilityAvailable(rows, "ble"), scanning);
    this.renderSource(parts.antSource, "screens.pair.capability.ant", capabilityAvailable(rows, "ant"), scanning);
  }

  /**
   * One `Scan sources` row (ISSUE-255/268): the value word and the spinner
   * in the row itself belong to the capability row; only an available source
   * shows the spinner while the scan window runs (CSS gates it on
   * `data-state="scanning"`). The 4 px track is gone.
   */
  private renderSource(
    source: SourceRowParts,
    labelKey: StringKey,
    available: boolean,
    scanning: boolean
  ): void {
    const state = sourceRowState(available, scanning);
    source.item.setAttribute("data-state", state);
    source.row.applyProps({ label: t(labelKey), value: sourceStateLabel(state) });
  }

  private renderProgress(parts: PairParts): void {
    let text = "";
    let mode = "pairing";
    if (this.#pairingId !== null) {
      mode = this.#pairingConnect ? "connecting" : "pairing";
      text = this.#pairingConnect
        ? connectingLabel(this.#devices, this.#pairingId)
        : pairingLabel(this.#devices, this.#pairingId);
    }
    parts.progress.hidden = text === "";
    // The tip card belongs to the scanning state and to the nothing-found
    // state: a sleeping strap produces exactly this empty result, so the
    // guidance has to be there when it does (HR-Tracker, ISSUE-236).
    parts.hint.hidden = this.#phase !== "scanning" && this.#phase !== "nothing";
    if (text === "") return;
    parts.progress.setAttribute("data-mode", mode);
    parts.progress.setAttribute("aria-label", text);
    parts.progressLabel.textContent = text;
  }

  private renderNearby(parts: PairParts): void {
    const showSection = this.#phase === "nearby" || this.#phase === "nothing";
    parts.nearbySection.hidden = !showSection;
    parts.nearbyLabel.applyProps({
      label:
        this.#phase === "nothing"
          ? t("screens.pair.nothing.label")
          : t("screens.pair.nearby")
    });
    parts.deviceList.hidden = this.#phase !== "nearby";
    const signature = this.#devices
      .map(
        (device) =>
          `${device.id}|${device.name}|${device.kind}|${device.paired ? 1 : 0}|${
            device.ready ? 1 : 0
          }|${device.controllable ? 1 : 0}|${this.#pairingId === device.id ? 1 : 0}`
      )
      .join("\n");
    if (parts.deviceList.getAttribute("data-signature") === signature) return;
    parts.deviceList.setAttribute("data-signature", signature);
    parts.deviceList.replaceChildren(
      ...this.#devices.map((device) => this.createDeviceRow(device))
    );
  }

  private createDeviceRow(device: DiscoveredDeviceDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-pair__device";
    item.setAttribute("data-device-id", device.id);
    item.setAttribute("data-kind", device.kind);
    item.setAttribute("data-paired", device.paired ? "true" : "false");
    item.setAttribute("data-ready", device.ready ? "true" : "false");
    // ISSUE-272: the tile whose `pair_device` is in flight announces the busy
    // state and carries the spinner in its row; the state word stays in the
    // progress line, so this tile's status is cleared while it pairs.
    const pairing = device.id === this.#pairingId;
    if (pairing) {
      item.setAttribute("data-pairing", "true");
      item.setAttribute("aria-busy", "true");
    } else {
      item.removeAttribute("data-pairing");
      item.removeAttribute("aria-busy");
    }
    const state = tileState(device);

    const tile = document.createElement("sb-list-tile") as ListTile;
    tile.applyProps({
      title: device.name,
      meta: deviceKindLabel(device.kind),
      status: pairing ? "" : tileStatusLabel(device),
      // `Paired` (connected right now) is inert and a pairing tile is inert
      // (double-click guard); `Pair` and `Connect` are the tile's button.
      action: state === "paired" || pairing ? "" : PAIR_ACTIONS.device
    });
    item.append(tile, createSpinner());
    return item;
  }

  private renderConnected(parts: PairParts): void {
    const rows = this.#connectedRows;
    parts.connectedSection.hidden = rows.length === 0;
    const signature = rows
      .map(
        (row) =>
          `${row.line.id}|${row.line.name}|${row.kind}|${row.line.state}|${
            row.line.ready ? 1 : 0
          }`
      )
      .join("\n");
    if (parts.connectedList.getAttribute("data-signature") === signature) return;
    parts.connectedList.setAttribute("data-signature", signature);
    parts.connectedList.replaceChildren(
      ...rows.map((row) => this.createConnectedRow(row))
    );
  }

  private createConnectedRow(row: DeviceRowDto): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-pair__connected-row";
    item.setAttribute("data-device-id", row.line.id);
    item.setAttribute("data-ready", row.line.ready ? "true" : "false");

    const deviceRow = document.createElement("sb-device-row") as DeviceRow;
    deviceRow.applyProps({
      name: row.line.name,
      meta: deviceKindLabel(row.kind),
      state: deviceStateLabel(row.line.state),
      tone: deviceTone(row.line),
      busy: deviceStateBusy(row.line.state)
    });
    item.append(deviceRow);
    return item;
  }

  private renderStates(parts: PairParts): void {
    const nothing = this.#phase === "nothing";
    const unavailable = this.#phase === "unavailable";

    parts.empty.hidden = !nothing && !unavailable;
    if (nothing) {
      parts.empty.applyProps({
        title: t("screens.pair.nothing.title"),
        body: "",
        actionLabel: ""
      });
    } else if (unavailable) {
      parts.empty.applyProps({
        title: t("screens.pair.unavailable.title"),
        body: t("screens.pair.unavailable.body"),
        actionLabel: ""
      });
    }

    let note = "";
    if (this.#phase === "nearby") {
      // The master's note is about trainers: only show it when a tile can be
      // paired as control (a strap-only list carries no such rule, ISSUE-236).
      if (this.#devices.some((device) => device.controllable)) note = t("screens.pair.trainerNote");
    } else if (nothing) {
      note = t("screens.pair.nothing.note");
    }
    parts.note.hidden = note === "";
    parts.note.textContent = note;
  }

  /** The error dialog's title by the command that failed (F3). */
  private failedTitle(): string {
    if (this.#failedFrom === "connect") return t("screens.pair.failed.connect");
    if (this.#failedFrom === "pair") return t("screens.pair.failed.pair");
    return t("screens.pair.failed.scan");
  }

  /**
   * The failed phase's titled error dialog (F3): title, reason sentence from
   * the device-failure vocabulary (never the raw `ErrorDto.message`) and the
   * actions — `Retry` + `Scan again` for a retryable pair / connect of a known
   * device, `Scan again` alone otherwise.
   */
  private renderError(parts: PairParts): void {
    if (this.#phase !== "failed") return;
    const retry = this.canRetryPair();
    parts.errorDialog.applyProps({
      title: this.failedTitle(),
      body: pairReasonText(this.#error),
      note:
        this.#failedFrom !== "scan" && this.#failedKind === "heartRate"
          ? t("screens.pair.failed.strapSecure")
          : "",
      primaryLabel: retry ? t("screens.pair.failed.retry") : t("screens.pair.scanAgain"),
      primaryName: retry ? PAIR_ACTIONS.retry : PAIR_ACTIONS.scan,
      secondaryLabel: retry ? t("screens.pair.scanAgain") : "",
      secondaryName: PAIR_ACTIONS.scan,
      cancelName: PAIR_ACTIONS.cancel
    });
  }

  private renderActions(parts: PairParts): void {
    const scanning = this.#phase === "scanning";
    const busy = this.#pairingId !== null;
    const scanDisabled =
      this.#stopping ||
      (!scanning && (busy || this.#phase === "loading" || this.#phase === "unavailable"));
    const label = scanning ? t("screens.pair.stopScan") : t("screens.pair.scanAgain");
    const action = scanning ? PAIR_ACTIONS.stop : PAIR_ACTIONS.scan;

    parts.footer.applyProps({
      secondaryLabel: t("common.back"),
      secondaryAction: "back",
      primaryLabel: label,
      primaryAction: action,
      primaryDisabled: scanDisabled
    });
    // Wide: the same primary lives in the LaptopShell footer bar (ISSUE-249).
    if (this.#wide) this.setFooterAction?.(label, action, scanDisabled);
  }

  private renderSheet(parts: PairParts): void {
    const device = this.#confirm;
    if (device === null) return;
    const busy = this.#pairingId !== null;
    parts.sheetShell.applyProps({ dismissName: PAIR_ACTIONS.cancel });
    parts.sheetForm.applyProps({
      title: t("screens.pair.confirm.title"),
      body: `${device.name} · ${t("screens.pair.confirm.line")}`,
      closable: true,
      closeName: PAIR_ACTIONS.cancel,
      primaryLabel: t("screens.pair.confirm.primary"),
      primaryName: PAIR_ACTIONS.confirm,
      primaryDisabled: busy,
      secondaryLabel: t("screens.pair.confirm.cancel"),
      secondaryName: PAIR_ACTIONS.cancel
    });
    // ButtonPrimary.render replaces its children on the first render
    // (`replaceChildren(label)`), so the spinner sync runs after the
    // DialogForm render and the ButtonPrimary render it queues (two
    // microtask hops, ISSUE-272).
    queueMicrotask(() => {
      queueMicrotask(() => this.syncSheetSpinner(parts));
    });
  }

  /** Attach/remove the spinner inside the sheet's primary (ISSUE-272). */
  private syncSheetSpinner(parts: PairParts): void {
    // `DialogForm.ensureParts` always creates `.sb-dialog-form__primary`; the
    // two-hop microtask above runs after that render.
    const primary = parts.sheetForm.querySelector<HTMLElement>(
      ".sb-dialog-form__primary"
    ) as HTMLElement;
    const busy = this.#pairingId !== null;
    const existing = primary.querySelector(".sb-screen-pair__spinner");
    if (busy) {
      if (existing === null) primary.append(createSpinner());
    } else if (existing !== null) {
      existing.remove();
    }
  }

  /** Attach the compact composition or the wide body, plus the open overlay. */
  private compose(parts: PairParts): void {
    const sheet = this.#confirm !== null;
    const error = this.#phase === "failed";
    const arrangement = `${this.#wide ? "wide" : "compact"}:${sheet ? "sheet" : "plain"}:${
      error ? "error" : "plain"
    }`;
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    const overlay = sheet ? parts.sheetShell : error ? parts.errorDialog : null;
    if (this.#wide) {
      this.replaceChildren(...(overlay === null ? [parts.body] : [parts.body, overlay]));
      return;
    }
    if (overlay === null) {
      this.replaceChildren(parts.header, parts.body, parts.footer);
      return;
    }
    this.replaceChildren(parts.header, parts.body, parts.footer, overlay);
  }

  private ensureParts(): PairParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-pair__header");
    header.applyProps({ title: t("screens.pair.title"), back: true });

    const body = document.createElement("div");
    body.className = "sb-screen-pair__body";

    const capSection = document.createElement("section");
    capSection.className = "sb-screen-pair__capabilities";
    const capLabel = document.createElement("sb-section-label") as SectionLabel;
    capLabel.applyProps({ label: t("screens.pair.sources") });
    // The `Scan sources` rows (ISSUE-255/268): the capability row is wrapped
    // in a screen-local list item that also carries its spinner in the row —
    // the contract PrefRow owns its own children and is not modified.
    const sourceList = document.createElement("ul");
    sourceList.className = "sb-screen-pair__source-list";
    sourceList.setAttribute("aria-label", t("screens.pair.sources"));
    const createSource = (capability: "ble" | "ant", labelKey: StringKey): SourceRowParts => {
      const item = document.createElement("li");
      item.className = "sb-screen-pair__source";
      item.setAttribute("data-capability", capability);
      item.setAttribute("data-state", "unavailable");
      const row = document.createElement("sb-pref-row") as PrefRow;
      row.classList.add("sb-screen-pair__capability");
      row.applyProps({
        label: t(labelKey),
        value: t("screens.pair.capability.notAvailable")
      });
      item.append(createSpinner(), row);
      sourceList.append(item);
      return { item, row };
    };
    const bleSource = createSource("ble", "screens.pair.capability.ble");
    const antSource = createSource("ant", "screens.pair.capability.ant");
    capSection.append(capLabel, sourceList);

    const progress = document.createElement("div");
    progress.className = "sb-screen-pair__progress";
    progress.setAttribute("role", "progressbar");
    progress.setAttribute("aria-label", t("screens.pair.scanning"));
    progress.hidden = true;
    const progressLabel = document.createElement("p");
    progressLabel.className = "sb-screen-pair__progress-label";
    const progressTrack = document.createElement("div");
    progressTrack.className = "sb-screen-pair__progress-track";
    progressTrack.setAttribute("aria-hidden", "true");
    const progressFill = document.createElement("div");
    progressFill.className = "sb-screen-pair__progress-fill";
    progressTrack.append(progressFill);
    progress.append(progressLabel, progressTrack);

    const hint = document.createElement("aside");
    hint.className = "sb-screen-pair__hint";
    hint.hidden = true;
    const hintLabel = document.createElement("sb-section-label") as SectionLabel;
    hintLabel.applyProps({ label: t("screens.pair.hint.label") });
    const hintBody = document.createElement("p");
    hintBody.className = "sb-screen-pair__hint-body";
    hintBody.textContent = t("screens.pair.hint.body");
    hint.append(hintLabel, hintBody);

    const nearbySection = document.createElement("section");
    nearbySection.className = "sb-screen-pair__nearby";
    const nearbyLabel = document.createElement("sb-section-label") as SectionLabel;
    nearbyLabel.applyProps({ label: t("screens.pair.nearby") });
    const deviceList = document.createElement("ul");
    deviceList.className = "sb-screen-pair__device-list";
    nearbySection.append(nearbyLabel, deviceList);

    const connectedSection = document.createElement("section");
    connectedSection.className = "sb-screen-pair__connected";
    connectedSection.hidden = true;
    const connectedLabel = document.createElement("sb-section-label") as SectionLabel;
    connectedLabel.applyProps({ label: t("screens.pair.connected") });
    const connectedList = document.createElement("ul");
    connectedList.className = "sb-screen-pair__connected-list";
    connectedSection.append(connectedLabel, connectedList);

    const empty = document.createElement("sb-empty-state") as EmptyState;
    empty.classList.add("sb-screen-pair__empty");
    empty.hidden = true;

    const note = document.createElement("p");
    note.className = "sb-screen-pair__note";
    note.hidden = true;

    body.append(
      capSection,
      progress,
      connectedSection,
      hint,
      nearbySection,
      empty,
      note
    );

    const footer = document.createElement("sb-bottom-bar-two-action") as BottomBarTwoAction;
    footer.classList.add("sb-screen-pair__footer", "sb-compact-footer-bar");

    const sheetShell = document.createElement("sb-dialog-shell") as DialogShell;
    sheetShell.classList.add("sb-screen-pair__sheet-shell");
    sheetShell.applyProps({ dismissName: PAIR_ACTIONS.cancel });
    const sheetForm = document.createElement("sb-dialog-form") as DialogForm;
    sheetForm.classList.add("sb-screen-pair__sheet");
    sheetForm.applyProps({
      closable: true,
      closeName: PAIR_ACTIONS.cancel,
      primaryLabel: t("screens.pair.confirm.primary"),
      primaryName: PAIR_ACTIONS.confirm,
      secondaryLabel: t("screens.pair.confirm.cancel"),
      secondaryName: PAIR_ACTIONS.cancel
    });
    sheetShell.cardSlot.append(sheetForm);

    const errorDialog = document.createElement("sb-error-dialog") as ErrorDialog;
    errorDialog.classList.add("sb-screen-pair__error");

    this.#parts = {
      header,
      body,
      capSection,
      bleSource,
      antSource,
      progress,
      progressLabel,
      hint,
      nearbySection,
      nearbyLabel,
      deviceList,
      connectedSection,
      connectedList,
      empty,
      errorDialog,
      note,
      footer,
      sheetShell,
      sheetForm
    };
    return this.#parts;
  }

  // ---- actions --------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    // Our own routed re-emit (the preRide return) bubbles back to the host;
    // ignore it so the screen never answers itself. A shell-forwarded footer
    // action (Scan again / Stop scan) arrives on this element without a route
    // and is answered like a child component's action (ISSUE-249).
    if (event.target === this && "route" in detail) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case PAIR_ACTIONS.device:
        this.chooseDevice(deviceIdFrom(event));
        break;
      case PAIR_ACTIONS.confirm:
        this.confirmPair();
        break;
      case PAIR_ACTIONS.cancel:
        this.closeConfirm();
        break;
      case PAIR_ACTIONS.retry:
        this.retryPair();
        break;
      case PAIR_ACTIONS.scan:
        this.scanAgain();
        break;
      case PAIR_ACTIONS.stop:
        this.stopScan();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    if (this.#confirm === null) return;
    event.preventDefault();
    this.closeConfirm();
  };
}

if (!customElements.get("sb-screen-pair")) {
  customElements.define("sb-screen-pair", ScreenPair);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenPair | null = null;

/** Render the pair surface into the shell's screen host and start its read. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-pair") as ScreenPair;
  screen.className = "sb-screen sb-screen-pair";
  screen.setAttribute("data-route", ctx.route);
  screen.setHeader = ctx.setHeader ?? null;
  screen.setFooterAction = ctx.setFooterAction ?? null;
  screen.wide = ctx.wide === true;
  active = screen;
  root.replaceChildren(screen);
  screen.begin(ctx.origin ?? null);
}

/** The pair surface is fully DTO-driven through its own reads; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own wrapper answers.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.cancelScan();
  active.setHeader = null;
  active.setFooterAction?.("", "", false);
  active.setFooterAction = null;
  active.remove();
  active = null;
}
