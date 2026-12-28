// <sb-screen-cluster> — the Cluster device-management surface (Cluster-Sync-MVP
// UI card; CLU-01, CLU-02, CLU-22, PLT-07, PLT-08, PLT-13, NFR-57, NFR-63;
// DSN-10 `Cluster — laptop` / `Cluster — phone`, DSN-13 `Pair a device`,
// `Enter the code`, `Trusted devices`, `Incompatible peer`; plan §4).
//
// One screen for both compositions (plan §4.3/§4.6): the wide laptop block
// sits inside the LaptopShell (1152 content column, `<sb-cluster-block>` with
// the six-column `ClusterRowWide` rows and the `Pair a device` primary in the
// shell footer); compact/medium renders the same sections with
// `ScreenHeaderPhone` (`Cluster` / `on WLAN via mDNS · no server, no internet`),
// the 64 px `ClusterRowPhone` rows and one primary in the screen body.
//
// Sections in fixed order (plan §4.1): THIS DEVICE, NEARBY, PAIRED DEVICES,
// REFUSED (attached only while the list is non-empty), WHAT TRUST MEANS. Every
// row carries dot + word ("a role never rests on hue", DSN-10 decision 3) and
// all numbers, names, versions and words come from `ClusterStateDto` (ADR-0006
// — no clock or count arithmetic in the UI).
//
// States: loading (the first `cluster_scan()` is in flight), error (the
// contract EmptyState with the reason and `Retry`, plus the jump to the Setup
// screen's permission rows when the reason is a missing permission — issue 493,
// `isPermissionFailure`), empty nearby (a quiet note), scanning nearby (the
// shared busy ring + `Scanning` in the slot of the empty note while the core's
// look is `scanning` — issue 499, issue 509: the look is always on, so the line
// stays until a peer appears; the quiet note shows only when the core reports
// `settled`), and the filled surface. The screen polls
// `cluster_state()` at 1 Hz (`CLUSTER_POLL_MS = 1000`), one request at a time;
// its first read on mount and its `Retry` call `cluster_scan()`, which re-arms
// the look at once (the poll renews it on the core's 5-s interval); a late
// answer after unmount or a
// fresh mount is dropped through the module token and `isConnected`. Every
// action re-reads the state (`requestRefresh`).
//
// Pairing: the admitting side opens a dialog with the six-digit code from
// `pairing { code, validForMs, rollsInMs }` shown as `418 907` (34/600 master
// at the 32 px metric step, 6 px tracking, centred), `rolls every 30 s ·
// valid 120 s`, `Pairing grants trust · unpair revokes it` and `Cancel`
// (`cluster_cancel_pairing`). The joining side opens `Enter the code` from a
// NEARBY row: `shown on <Name> · <platform>`, six code cells, the three help
// lines and `Cancel` / `Pair` (`cluster_pair_with_code { deviceId, code }`);
// a wrong or expired code is an inline dialog error, the fifth wrong attempt
// leaves the code invalidated, and an incompatible data/protocol version
// opens the DSN-13 refusal dialog (`Cannot join — data version`,
// `Nothing was written · your store stays usable`, one `Close`). No QR in the
// MVP (plan §4.6 deviation 3).
//
// `Unpair` sits on the PAIRED DEVICES row without a confirmation dialog
// (DSN-13: unpair revokes trust, the other device keeps its copy).

import "./Cluster.css";
import { ButtonPrimary } from "../components/ButtonPrimary";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { ClusterBlock } from "../components/ClusterBlock";
import { ClusterRowPhone } from "../components/ClusterRowPhone";
import { ClusterRowWide } from "../components/ClusterRowWide";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { ScreenHeaderPhone } from "../components/ScreenHeaderPhone";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  clusterCancelPairing,
  clusterConnect,
  clusterDisconnect,
  clusterPairWithCode,
  clusterScan,
  clusterStartPairing,
  clusterState,
  clusterUnpair,
  toErrorDto,
  type ClusterPairedPeerDto,
  type ClusterPeerDto,
  type ClusterStateDto,
  type ErrorDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { formatClockTime } from "../lib/format";
import { createSpinner } from "../lib/spinner";
import { formatHistoryWideDate } from "./History";
import type { ScreenContext } from "./screen";

/** Poll cadence of the cluster state (1 Hz, plan §4). */
export const CLUSTER_POLL_MS = 1000;

/**
 * The `discovery` word of the core while the always-on look runs (issue 499,
 * issue 509; `ClusterDiscoveryState::Scanning`). The UI never computes the
 * look or its interval — it reads the word from `ClusterStateDto.discovery`
 * (ADR-0006).
 */
export const DISCOVERY_SCANNING = "scanning";

/**
 * A paired row reads `not reachable` when it is not connected or its last
 * keepalive frame is older than 3 s (plan §4.4; the DTO carries the age in ms).
 */
export const NOT_REACHABLE_AGE_MS = 3000;

/** The sb-action names the cluster screen handles. */
export const CLUSTER_ACTIONS = {
  retry: "clusterRetry",
  startPairing: "clusterStartPairing",
  cancelPairing: "clusterCancelPairing",
  openPair: "clusterOpenPair",
  pair: "clusterPair",
  cancelPair: "clusterCancelPair",
  connect: "clusterConnect",
  disconnect: "clusterDisconnect",
  unpair: "clusterUnpair",
  closeRefusal: "clusterCloseRefusal",
  openPermissions: "clusterOpenPermissions"
} as const;

/** The six `WHAT TRUST MEANS` statements in the plan §4.1 order. */
export const TRUST_KEYS: readonly StringKey[] = [
  "screens.cluster.trust.grant",
  "screens.cluster.trust.only",
  "screens.cluster.trust.pin",
  "screens.cluster.trust.unpair",
  "screens.cluster.trust.lan",
  "screens.cluster.trust.mvp"
];

const TRANSPORT_KEYS: Readonly<Record<string, StringKey>> = {
  wired: "screens.cluster.transport.wired",
  wifi: "screens.cluster.transport.wifi",
  unknown: "screens.cluster.transport.unknown"
};

/** `418907` -> `418 907` (the DSN-13 code look; the DTO carries raw digits). */
export function formatPairingCode(code: string): string {
  const digits = String(code ?? "").replace(/\D/g, "");
  if (digits.length <= 3) return digits;
  return `${digits.slice(0, 3)} ${digits.slice(3)}`;
}

/** The transport word of the DTO (`wired` / `wifi` / `unknown`). */
export function transportWord(transport: string): string {
  const key = TRANSPORT_KEYS[transport];
  return key === undefined ? transport : t(key);
}

/**
 * The fixed permission wording of a failed cluster start (issue 493).
 * `ErrorDto` carries no code (`message` + `retryable` only) and the start
 * failure travels as text from the discovery adapter into `ErrorDto.message`:
 * the Android NSD bridge answers `err:permission:…` and
 * `sb_adapter_android::cluster::describe_start_failure` words it
 * `local network permission required (step permission: …)`, which the cluster
 * runtime prefixes with `the cluster service could not start: `. Both markers
 * are literals of that one function, so a listener or network failure (another
 * step word) and a shell with no LAN cluster wired (`CLUSTER_NOT_WIRED`) never
 * match.
 */
export const CLUSTER_PERMISSION_MARKERS: readonly string[] = [
  "local network permission required",
  "step permission:"
];

/**
 * True when a cluster read failed for want of a permission (issue 493): the
 * Cluster error state offers the jump to the permission rows beside `Retry`
 * only then. An empty or malformed message is never a permission cause.
 */
export function isPermissionFailure(error: { message?: unknown } | null): boolean {
  const message = typeof error?.message === "string" ? error.message.toLowerCase() : "";
  if (message === "") return false;
  return CLUSTER_PERMISSION_MARKERS.some((marker) => message.includes(marker));
}

/** `id 8f3c` — the short device id of CLU-01. */
export function shortIdText(shortId: string): string {
  return `${t("screens.cluster.words.id")} ${shortId}`;
}

/** `paired 04 Dec 2026 · key pinned` — the DSN-13 trust line. */
export function pairedMeta(peer: ClusterPairedPeerDto): string {
  const date = formatHistoryWideDate(peer.pairedAtMs);
  const paired = date === ""
    ? t("screens.cluster.words.paired")
    : `${t("screens.cluster.words.paired")} ${date}`;
  return peer.keyPinned
    ? `${paired}${t("screens.cluster.words.join")}${t("screens.cluster.words.keyPinned")}`
    : paired;
}

/** True while the paired peer answers keepalive (connected and seen in 3 s). */
export function isReachable(peer: ClusterPairedPeerDto): boolean {
  if (peer.connected !== true) return false;
  return peer.lastSeenAgeMs === null || peer.lastSeenAgeMs <= NOT_REACHABLE_AGE_MS;
}

/** The state word of a NEARBY row. */
export function nearbyStateWord(peer: ClusterPeerDto): string {
  if (typeof peer.refusedReason === "string" && peer.refusedReason !== "") {
    return peer.refusedReason;
  }
  if (peer.paired) {
    return peer.connected
      ? t("screens.cluster.words.connected")
      : t("screens.cluster.words.notReachable");
  }
  return t("screens.cluster.words.nearby");
}

/** What a NEARBY row offers: `pair` (discovered), `connect` (paired, offline) or none. */
export function nearbyAction(peer: ClusterPeerDto): "pair" | "connect" | "" {
  if (typeof peer.refusedReason === "string" && peer.refusedReason !== "") return "";
  if (!peer.paired) return "pair";
  return peer.connected ? "" : "connect";
}

/**
 * The DSN-13 refusal dialog for an incompatible peer, or null for any other
 * pairing failure: the title and the body name my own version from the DTO
 * and the peer by name; the title/bodies are the DSN-13 wording.
 */
export function refusalForMessage(
  dto: ClusterStateDto | null,
  peerName: string,
  message: string
): { title: string; body: string } | null {
  const lower = message.toLowerCase();
  const data = lower.includes("data version");
  const protocol = lower.includes("protocol version");
  if (!data && !protocol) return null;
  const version = data ? dto?.dataVersion ?? 0 : dto?.protocolVersion ?? 0;
  const lead = t(data ? "screens.cluster.refusal.dataBody" : "screens.cluster.refusal.protocolBody");
  const body = `${lead} ${version}${t("screens.cluster.refusal.bodyMiddle")} ${peerName} ${t(
    "screens.cluster.refusal.bodySuffix"
  )}`;
  return {
    title: t(data ? "screens.cluster.refusal.dataTitle" : "screens.cluster.refusal.protocolTitle"),
    body
  };
}

interface ClusterParts {
  header: ScreenHeaderPhone;
  body: HTMLDivElement;
  block: ClusterBlock;
  sections: HTMLDivElement;
  loading: HTMLParagraphElement;
  errorBlock: HTMLDivElement;
  errorView: EmptyState;
  permissionJump: ButtonSecondary;
  actionError: HTMLParagraphElement;
  thisSection: HTMLElement;
  thisList: HTMLUListElement;
  nearbySection: HTMLElement;
  nearbyList: HTMLUListElement;
  nearbyEmpty: HTMLParagraphElement;
  nearbyScan: HTMLParagraphElement;
  pairedSection: HTMLElement;
  pairedList: HTMLUListElement;
  refusedSection: HTMLElement;
  refusedList: HTMLUListElement;
  trustSection: HTMLElement;
  trustList: HTMLUListElement;
  compactPair: ButtonPrimary;
  pairingShell: DialogShell;
  pairingForm: DialogForm;
  pairingCode: HTMLParagraphElement;
  codeShell: DialogShell;
  codeForm: DialogForm;
  codeBody: HTMLDivElement;
  codeCells: HTMLDivElement;
  codeInputs: HTMLInputElement[];
  codeError: HTMLParagraphElement;
  refusalShell: DialogShell;
  refusalForm: DialogForm;
  refusalBody: HTMLDivElement;
  refusalFooter: HTMLParagraphElement;
}

/** The device id a row action carries: the nearest `[data-device-id]` row. */
function deviceIdFrom(event: Event): string | null {
  const row = (event.target as Element).closest("[data-device-id]");
  return row === null ? null : row.getAttribute("data-device-id");
}

interface RowActionSpec {
  label: string;
  action: string;
}

export class ScreenCluster extends SbElement {
  static observedAttributes = ["wide"];
  static override booleanAttributes = ["wide"];

  #wide = false;
  #appliedWide: boolean | null = null;
  #parts: ClusterParts | null = null;
  #dto: ClusterStateDto | null = null;
  #error: ErrorDto | null = null;
  #actionError = "";
  #busy = false;
  #enterCode: ClusterPeerDto | null = null;
  #enterError = "";
  #enterCancelled = false;
  #enterBusy = false;
  #enterToken = 0;
  #refusal: { title: string; body: string } | null = null;
  /** True while one `cluster_state()` poll request is in flight. */
  pollInFlight = false;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /** The wide shell footer writer (mount passes ScreenContext.setFooterAction). */
  public setFooterAction:
    | ((label: string, actionName: string, disabled?: boolean) => void)
    | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
    this.addEventListener("input", this.onInput);
    this.addEventListener("paste", this.onPaste);
    this.addEventListener("keydown", this.onKeydown);
  }

  /** True when the screen draws the wide composition (the LaptopShell route). */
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

  /** The cluster state the screen renders, or null before the first answer. */
  get dto(): ClusterStateDto | null {
    return this.#dto;
  }

  /** The failed first `cluster_state()` read, or null. */
  get readError(): ErrorDto | null {
    return this.#error;
  }

  /** The inline error of the last connect / disconnect / unpair / pairing action. */
  get actionError(): string {
    return this.#actionError;
  }

  /** The peer the `Enter the code` dialog is open for, or null. */
  get enterPeer(): ClusterPeerDto | null {
    return this.#enterCode;
  }

  /** The inline error line of the `Enter the code` dialog. */
  get enterError(): string {
    return this.#enterError;
  }

  /** True after the code was invalidated (five wrong attempts / cancelled). */
  get enterCancelled(): boolean {
    return this.#enterCancelled;
  }

  /** True while the refusal dialog (`Cannot join — …`) is open. */
  get refusalOpen(): boolean {
    return this.#refusal !== null;
  }

  /** Accept one `cluster_state()` answer (tests call it directly too). */
  applyState(dto: ClusterStateDto): void {
    this.#dto = dto;
    this.#error = null;
    this.requestRender();
  }

  /** Accept a failed first read: the error EmptyState with its Retry. */
  applyReadError(error: ErrorDto): void {
    if (this.#dto !== null) return;
    this.#error = error;
    this.requestRender();
  }

  protected render(): void {
    this.classList.add("sb-screen-cluster");
    const wide = this.#wide;
    this.setAttribute("data-layout", wide ? "wide" : "compact");
    const parts = this.ensureParts();
    this.applyLayout(parts);

    const phase = this.#error !== null ? "error" : this.#dto === null ? "loading" : "ready";
    this.setAttribute("data-phase", phase);

    parts.loading.hidden = phase !== "loading";
    parts.errorBlock.hidden = phase !== "error";
    parts.errorView.hidden = phase !== "error";
    // issue 493: the permission jump sits beside `Retry` only while the failure
    // names a missing permission; a listener or network failure keeps Retry
    // alone.
    parts.permissionJump.hidden = phase !== "error" || !isPermissionFailure(this.#error);
    if (phase === "error" && this.#error !== null) {
      parts.errorView.applyProps({
        title: t("screens.cluster.error.title"),
        body: this.#error.message,
        actionLabel: t("screens.cluster.error.retry"),
        actionName: CLUSTER_ACTIONS.retry
      });
    }
    const ready = phase === "ready";
    parts.sections.hidden = !ready;
    parts.block.hidden = !ready;
    parts.compactPair.hidden = wide || !ready;
    parts.actionError.hidden = this.#actionError === "";
    parts.actionError.textContent = this.#actionError;

    const dto = ready ? this.#dto : null;
    if (dto !== null) this.renderDto(parts, dto);

    this.renderDialogs(parts);

    const busy = this.#busy || dto?.pairing !== null && dto?.pairing !== undefined;
    if (wide) {
      this.setHeader?.(t("screens.cluster.title"), t("screens.cluster.subtitle"));
      this.setFooterAction?.(
        t("screens.cluster.actions.pairDevice"),
        CLUSTER_ACTIONS.startPairing,
        !ready || busy
      );
    }
  }

  /** Render the DTO-backed sections and lists. */
  private renderDto(parts: ClusterParts, dto: ClusterStateDto): void {
    parts.header.applyProps({
      title: t("screens.cluster.title"),
      subtitle: t("screens.cluster.subtitle"),
      back: true
    });
    parts.compactPair.applyProps({
      label: t("screens.cluster.actions.pairDevice"),
      action: CLUSTER_ACTIONS.startPairing,
      disabled: this.#busy || dto.pairing !== null
    });
    this.renderThis(parts, dto);
    this.renderNearby(parts, dto);
    this.renderPaired(parts, dto);
    this.renderRefused(parts, dto);

    // "Rendered only when non-empty": the REFUSED block is attached only
    // while the list has rows (the skill's optional-block rule).
    const blocks: HTMLElement[] = [parts.thisSection, parts.nearbySection, parts.pairedSection];
    if (dto.refused.length > 0) blocks.push(parts.refusedSection);
    blocks.push(parts.trustSection);
    parts.sections.replaceChildren(...blocks);
  }

  private renderThis(parts: ClusterParts, dto: ClusterStateDto): void {
    const dev = dto.thisDevice;
    const signature = [
      this.#wide ? "wide" : "compact",
      dev.id,
      dev.shortId,
      dev.name,
      dev.platform,
      dev.transport
    ].join("|");
    if (parts.thisList.getAttribute("data-signature") === signature) return;
    parts.thisList.setAttribute("data-signature", signature);
    const state = t("screens.cluster.words.thisDevice");
    const transport = transportWord(dev.transport);
    const id = shortIdText(dev.shortId);
    const item = this.buildRow({
      deviceId: "",
      kind: "this",
      wide: {
        name: dev.name,
        role: dev.platform,
        owns: transport,
        controls: id,
        fence: "",
        state
      },
      phone: {
        name: dev.name,
        meta: [dev.platform, transport, id].join(t("screens.cluster.words.join")),
        state
      },
      actions: []
    });
    parts.thisList.replaceChildren(item);
  }

  private renderNearby(parts: ClusterParts, dto: ClusterStateDto): void {
    const peers = dto.nearby;
    // issue 499: the scanning line stands in the slot of the empty note while
    // the core's always-on look runs (`discovery === "scanning"`, issue 509) and
    // no peer was found yet; found rows win. The two notes are set before the
    // list signature returns, so the 1 Hz poll draws a word change even when
    // the nearby list itself did not change.
    const scanning = dto.discovery === DISCOVERY_SCANNING && peers.length === 0;
    parts.nearbyScan.hidden = !scanning;
    parts.nearbyEmpty.hidden = peers.length > 0 || scanning;
    parts.nearbyList.hidden = peers.length === 0;
    const signature = [
      this.#wide ? "wide" : "compact",
      ...peers.map(
        (peer) =>
          `${peer.deviceId}|${peer.shortId}|${peer.name}|${peer.platform}|${peer.transport}|${
            peer.paired ? 1 : 0
          }|${peer.connected ? 1 : 0}|${peer.refusedReason ?? ""}`
      )
    ].join("\n");
    if (parts.nearbyList.getAttribute("data-signature") === signature) return;
    parts.nearbyList.setAttribute("data-signature", signature);
    parts.nearbyList.replaceChildren(...peers.map((peer) => this.createNearbyRow(peer)));
  }

  private createNearbyRow(peer: ClusterPeerDto): HTMLLIElement {
    const state = nearbyStateWord(peer);
    const action = nearbyAction(peer);
    const actions: RowActionSpec[] =
      action === "pair"
        ? [{ label: t("screens.cluster.actions.pair"), action: CLUSTER_ACTIONS.openPair }]
        : action === "connect"
          ? [{ label: t("screens.cluster.actions.connect"), action: CLUSTER_ACTIONS.connect }]
          : [];
    const transport = transportWord(peer.transport);
    const id = shortIdText(peer.shortId);
    return this.buildRow({
      deviceId: peer.deviceId,
      kind: "nearby",
      wide: {
        name: peer.name,
        role: peer.platform,
        owns: transport,
        controls: id,
        fence: peer.paired ? t("screens.cluster.words.paired") : "",
        state
      },
      phone: {
        name: peer.name,
        meta: [peer.platform, transport, id].join(t("screens.cluster.words.join")),
        state
      },
      actions
    });
  }

  private renderPaired(parts: ClusterParts, dto: ClusterStateDto): void {
    const peers = dto.paired;
    const signature = [
      this.#wide ? "wide" : "compact",
      ...peers.map(
        (peer) =>
          `${peer.deviceId}|${peer.name}|${peer.platform}|${peer.pairedAtMs}|${
            peer.keyPinned ? 1 : 0
          }|${peer.connected ? 1 : 0}|${peer.lastSeenAgeMs ?? ""}`
      )
    ].join("\n");
    if (parts.pairedList.getAttribute("data-signature") === signature) return;
    parts.pairedList.setAttribute("data-signature", signature);
    parts.pairedList.replaceChildren(...peers.map((peer) => this.createPairedRow(peer)));
  }

  private createPairedRow(peer: ClusterPairedPeerDto): HTMLLIElement {
    const reachable = isReachable(peer);
    const state = reachable
      ? t("screens.cluster.words.connected")
      : t("screens.cluster.words.notReachable");
    const meta = pairedMeta(peer);
    const actions: RowActionSpec[] = [
      reachable
        ? { label: t("screens.cluster.actions.disconnect"), action: CLUSTER_ACTIONS.disconnect }
        : { label: t("screens.cluster.actions.connect"), action: CLUSTER_ACTIONS.connect },
      { label: t("screens.cluster.actions.unpair"), action: CLUSTER_ACTIONS.unpair }
    ];
    return this.buildRow({
      deviceId: peer.deviceId,
      kind: "paired",
      wide: {
        name: peer.name,
        role: peer.platform,
        owns: meta,
        controls: "",
        fence: "",
        state
      },
      phone: {
        name: peer.name,
        meta: [peer.platform, meta].join(t("screens.cluster.words.join")),
        state
      },
      actions
    });
  }

  private renderRefused(parts: ClusterParts, dto: ClusterStateDto): void {
    const peers = dto.refused;
    const signature = [
      this.#wide ? "wide" : "compact",
      ...peers.map(
        (peer) => `${peer.deviceId}|${peer.name}|${peer.platform}|${peer.askedAtMs}|${peer.reason}`
      )
    ].join("\n");
    if (parts.refusedList.getAttribute("data-signature") === signature) return;
    parts.refusedList.setAttribute("data-signature", signature);
    parts.refusedList.replaceChildren(...peers.map((peer) => this.createRefusedRow(peer)));
  }

  private createRefusedRow(peer: {
    deviceId: string;
    name: string;
    platform: string;
    askedAtMs: number;
    reason: string;
  }): HTMLLIElement {
    const asked = `${t("screens.cluster.words.asked")} ${formatClockTime(peer.askedAtMs)}`;
    return this.buildRow({
      deviceId: peer.deviceId,
      kind: "refused",
      wide: {
        name: peer.name,
        role: peer.platform,
        owns: asked,
        controls: "",
        fence: "",
        state: peer.reason
      },
      phone: {
        name: peer.name,
        meta: [peer.platform, asked].join(t("screens.cluster.words.join")),
        state: peer.reason
      },
      actions: []
    });
  }

  private buildRow(spec: {
    deviceId: string;
    kind: string;
    wide: Record<string, string>;
    phone: Record<string, string>;
    actions: readonly RowActionSpec[];
  }): HTMLLIElement {
    const item = document.createElement("li");
    item.className = "sb-screen-cluster__row";
    item.setAttribute("data-kind", spec.kind);
    if (spec.deviceId !== "") item.setAttribute("data-device-id", spec.deviceId);
    // issue 513: the action buttons live in the row component's own action
    // slot (the trailing end of the row, beside the state word). A sibling bar
    // under the row wrapped onto a second line — the row was `flex: 1 1 100%`
    // in a wrapping flex container — so the action only appeared after a
    // device was found, as a new line.
    const row: ClusterRowWide | ClusterRowPhone = this.#wide
      ? (document.createElement("sb-cluster-row-wide") as ClusterRowWide)
      : (document.createElement("sb-cluster-row-phone") as ClusterRowPhone);
    if (this.#wide) row.applyProps(spec.wide);
    else row.applyProps(spec.phone);
    item.append(row);
    for (const entry of spec.actions) {
      const button = document.createElement("sb-button-secondary") as ButtonSecondary;
      button.classList.add("sb-screen-cluster__row-action");
      button.applyProps({ label: entry.label, action: entry.action });
      row.actionSlot.append(button);
    }
    return item;
  }

  /** Mount the compact or wide layout children and re-attach the open shells. */
  private applyLayout(parts: ClusterParts): void {
    const wide = this.#wide;
    if (this.#appliedWide === wide) return;
    this.#appliedWide = wide;
    if (wide) {
      parts.block.contentSlot.append(parts.sections);
      parts.body.replaceChildren(
        parts.block,
        parts.actionError,
        parts.loading,
        parts.errorBlock
      );
      this.replaceChildren(parts.body);
    } else {
      parts.body.replaceChildren(
        parts.sections,
        parts.compactPair,
        parts.actionError,
        parts.loading,
        parts.errorBlock
      );
      this.replaceChildren(parts.header, parts.body);
    }
  }

  private renderDialogs(parts: ClusterParts): void {
    const pairing = this.#dto?.pairing ?? null;
    const pairingOpen = pairing !== null;
    if (pairing !== null) {
      parts.pairingShell.applyProps({ dismissName: CLUSTER_ACTIONS.cancelPairing });
      parts.pairingForm.applyProps({
        title: t("screens.cluster.pairing.title"),
        body: t("screens.cluster.pairing.subtitle"),
        closable: true,
        closeName: CLUSTER_ACTIONS.cancelPairing,
        primaryLabel: "",
        primaryName: "",
        secondaryLabel: t("screens.cluster.actions.cancel"),
        secondaryName: CLUSTER_ACTIONS.cancelPairing
      });
      parts.pairingCode.textContent = formatPairingCode(pairing.code);
    }
    this.toggleShell(parts.pairingShell, pairingOpen);

    const peer = this.#enterCode;
    const enterOpen = peer !== null;
    if (peer !== null) {
      const code = this.codeDigits();
      parts.codeShell.applyProps({ dismissName: CLUSTER_ACTIONS.cancelPair });
      parts.codeForm.applyProps({
        title: t("screens.cluster.enterCode.title"),
        body: `${t("screens.cluster.enterCode.shownOn")} ${peer.name}${t(
          "screens.cluster.words.join"
        )}${peer.platform}`,
        closable: true,
        closeName: CLUSTER_ACTIONS.cancelPair,
        primaryLabel: t("screens.cluster.actions.pairConfirm"),
        primaryName: CLUSTER_ACTIONS.pair,
        primaryDisabled: code.length !== 6 || this.#enterBusy || this.#enterCancelled,
        secondaryLabel: t("screens.cluster.actions.cancel"),
        secondaryName: CLUSTER_ACTIONS.cancelPair
      });
      parts.codeError.hidden = this.#enterError === "";
      parts.codeError.textContent = this.#enterError;
      for (const input of parts.codeInputs) input.disabled = this.#enterBusy || this.#enterCancelled;
    }
    this.toggleShell(parts.codeShell, enterOpen);

    const refusal = this.#refusal;
    const refusalOpen = refusal !== null;
    if (refusal !== null) {
      parts.refusalShell.applyProps({ dismissName: CLUSTER_ACTIONS.closeRefusal });
      parts.refusalForm.applyProps({
        title: refusal.title,
        body: refusal.body,
        closable: false,
        primaryLabel: t("screens.cluster.actions.close"),
        primaryName: CLUSTER_ACTIONS.closeRefusal,
        secondaryLabel: "",
        secondaryName: ""
      });
      parts.refusalFooter.textContent = t("screens.cluster.refusal.footer");
    }
    this.toggleShell(parts.refusalShell, refusalOpen);
  }

  private toggleShell(shell: DialogShell, open: boolean): void {
    if (open) {
      if (shell.parentElement !== this) this.append(shell);
    } else if (shell.parentElement === this) {
      shell.remove();
    }
  }

  /** The six digits currently typed into the code cells. */
  private codeDigits(): string {
    const parts = this.ensureParts();
    return parts.codeInputs.map((input) => input.value.replace(/\D/g, "")).join("");
  }

  // ---- actions --------------------------------------------------------------

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    if (event.target === this && "route" in detail) return;
    const name = (detail as { name?: unknown }).name;
    switch (name) {
      case CLUSTER_ACTIONS.retry:
        this.retryRead();
        break;
      case CLUSTER_ACTIONS.openPermissions:
        // issue 493: the jump opens the permission rows of the Setup screen.
        // Route `setup` remembers `cluster` as its origin (`#setupOrigin`), so
        // its Back walks here again and the fresh mount re-reads
        // `cluster_state` — the UI-51 re-read after a grant.
        this.emit("sb-action", { name: CLUSTER_ACTIONS.openPermissions, route: "setup" });
        break;
      case CLUSTER_ACTIONS.startPairing:
        this.runAction(() => clusterStartPairing());
        break;
      case CLUSTER_ACTIONS.cancelPairing:
        this.runAction(() => clusterCancelPairing());
        break;
      case CLUSTER_ACTIONS.openPair: {
        const id = deviceIdFrom(event);
        if (id !== null) this.openEnterCode(id);
        break;
      }
      case CLUSTER_ACTIONS.pair:
        this.submitCode();
        break;
      case CLUSTER_ACTIONS.cancelPair:
        this.closeEnterCode();
        break;
      case CLUSTER_ACTIONS.connect: {
        const id = deviceIdFrom(event);
        if (id !== null) this.runAction(() => clusterConnect(id));
        break;
      }
      case CLUSTER_ACTIONS.disconnect: {
        const id = deviceIdFrom(event);
        if (id !== null) this.runAction(() => clusterDisconnect(id));
        break;
      }
      case CLUSTER_ACTIONS.unpair: {
        const id = deviceIdFrom(event);
        if (id !== null) this.runAction(() => clusterUnpair(id));
        break;
      }
      case CLUSTER_ACTIONS.closeRefusal:
        this.#refusal = null;
        this.requestRender();
        break;
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };

  private readonly onInput = (event: Event): void => {
    const target = event.target as HTMLInputElement;
    const parts = this.ensureParts();
    const index = parts.codeInputs.indexOf(target);
    if (index < 0) return;
    const digits = String(target.value).replace(/\D/g, "");
    if (digits.length > 1) {
      this.distributeDigits(index, digits);
    } else {
      target.value = digits;
      if (digits !== "" && index < parts.codeInputs.length - 1) {
        parts.codeInputs[index + 1]?.focus();
      }
    }
    this.requestRender();
  };

  private distributeDigits(start: number, digits: string): void {
    const inputs = this.ensureParts().codeInputs;
    for (let offset = 0; offset < digits.length; offset += 1) {
      const cell = inputs[start + offset];
      if (cell === undefined) break;
      cell.value = digits[offset] as string;
    }
    const next = Math.min(inputs.length - 1, start + digits.length);
    inputs[next]?.focus();
  }

  private readonly onPaste = (event: Event): void => {
    const target = event.target as HTMLInputElement;
    const index = this.ensureParts().codeInputs.indexOf(target);
    if (index < 0) return;
    const data = (event as ClipboardEvent).clipboardData?.getData("text") ?? "";
    const digits = String(data).replace(/\D/g, "");
    if (digits === "") return;
    event.preventDefault();
    this.distributeDigits(index, digits);
    this.requestRender();
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key === "Escape") {
      if (this.#enterCode !== null) {
        event.preventDefault();
        this.closeEnterCode();
      } else if (this.#refusal !== null) {
        event.preventDefault();
        this.#refusal = null;
        this.requestRender();
      } else if (this.#dto?.pairing !== null && this.#dto?.pairing !== undefined) {
        event.preventDefault();
        this.runAction(() => clusterCancelPairing());
      }
      return;
    }
    const target = event.target as HTMLInputElement;
    const inputs = this.ensureParts().codeInputs;
    const index = inputs.indexOf(target);
    if (index < 0) return;
    if (event.key === "Backspace" && target.value === "" && index > 0) {
      event.preventDefault();
      const previous = inputs[index - 1] as HTMLInputElement;
      previous.value = "";
      previous.focus();
      this.requestRender();
      return;
    }
    if (event.key === "ArrowLeft" && index > 0) {
      event.preventDefault();
      inputs[index - 1]?.focus();
      return;
    }
    if (event.key === "ArrowRight" && index < inputs.length - 1) {
      event.preventDefault();
      inputs[index + 1]?.focus();
      return;
    }
    if (event.key.length === 1 && /\D/.test(event.key)) event.preventDefault();
  };

  private retryRead(): void {
    this.#error = null;
    this.requestRender();
    // issue 499: `Retry` is a fresh look — it re-arms the always-on look at
    // once (issue 509).
    requestRefresh(this, clusterScan);
  }

  private runAction(run: () => Promise<ClusterStateDto>): void {
    if (this.#busy) return;
    this.#busy = true;
    this.#actionError = "";
    this.requestRender();
    run().then(
      (dto) => {
        this.#busy = false;
        if (!this.isConnected) return;
        this.#dto = dto;
        this.#error = null;
        this.requestRender();
        requestRefresh(this);
      },
      (error: unknown) => {
        this.#busy = false;
        if (!this.isConnected) return;
        this.#actionError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  private openEnterCode(deviceId: string): void {
    const dto = this.#dto;
    if (dto === null) return;
    const peer = dto.nearby.find((entry) => entry.deviceId === deviceId) ?? null;
    if (peer === null || nearbyAction(peer) !== "pair") return;
    this.#enterCode = peer;
    this.#enterError = "";
    this.#enterCancelled = false;
    this.#enterBusy = false;
    this.#enterToken += 1;
    for (const input of this.ensureParts().codeInputs) input.value = "";
    this.requestRender();
    this.ensureParts().codeInputs[0]?.focus();
  }

  private closeEnterCode(): void {
    if (this.#enterCode === null) return;
    this.#enterToken += 1;
    this.#enterCode = null;
    this.#enterError = "";
    this.#enterCancelled = false;
    this.#enterBusy = false;
    this.requestRender();
  }

  private submitCode(): void {
    const peer = this.#enterCode;
    if (peer === null || this.#enterBusy || this.#enterCancelled) return;
    const code = this.codeDigits();
    if (code.length !== 6) return;
    const token = ++this.#enterToken;
    this.#enterBusy = true;
    this.#enterError = "";
    this.requestRender();
    clusterPairWithCode(peer.deviceId, code).then(
      (dto) => {
        if (token !== this.#enterToken || !this.isConnected) return;
        this.#enterBusy = false;
        this.#enterCode = null;
        this.#enterError = "";
        this.#enterCancelled = false;
        this.#dto = dto;
        this.#error = null;
        this.requestRender();
        requestRefresh(this);
      },
      (error: unknown) => {
        if (token !== this.#enterToken || !this.isConnected) return;
        this.#enterBusy = false;
        const message = toErrorDto(error).message;
        const refusal = refusalForMessage(this.#dto, peer.name, message);
        if (refusal !== null) {
          this.#enterCode = null;
          this.#enterError = "";
          this.#enterCancelled = false;
          this.#refusal = refusal;
          this.requestRender();
          requestRefresh(this);
          return;
        }
        const lower = message.toLowerCase();
        if (lower.includes("cancel") || lower.includes("invalid")) {
          this.#enterCancelled = true;
          this.#enterError = t("screens.cluster.enterCode.cancelled");
        } else if (lower.includes("expire")) {
          this.#enterError = t("screens.cluster.enterCode.expired");
        } else {
          this.#enterError = message;
        }
        this.requestRender();
        requestRefresh(this);
      }
    );
  }

  // ---- parts ----------------------------------------------------------------

  private createSection(
    labelKey: StringKey,
    listClass: string
  ): { section: HTMLElement; list: HTMLUListElement } {
    const section = document.createElement("section");
    section.className = "sb-screen-cluster__section";
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.classList.add("sb-screen-cluster__label");
    label.applyProps({ label: t(labelKey) });
    const rule = document.createElement("div");
    rule.className = "sb-screen-cluster__rule";
    rule.setAttribute("aria-hidden", "true");
    const list = document.createElement("ul");
    list.className = listClass;
    section.append(label, rule, list);
    return { section, list };
  }

  private ensureParts(): ClusterParts {
    if (this.#parts !== null) return this.#parts;

    const header = document.createElement("sb-screen-header-phone") as ScreenHeaderPhone;
    header.classList.add("sb-screen-cluster__header");
    header.applyProps({
      title: t("screens.cluster.title"),
      subtitle: t("screens.cluster.subtitle"),
      back: true
    });

    const body = document.createElement("div");
    body.className = "sb-screen-cluster__body";

    const block = document.createElement("sb-cluster-block") as ClusterBlock;
    block.classList.add("sb-screen-cluster__block");

    const sections = document.createElement("div");
    sections.className = "sb-screen-cluster__sections";

    const loading = document.createElement("p");
    loading.className = "sb-screen-cluster__loading";
    loading.textContent = t("screens.cluster.loading");

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-cluster__error");
    errorView.hidden = true;

    // issue 493: the jump to the Setup screen's permission rows, beside the
    // EmptyState's `Retry`. A contract secondary button as a sibling — never a
    // child of the EmptyState, whose render() owns its children and has one
    // action slot (the shell error state's Error reports precedent) — shown
    // only while the read failed for want of a permission.
    const permissionJump = document.createElement("sb-button-secondary") as ButtonSecondary;
    permissionJump.classList.add("sb-screen-cluster__permissions");
    permissionJump.applyProps({
      label: t("screens.cluster.error.permissions"),
      action: CLUSTER_ACTIONS.openPermissions
    });
    permissionJump.hidden = true;

    const errorBlock = document.createElement("div");
    errorBlock.className = "sb-screen-cluster__error-block";
    errorBlock.hidden = true;
    errorBlock.append(errorView, permissionJump);

    const actionError = document.createElement("p");
    actionError.className = "sb-screen-cluster__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    const thisParts = this.createSection(
      "screens.cluster.sections.thisDevice",
      "sb-screen-cluster__list sb-screen-cluster__this-list"
    );
    const nearbyParts = this.createSection(
      "screens.cluster.sections.nearby",
      "sb-screen-cluster__list sb-screen-cluster__nearby-list"
    );
    // issue 512: both stay children of the NEARBY section after its list (the
    // slot of DSN-10's empty note), never an item of the list; Cluster.css
    // gives them the rows' padding-block so the line sits in the row rhythm.
    const nearbyEmpty = document.createElement("p");
    nearbyEmpty.className = "sb-screen-cluster__empty";
    nearbyEmpty.textContent = t("screens.cluster.emptyNearby");
    nearbyEmpty.hidden = true;
    // issue 499: the scanning line carries the shared busy ring and the word
    // `Scanning`; the word carries the state, the ring is the scan aid.
    const nearbyScan = document.createElement("p");
    nearbyScan.className = "sb-screen-cluster__scan";
    nearbyScan.hidden = true;
    const nearbyScanWord = document.createElement("span");
    nearbyScanWord.textContent = t("screens.cluster.scanning");
    nearbyScan.append(createSpinner(), nearbyScanWord);
    nearbyParts.section.append(nearbyEmpty, nearbyScan);
    const pairedParts = this.createSection(
      "screens.cluster.sections.paired",
      "sb-screen-cluster__list sb-screen-cluster__paired-list"
    );
    const refusedParts = this.createSection(
      "screens.cluster.sections.refused",
      "sb-screen-cluster__list sb-screen-cluster__refused-list"
    );
    const trustParts = this.createSection(
      "screens.cluster.sections.trust",
      "sb-screen-cluster__trust"
    );
    trustParts.list.replaceChildren(
      ...TRUST_KEYS.map((key) => {
        const item = document.createElement("li");
        item.className = "sb-screen-cluster__trust-line";
        item.textContent = t(key);
        return item;
      })
    );

    const compactPair = document.createElement("sb-button-primary") as ButtonPrimary;
    compactPair.classList.add("sb-screen-cluster__pair");
    compactPair.applyProps({
      label: t("screens.cluster.actions.pairDevice"),
      action: CLUSTER_ACTIONS.startPairing
    });

    // ---- admitting side: the six-digit code ------------------------------
    const pairingShell = document.createElement("sb-dialog-shell") as DialogShell;
    pairingShell.classList.add(
      "sb-screen-cluster__dialog-shell",
      "sb-screen-cluster__pairing-shell"
    );
    const pairingForm = document.createElement("sb-dialog-form") as DialogForm;
    pairingForm.classList.add("sb-screen-cluster__dialog-form");
    pairingShell.cardSlot.append(pairingForm);
    const pairingBody = document.createElement("div");
    pairingBody.className = "sb-screen-cluster__dialog-body";
    const pairingCode = document.createElement("p");
    pairingCode.className = "sb-screen-cluster__pairing-code";
    const pairingCaption = document.createElement("p");
    pairingCaption.className = "sb-screen-cluster__hint";
    pairingCaption.textContent = t("screens.cluster.pairing.caption");
    const pairingTrust = document.createElement("p");
    pairingTrust.className = "sb-screen-cluster__hint";
    pairingTrust.textContent = t("screens.cluster.pairing.trustLine");
    pairingBody.append(pairingCode, pairingCaption, pairingTrust);
    pairingForm.bodySlot.append(pairingBody);

    // ---- joining side: enter the code ------------------------------------
    const codeShell = document.createElement("sb-dialog-shell") as DialogShell;
    codeShell.classList.add("sb-screen-cluster__dialog-shell", "sb-screen-cluster__code-shell");
    const codeForm = document.createElement("sb-dialog-form") as DialogForm;
    codeForm.classList.add("sb-screen-cluster__dialog-form");
    codeShell.cardSlot.append(codeForm);
    const codeBody = document.createElement("div");
    codeBody.className = "sb-screen-cluster__dialog-body";
    const codeCells = document.createElement("div");
    codeCells.className = "sb-screen-cluster__code-cells";
    const codeInputs: HTMLInputElement[] = [];
    for (let index = 0; index < 6; index += 1) {
      const input = document.createElement("input");
      input.className = "sb-screen-cluster__code-cell";
      input.type = "text";
      input.inputMode = "numeric";
      input.maxLength = 1;
      input.autocomplete = "off";
      input.setAttribute("aria-label", `${t("screens.cluster.enterCode.digitLabel")} ${index + 1}`);
      codeInputs.push(input);
      codeCells.append(input);
    }
    const codeAsk = document.createElement("p");
    codeAsk.className = "sb-screen-cluster__hint";
    codeAsk.textContent = t("screens.cluster.enterCode.ask");
    const codeAttempts = document.createElement("p");
    codeAttempts.className = "sb-screen-cluster__hint";
    codeAttempts.textContent = t("screens.cluster.enterCode.attempts");
    const codePin = document.createElement("p");
    codePin.className = "sb-screen-cluster__hint";
    codePin.textContent = t("screens.cluster.enterCode.pin");
    const codeError = document.createElement("p");
    codeError.className = "sb-screen-cluster__dialog-error";
    codeError.setAttribute("role", "alert");
    codeError.hidden = true;
    codeBody.append(codeCells, codeAsk, codeAttempts, codePin, codeError);
    codeForm.bodySlot.append(codeBody);

    // ---- incompatible peer refusal ---------------------------------------
    const refusalShell = document.createElement("sb-dialog-shell") as DialogShell;
    refusalShell.classList.add(
      "sb-screen-cluster__dialog-shell",
      "sb-screen-cluster__refusal-shell"
    );
    const refusalForm = document.createElement("sb-dialog-form") as DialogForm;
    refusalForm.classList.add("sb-screen-cluster__dialog-form");
    refusalShell.cardSlot.append(refusalForm);
    const refusalBody = document.createElement("div");
    refusalBody.className = "sb-screen-cluster__dialog-body";
    const refusalFooter = document.createElement("p");
    refusalFooter.className = "sb-screen-cluster__refusal-footer";
    refusalBody.append(refusalFooter);
    refusalForm.bodySlot.append(refusalBody);

    this.#parts = {
      header,
      body,
      block,
      sections,
      loading,
      errorBlock,
      errorView,
      permissionJump,
      actionError,
      thisSection: thisParts.section,
      thisList: thisParts.list,
      nearbySection: nearbyParts.section,
      nearbyList: nearbyParts.list,
      nearbyEmpty,
      nearbyScan,
      pairedSection: pairedParts.section,
      pairedList: pairedParts.list,
      refusedSection: refusedParts.section,
      refusedList: refusedParts.list,
      trustSection: trustParts.section,
      trustList: trustParts.list as HTMLUListElement,
      compactPair,
      pairingShell,
      pairingForm,
      pairingCode,
      codeShell,
      codeForm,
      codeBody,
      codeCells,
      codeInputs,
      codeError,
      refusalShell,
      refusalForm,
      refusalBody,
      refusalFooter
    };
    return this.#parts;
  }
}

if (!customElements.get("sb-screen-cluster")) {
  customElements.define("sb-screen-cluster", ScreenCluster);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenCluster | null = null;
let pollToken = 0;
let pollTimer: ReturnType<typeof setInterval> | null = null;

function stopPoll(): void {
  if (pollTimer !== null) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
  pollToken += 1;
}

function pollTick(
  screen: ScreenCluster,
  token: number,
  read: () => Promise<ClusterStateDto> = clusterState
): void {
  if (screen.pollInFlight) return;
  screen.pollInFlight = true;
  read().then(
    (dto) => {
      screen.pollInFlight = false;
      if (active !== screen || token !== pollToken) return;
      screen.applyState(dto);
    },
    (error: unknown) => {
      screen.pollInFlight = false;
      if (active !== screen || token !== pollToken) return;
      screen.applyReadError(toErrorDto(error));
    }
  );
}

/**
 * Re-read right after an action (one request at a time; the 1 Hz poll backs it
 * up). The poll read is `cluster_state`; a fresh look (`Retry`) passes
 * `cluster_scan` (issue 499).
 */
function requestRefresh(
  screen: ScreenCluster,
  read: () => Promise<ClusterStateDto> = clusterState
): void {
  if (active !== screen) return;
  pollTick(screen, pollToken, read);
}

/**
 * Mount the cluster screen: `cluster_scan()` as the first read (it re-arms the
 * core's always-on discovery look at once — issue 499, issue 509) and the
 * 1 Hz `cluster_state()` poll behind it (which renews the look on the core's
 * 5-s interval).
 */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  stopPoll();
  const wide = ctx.wide === true;
  const screen = document.createElement("sb-screen-cluster") as ScreenCluster;
  screen.className = "sb-screen sb-screen-cluster";
  screen.setAttribute("data-route", ctx.route);
  screen.setHeader = wide ? ctx.setHeader ?? null : null;
  screen.setFooterAction = wide ? ctx.setFooterAction ?? null : null;
  screen.wide = wide;
  active = screen;
  root.replaceChildren(screen);
  const token = pollToken;
  pollTick(screen, token, clusterScan);
  pollTimer = setInterval(() => pollTick(screen, token), CLUSTER_POLL_MS);
}

/** The cluster screen is DTO-driven through its own poll; no shell DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own cluster_state() answers.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  stopPoll();
  active.setHeader = null;
  active.setFooterAction?.("", "", false);
  active.setFooterAction = null;
  active.remove();
  active = null;
}
