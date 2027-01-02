// <sb-screen-cluster> — the Cluster device-management surface (Cluster-Sync-MVP
// UI card; CLU-01, CLU-02, CLU-22, PLT-07, PLT-08, PLT-13, NFR-57, NFR-63;
// DSN-10 `Cluster — laptop` / `Cluster — phone`, DSN-13 `Pair a device`,
// `Enter the code`, `Trusted devices`, `Incompatible peer`; plan §4).
//
// One screen for both compositions (plan §4.3/§4.6): the wide laptop block
// sits inside the LaptopShell (1152 content column, `<sb-cluster-block>` with
// the six-column `ClusterRowWide` rows and the `Pair a device` primary in the
// shell footer); compact/medium renders the same sections with
// `ScreenHeaderPhone` (`Cluster` / `on local network · no server, no internet`),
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
// `cluster_state()` at 100 ms (`CLUSTER_POLL_MS = 100`), one request at a time;
// its first read on mount and its `Retry` call `cluster_scan()`, which re-arms
// the look at once (the poll renews it on the core's 5-s interval); a late
// answer after unmount or a
// fresh mount is dropped through the module token and `isConnected`. Every
// action re-reads the state (`requestRefresh`).
//
// Pairing (issue 515): the admitting side opens a dialog with the six-digit
// code from `pairing { code, validForMs, rollsInMs }` shown as `418 907`
// (34/600 master at the 32 px metric step, 6 px tracking, centred), `rolls
// every 30 s · valid 120 s`, `Pairing grants trust · unpair revokes it` and
// `Cancel` (`cluster_cancel_pairing`). The joining side opens `Enter the code`
// from a NEARBY row: `shown on <Name> · <platform>`, six code cells, the three
// help lines and `Cancel` / `Pair` (`cluster_pair_with_code { deviceId, code }`).
// Both sides read the result from `ClusterStateDto.pairingOutcome` (never from
// an error text): the joining dialog keeps its DSN-13 line for `wrong code`
// with the remaining attempts, `expired`, `cancelled` (the code is invalidated)
// and `failed` / `refused`, and an incompatible data or protocol version opens
// the DSN-13 refusal dialog (`Cannot join — data version`, `Nothing was
// written · your store stays usable`, one `Close`). While the code is sent the
// primary reads `Pairing…` beside the shared busy ring (`ui/src/lib/spinner.*`,
// resting picture under reduced motion — style-guide §11 rule 4). The admitting
// dialog reads the same outcome under its code: the remaining attempts while
// the session runs, the cancel/refusal reason once it ended — the dialog stays
// open on that reason. Action failures sit where the control is: a row action's
// message under its row, a `Pair a device` failure in the refusal dialog, a
// cancel failure inside the code dialog — never a paragraph at the page foot.
// No QR in the MVP (plan §4.6 deviation 3).
//
// `Unpair` sits on the PAIRED DEVICES row without a confirmation dialog
// (DSN-13: unpair revokes trust, the other device keeps its copy).
//
// CLU-02 (issue 544, F3/F5): every row has a way out. A refused-only row
// offers `Forget` through the same `cluster_unpair` command (and `Pair…` when
// the peer is in NEARBY, so the state is never a dead row); a refusal beside a
// pairing stays a note in the paired row's meta (`refused — <reason> · asked
// <time>`) and never demotes the pairing or removes its `Unpair`. A NEARBY row
// of a refused-only peer offers `Pair…` again. `asked <time>` is meta beside
// the reason word (or the pairing state for a paired row).

import "./Cluster.css";
import "../lib/tableSurface.css";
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
  clusterPairWithCode,
  clusterScan,
  clusterStartPairing,
  clusterState,
  clusterUnpair,
  toErrorDto,
  type ClusterPairedPeerDto,
  type ClusterPairingOutcomeDto,
  type ClusterPeerDto,
  type ClusterRefusedPeerDto,
  type ClusterSessionDto,
  type ClusterSessionLeaseDto,
  type ClusterSessionQuorumDto,
  type ClusterStateDto,
  type ErrorDto
} from "../ipc";
import { createLinkBars, deviceLinkLabel, linkBarsLevel, scoreLinkLabel } from "../lib/linkBars";
import { SbElement, removeAttributeIfPresent, setAttributeIfChanged, setHiddenIfChanged, setTextIfChanged } from "../lib/element";
import { ErrorDialog } from "../lib/errorDialog";
import { formatClockTime } from "../lib/format";
import { createSpinner } from "../lib/spinner";
import { writeNameCell } from "../lib/nameCell";
import { formatHistoryWideDate } from "./History";
import type { ScreenContext } from "./screen";

/** Poll cadence of the cluster state (100 ms, issue 692: p95 <= 200 ms control path). */
export const CLUSTER_POLL_MS = 100;

/**
 * The `discovery` word of the core while the always-on look runs (issue 499,
 * issue 509; `ClusterDiscoveryState::Scanning`). The UI never computes the
 * look or its interval — it reads the word from `ClusterStateDto.discovery`
 * (ADR-0006).
 */
export const DISCOVERY_SCANNING = "scanning";

/**
 * Issue 633: the connection of a paired row is the three-bar link indicator
 * drawn from `ClusterPairedPeerDto.linkLevel` (0…3, debounced in the core:
 * 5 s silence for lost, two consecutive 2 s recomputes for a down step). The
 * screen keeps no timer and no arithmetic — the DTO is the one source, and the
 * raw `connected` flag never reaches the render (a flapping flag cannot repaint
 * the row).
 */
export function pairedLinkLevel(peer: ClusterPairedPeerDto): number {
  return linkBarsLevel(peer.linkLevel);
}

/** The sb-action names the cluster screen handles. */
export const CLUSTER_ACTIONS = {
  retry: "clusterRetry",
  startPairing: "clusterStartPairing",
  cancelPairing: "clusterCancelPairing",
  openPair: "clusterOpenPair",
  pair: "clusterPair",
  cancelPair: "clusterCancelPair",
  unpair: "clusterUnpair",
  closeRefusal: "clusterCloseRefusal",
  closePairing: "clusterClosePairing",
  closeFailure: "clusterCloseFailure",
  /** issue 808: the unreachable failure's bypass — show a code on this device. */
  switchSides: "clusterSwitchSides",
  openPermissions: "clusterOpenPermissions"
} as const;

/** `418907` -> `418 907` (the DSN-13 code look; the DTO carries raw digits). */
export function formatPairingCode(code: string): string {
  const digits = String(code ?? "").replace(/\D/g, "");
  if (digits.length <= 3) return digits;
  return `${digits.slice(0, 3)} ${digits.slice(3)}`;
}

// ---- session block (CS-12; CLU-03, CLU-06, CLU-07, CLU-12, CLU-15, CLU-19) --

const SESSION_ROLE_KEYS: Readonly<Record<string, StringKey>> = {
  main: "screens.cluster.roles.main",
  mirrored: "screens.cluster.roles.mirrored",
  joining: "screens.cluster.roles.joining",
  lost: "screens.cluster.roles.lost",
  displayOnly: "screens.cluster.roles.displayOnly"
};

/** The role word of a member row or of this device (`main` -> `Main`). */
export function roleWord(role: string): string {
  const key = SESSION_ROLE_KEYS[role];
  return key === undefined ? role : t(key);
}

/**
 * Issue 668 (design comment §3.1): the big cluster status head reads ONE
 * core-owned field, `ClusterStateDto.clusterStatus` — never the raw aggregate
 * `clusterState` (which stays for the Diagnostics cluster log and flips at
 * 1 Hz). Every word maps to its existing copy key; an unknown word prints
 * as-is; `null`/empty is `""` (no head — defensive branch).
 */
const CLUSTER_STATUS_KEYS: Readonly<Record<string, StringKey>> = {
  "no session": "screens.cluster.status.noSession",
  joining: "screens.cluster.status.joining",
  reconnecting: "screens.cluster.session.reconnecting",
  "no quorum": "screens.cluster.session.quorum.noQuorum",
  synced: "screens.cluster.states.synced",
  syncing: "screens.cluster.states.syncing",
  degraded: "screens.cluster.states.degraded",
  error: "screens.cluster.states.error"
};

/** The resting head word (`ClusterStateDto.clusterStatus === "no session"`). */
export const CLUSTER_STATUS_NO_SESSION = "no session";

/** The settled fault word: it outranks an open notice in the band (issue 763). */
export const CLUSTER_STATUS_ERROR = "error";

/** The two head marks: the dot states and the shared busy ring (§3.2). */
const CLUSTER_STATUS_SPINNERS: readonly string[] = ["joining", "syncing"];

export type ClusterStatusMark = "dot" | "spinner";

/** The head word (`ClusterStateDto.clusterStatus` -> copy, unknown as-is). */
export function clusterStatusWord(status: string | null | undefined): string {
  const word = String(status ?? "").trim();
  if (word === "") return "";
  const key = CLUSTER_STATUS_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The head mark kind: the shared ring for `joining` and `syncing`, else dot. */
export function clusterStatusMark(status: string | null | undefined): ClusterStatusMark {
  return CLUSTER_STATUS_SPINNERS.includes(String(status ?? "").trim()) ? "spinner" : "dot";
}

/** The cluster status head's colour tone (§3.2); the dot reads it, the word never does. */
export type ClusterStatusTone = "success" | "warning" | "danger" | "neutral";

const CLUSTER_STATUS_TONES: Readonly<Record<string, ClusterStatusTone>> = {
  synced: "success",
  "no quorum": "warning",
  reconnecting: "warning",
  degraded: "warning",
  error: "danger"
};

/** The tone of `clusterStatus`; unknown words, `no session` and empty are neutral. */
export function clusterStatusTone(status: string | null | undefined): ClusterStatusTone {
  return CLUSTER_STATUS_TONES[String(status ?? "").trim()] ?? "neutral";
}

const CAPABILITY_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.cluster.session.capability.control",
  read: "screens.cluster.session.capability.read"
};

/** The capability word of a lease row (`control` | `read`, CLU-15). */
export function capabilityWord(capability: string): string {
  const key = CAPABILITY_KEYS[capability];
  return key === undefined ? capability : t(key);
}

const LEASE_STATE_KEYS: Readonly<Record<string, StringKey>> = {
  permit: "screens.cluster.session.lease.state.permit",
  lost: "screens.cluster.session.lease.state.lost",
  halted: "screens.cluster.session.lease.state.halted",
  stale: "screens.cluster.session.lease.state.stale"
};

/**
 * The lease row's state word. `lost` carries CLU-18's `re-claim` as a word —
 * the cluster re-claims the peripheral itself (Q16 = c, Q65 = a: no user
 * action, no command in the registry), so it is never a button.
 */
export function leaseStateWord(state: string): string {
  const key = LEASE_STATE_KEYS[state];
  const word = key === undefined ? state : t(key);
  if (state !== "lost") return word;
  return `${word}${t("screens.cluster.words.join")}${t("screens.cluster.session.lease.reclaim")}`;
}

/** The remaining permit validity the DTO carries (`2.1 s left`). */
export function permitTtlText(expiresInMs: number): string {
  const remaining = Number.isFinite(expiresInMs) ? Math.max(0, expiresInMs) : 0;
  return `${(remaining / 1000).toFixed(1)} ${t("screens.cluster.session.ttlLeft")}`;
}

/** The `Quorum 2 of 3` chip; the N = 2 pair rule appends ` · pair` (CLU-06). */
export function quorumChipText(quorum: ClusterSessionQuorumDto): string {
  const join = t("screens.cluster.words.join");
  const base = [
    t("screens.cluster.session.quorum.lead"),
    String(quorum.quorum),
    t("screens.cluster.session.quorum.of"),
    String(quorum.members)
  ].join(" ");
  return quorum.pair ? `${base}${join}${t("screens.cluster.session.quorum.pair")}` : base;
}

/** The words of the cluster status head, shared by every surface that prints it (issue 696). */
export interface ClusterHeadWords {
  /** Trimmed raw `clusterStatus`; `""` = nothing to draw. */
  readonly status: string;
  /** `clusterStatusWord(status)`. */
  readonly word: string;
  /** The `noSessionLine` caption for `no session`, else `""`. */
  readonly caption: string;
  /** `roleWord(session.role)` when a session runs (not for `no session`), else `""`. */
  readonly role: string;
  /** `quorumChipText(session.quorum)` when a session runs (not for `no session`), else `""`. */
  readonly chip: string;
  /** `session.quorum.held` while a chip is shown, else `true`. */
  readonly held: boolean;
}

/**
 * The one status-head rule (issue 668, issue 696): the Cluster screen head and
 * the pre-ride check line both read this so the wording cannot drift.
 */
export function clusterHeadWords(
  dto: Pick<ClusterStateDto, "clusterStatus" | "session"> | null | undefined
): ClusterHeadWords {
  const status = String(dto?.clusterStatus ?? "").trim();
  if (status === "") {
    return { status: "", word: "", caption: "", role: "", chip: "", held: true };
  }
  const word = clusterStatusWord(status);
  const noSession = status === CLUSTER_STATUS_NO_SESSION;
  const session = dto?.session ?? null;
  const caption = noSession ? t("screens.cluster.status.noSessionLine") : "";
  if (noSession || session === null) {
    return { status, word, caption, role: "", chip: "", held: true };
  }
  const chip = quorumChipText(session.quorum);
  return {
    status,
    word,
    caption,
    role: roleWord(session.role),
    chip,
    held: session.quorum.held
  };
}

const NOTICE_KEYS: Readonly<Record<string, StringKey>> = {
  role_change: "screens.cluster.session.notice.role_change",
  link_step: "screens.cluster.session.notice.link_step",
  quorum_loss: "screens.cluster.session.notice.quorum_loss",
  quorum_restored: "screens.cluster.session.notice.quorum_restored",
  controller_change: "screens.cluster.session.notice.controller_change",
  peripheral_lost: "screens.cluster.session.notice.peripheral_lost",
  claim_conflict: "screens.cluster.session.notice.claim_conflict",
  no_eligible_main: "screens.cluster.session.notice.no_eligible_main",
  pairing_request: "screens.cluster.session.notice.pairing_request",
  record_only: "screens.cluster.session.notice.record_only"
};

/** The one-line copy of a notice kind (CLU-12); an unknown kind prints as-is. */
export function noticeText(kind: string): string {
  const key = NOTICE_KEYS[kind];
  return key === undefined ? kind : t(key);
}

/** Issue 697: the band's resting line — clusterStatus word -> copy, unknown as-is. */
const RESTING_KEYS: Readonly<Record<string, StringKey>> = {
  synced: "screens.cluster.session.resting.synced",
  syncing: "screens.cluster.session.resting.syncing",
  joining: "screens.cluster.session.resting.joining",
  "no quorum": "screens.cluster.session.resting.noQuorum",
  reconnecting: "screens.cluster.session.resting.reconnecting",
  degraded: "screens.cluster.session.resting.degraded",
  error: "screens.cluster.session.resting.error"
};

/** The band's resting status sentence for a settled clusterStatus word. */
export function restingText(status: string): string {
  const key = RESTING_KEYS[status];
  return key === undefined ? status : t(key);
}

const DEVICE_KIND_KEYS: Readonly<Record<string, StringKey>> = {
  trainer: "screens.preRideCheck.deviceRole.control",
  control: "screens.preRideCheck.deviceRole.control",
  power: "screens.preRideCheck.deviceRole.power",
  cadence: "screens.preRideCheck.deviceRole.cadence",
  heart_rate: "screens.preRideCheck.deviceRole.heartRate",
  heartRate: "screens.preRideCheck.deviceRole.heartRate",
  speed: "screens.preRideCheck.deviceRole.speed"
};

/** The peripheral kind word (`trainer` -> `Trainer`; the ride's device chips read it too, CS-13). */
export function deviceKindWord(kind: string): string {
  const key = DEVICE_KIND_KEYS[kind];
  return key === undefined ? kind : t(key);
}

/** The list signature of one lease row (rebuild only when a field changed). */
export function leaseSignature(lease: ClusterSessionLeaseDto): string {
  const permit = lease.activePermit;
  const permitKey =
    permit === null ? "" : `${permit.holderDeviceId}|${permit.fence}|${permit.expiresInMs}`;
  return [
    lease.peripheralId,
    lease.name,
    lease.ownerDeviceId,
    lease.ownerDeviceName,
    lease.capability,
    lease.score,
    permitKey,
    lease.state,
    lease.viaDeviceName ?? "",
    lease.receivedAgeMs ?? ""
  ].join("|");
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

/** `id 8f3c` — the short device id of CLU-01, rendered only on a name collision (issue 638). */
export function shortIdText(shortId: string): string {
  return `${t("screens.cluster.words.id")} ${shortId}`;
}

/** `paired 27 Dec 2026` — the PAIRED cell of a paired row (the `key pinned` suffix is gone, issue 632). */
export function pairedMeta(peer: ClusterPairedPeerDto): string {
  const date = formatHistoryWideDate(peer.pairedAtMs);
  return date === ""
    ? t("screens.cluster.words.paired")
    : `${t("screens.cluster.words.paired")} ${date}`;
}

/** The refused entries without a paired row: the rows of the REFUSED section (CLU-02, issue 544). */
export function refusedOnlyPeers(dto: ClusterStateDto): ClusterRefusedPeerDto[] {
  const pairedIds = new Set(dto.paired.map((peer) => peer.deviceId));
  return dto.refused.filter((peer) => !pairedIds.has(peer.deviceId));
}

/** The latest refusal note carried beside a paired row, or null (CLU-02, issue 544). */
export function refusalNoteFor(
  dto: ClusterStateDto,
  deviceId: string
): ClusterRefusedPeerDto | null {
  let note: ClusterRefusedPeerDto | null = null;
  for (const peer of dto.refused) {
    if (peer.deviceId !== deviceId) continue;
    if (note === null || peer.askedAtMs > note.askedAtMs) note = peer;
  }
  return note;
}

/** `refused 03:53 · not in the trust list` — the PAIRED cell of a refusal (CLU-02, issue 632). */
export function refusalNoteText(peer: ClusterRefusedPeerDto): string {
  const clock = formatClockTime(peer.askedAtMs);
  const word = t("screens.cluster.words.refused");
  const reason = String(peer.reason ?? "").trim();
  if (clock === "") return reason === "" ? word : `${word} — ${reason}`;
  const head = `${word} ${clock}`;
  return reason === "" ? head : `${head}${t("screens.cluster.words.join")}${reason}`;
}

// ---- the two device lists (issue 668, design comment §4) -------------------

export type ClusterDeviceKind = "this" | "member" | "paired" | "nearby" | "refused";

/** One row of a device list — the facts the cells carry (no state word). */
export interface ClusterDeviceRow {
  kind: ClusterDeviceKind;
  deviceId: string;
  name: string;
  platform: string;
  shortId: string;
  /** The ROLE cell of the members list (empty in `Not in the cluster`). */
  role: string;
  /**
   * The CONNECTION cell's level, 0…3 on a paired row and null on every other
   * row (issue 633: `—` on this-device, nearby-only and refused-only rows; a
   * member row reads its paired peer's `linkLevel`, issue 668).
   */
  linkLevel: number | null;
  /** The wide PAIRED cell of `Not in the cluster` (`paired …` / `not paired` / `refused …`). */
  paired: string;
  /** A refusal note beside a pairing (`refused 03:53 · <reason>`), else "". */
  note: string;
  /** The compact meta line (`this device` / the PAIRED cell text / the role word). */
  meta: string;
  canPair: boolean;
  canUnpair: boolean;
  canForget: boolean;
}

/** One row of the read-only `Remembered` section (issue 668 §4.3). */
export interface ClusterRememberedRow {
  deviceId: string;
  name: string;
  meta: string;
}

/** `Pixel 8 · phone` — the DEVICE cell's name line; the platform word stays (issue 637). */
export function deviceLineText(name: string, platform: string): string {
  const trimmedPlatform = String(platform ?? "").trim();
  return trimmedPlatform === "" ? name : `${name}${t("screens.cluster.words.join")}${trimmedPlatform}`;
}

/**
 * The `Cluster members` list (issue 668 §2/§4.1): one row per entry of the
 * replicated session membership table (`session.members[]`), DTO order. The
 * own row carries the `this device` meta, no bars and no action; any other
 * member reads its link bars from the paired peer with the same `deviceId`
 * and offers `Unpair` when it is in `dto.paired`. A member with a lost
 * heartbeat keeps its row — the table holds it until it leaves cleanly.
 */
export function clusterMemberRows(dto: ClusterStateDto): ClusterDeviceRow[] {
  const session = dto.session ?? null;
  if (session === null) return [];
  const join = t("screens.cluster.words.join");
  const nearbyById = new Map(dto.nearby.map((peer) => [peer.deviceId, peer]));
  const pairedById = new Map(dto.paired.map((peer) => [peer.deviceId, peer]));
  const thisDevice = t("screens.cluster.words.thisDevice");
  return session.members.map((member) => {
    const self = member.deviceId === dto.thisDevice.id;
    const role = roleWord(member.role);
    const paired = self ? undefined : pairedById.get(member.deviceId);
    const note = self ? null : refusalNoteFor(dto, member.deviceId);
    const noteText = note === null ? "" : refusalNoteText(note);
    const base = self ? `${thisDevice}${join}${role}` : role;
    return {
      kind: self ? "this" : "member",
      deviceId: member.deviceId,
      name: member.name,
      platform: member.platform,
      shortId: self ? dto.thisDevice.shortId : nearbyById.get(member.deviceId)?.shortId ?? "",
      role,
      linkLevel: paired === undefined ? null : pairedLinkLevel(paired),
      paired: "",
      // §5: a refusal beside a pairing stays a note in that device's row meta.
      note: noteText,
      meta: [base, noteText].filter((part) => part !== "").join(join),
      canPair: false,
      canUnpair: paired !== undefined,
      canForget: false
    };
  });
}

/**
 * The `Not in the cluster` list (issue 668 §2/§4.2): this device when its row
 * is not in the membership table -> paired non-members (DTO order) -> nearby
 * -> refused-only. A member is never repeated here, a paired peer that is
 * also in `nearby` stays one row, and a refused-only peer that is in `nearby`
 * offers `Pair…` beside `Forget`.
 */
export function clusterNotInClusterRows(dto: ClusterStateDto): ClusterDeviceRow[] {
  const none = t("screens.cluster.words.none");
  const join = t("screens.cluster.words.join");
  const session = dto.session ?? null;
  const memberIds = new Set((session?.members ?? []).map((member) => member.deviceId));
  const nearbyById = new Map(dto.nearby.map((peer) => [peer.deviceId, peer]));
  const pairedIds = new Set(dto.paired.map((peer) => peer.deviceId));
  const rows: ClusterDeviceRow[] = [];
  if (!memberIds.has(dto.thisDevice.id)) {
    rows.push({
      kind: "this",
      deviceId: dto.thisDevice.id,
      name: dto.thisDevice.name,
      platform: dto.thisDevice.platform,
      shortId: dto.thisDevice.shortId,
      role: "",
      linkLevel: null,
      paired: none,
      note: "",
      meta: t("screens.cluster.words.thisDevice"),
      canPair: false,
      canUnpair: false,
      canForget: false
    });
  }
  for (const peer of dto.paired) {
    if (memberIds.has(peer.deviceId)) continue;
    const base = pairedMeta(peer);
    const note = refusalNoteFor(dto, peer.deviceId);
    const text = note === null ? base : `${base}${join}${refusalNoteText(note)}`;
    rows.push({
      kind: "paired",
      deviceId: peer.deviceId,
      name: peer.name,
      platform: peer.platform,
      shortId: nearbyById.get(peer.deviceId)?.shortId ?? "",
      role: "",
      linkLevel: pairedLinkLevel(peer),
      paired: text,
      note: "",
      meta: text,
      canPair: false,
      canUnpair: true,
      canForget: false
    });
  }
  const refusedOnly = refusedOnlyPeers(dto).filter((peer) => !memberIds.has(peer.deviceId));
  const refusedIds = new Set(refusedOnly.map((peer) => peer.deviceId));
  const notPaired = t("screens.cluster.words.notPaired");
  for (const peer of dto.nearby) {
    if (memberIds.has(peer.deviceId) || pairedIds.has(peer.deviceId) || refusedIds.has(peer.deviceId)) {
      continue;
    }
    rows.push({
      kind: "nearby",
      deviceId: peer.deviceId,
      name: peer.name,
      platform: peer.platform,
      shortId: peer.shortId,
      role: "",
      linkLevel: null,
      paired: notPaired,
      note: "",
      meta: notPaired,
      canPair: true,
      canUnpair: false,
      canForget: false
    });
  }
  for (const peer of refusedOnly) {
    const text = refusalNoteText(peer);
    rows.push({
      kind: "refused",
      deviceId: peer.deviceId,
      name: peer.name,
      platform: peer.platform,
      shortId: nearbyById.get(peer.deviceId)?.shortId ?? "",
      role: "",
      linkLevel: null,
      paired: text,
      note: "",
      meta: text,
      canPair: nearbyById.has(peer.deviceId),
      canUnpair: false,
      canForget: true
    });
  }
  return rows;
}

/**
 * The read-only `Remembered` section (issue 668 §4.3): `session.known` leaves
 * the device lists — sensors remembered in a member's local store are not
 * cluster peers — and returns after `Leases` with `name`, the role word
 * (`deviceKindWord`), `priority N` when the DTO carries one and
 * `remembered by <member>`. An entry already carrying the own, a paired or a
 * member device id is skipped; no bars, no actions, no short id.
 */
export function clusterRememberedRows(dto: ClusterStateDto): ClusterRememberedRow[] {
  const session = dto.session ?? null;
  if (session === null) return [];
  const join = t("screens.cluster.words.join");
  const taken = new Set<string>([
    dto.thisDevice.id,
    ...dto.paired.map((peer) => peer.deviceId),
    ...session.members.map((member) => member.deviceId)
  ]);
  const rows: ClusterRememberedRow[] = [];
  for (const known of session.known) {
    if (taken.has(known.deviceId)) continue;
    const parts = [deviceKindWord(known.role)];
    if (known.priority !== null && known.priority !== undefined) {
      parts.push(`${t("screens.cluster.words.priority")} ${known.priority}`);
    }
    parts.push(`${t("screens.cluster.words.rememberedBy")} ${known.rememberedByDeviceName}`);
    rows.push({ deviceId: known.deviceId, name: known.name, meta: parts.join(join) });
  }
  return rows;
}

/**
 * The display names that occur two or more times in the one device list
 * (issue 638): exact, trimmed, no case folding. Only a colliding name renders
 * the short device id — and then on every row of that name.
 */
export function displayNameCollisions(
  rows: readonly { name: string }[]
): Set<string> {
  const counts = new Map<string, number>();
  for (const row of rows) {
    const name = String(row.name ?? "").trim();
    if (name === "") continue;
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const collisions = new Set<string>();
  for (const [name, count] of counts) {
    if (count > 1) collisions.add(name);
  }
  return collisions;
}

/** `id d47e` when the row's name collides and the DTO carries a short id, else `""`. */
export function rowShortIdText(
  row: { name: string; shortId: string },
  collisions: ReadonlySet<string>
): string {
  if (String(row.shortId ?? "") === "") return "";
  if (!collisions.has(String(row.name ?? "").trim())) return "";
  return shortIdText(row.shortId);
}

/** The `pairingOutcome.state` words of the contract (issue 515; `PairingOutcome::word`). */
export const PAIRING_STATES = {
  paired: "paired",
  wrongCode: "wrong code",
  expired: "expired",
  cancelled: "cancelled",
  refused: "refused",
  failed: "failed"
} as const;

/**
 * The copy key of one word of the core's pairing-failure vocabulary
 * (`PairingFailure`, issue 542). Anything outside the catalogue — a missing
 * word, a malformed one — is the explicit `unknown` bucket, never a bare
 * `Pairing failed`.
 */
const PAIRING_FAILURE_KEYS: Readonly<Record<string, StringKey>> = {
  "host not found": "screens.cluster.pairing.reason.hostNotFound",
  "invalid code": "screens.cluster.pairing.reason.invalidCode",
  unreachable: "screens.cluster.pairing.reason.unreachable",
  "no answer": "screens.cluster.pairing.reason.noAnswer",
  "bad reply": "screens.cluster.pairing.reason.badReply",
  refused: "screens.cluster.pairing.reason.refused",
  "link dropped": "screens.cluster.pairing.reason.linkDropped",
  unknown: "screens.cluster.pairing.reason.unknown"
};

/** The reason sentence of one pairing-failure word; unknown otherwise. */
export function pairingFailureReasonKey(reason: string | null | undefined): StringKey {
  return PAIRING_FAILURE_KEYS[reason ?? ""] ?? "screens.cluster.pairing.reason.unknown";
}

/** The athlete-language reason sentence of a pairing failure (issue 542). */
export function pairingFailureReasonText(reason: string | null | undefined): string {
  return t(pairingFailureReasonKey(reason));
}

/** The copy key of one refusal reason word (`RefusalReason`, CLU-02). */
const REFUSAL_REASON_KEYS: Readonly<Record<string, StringKey>> = {
  "not in the trust list": "screens.cluster.refusal.reason.notInTrust",
  "protocol version": "screens.cluster.refusal.reason.protocolVersion",
  "data version": "screens.cluster.refusal.reason.dataVersion",
  "code expired": "screens.cluster.refusal.reason.codeExpired",
  "code cancelled": "screens.cluster.refusal.reason.codeCancelled"
};

/** The athlete-language sentence of a refusal reason; unknown otherwise. */
export function refusalReasonText(reason: string | null | undefined): string {
  const key = REFUSAL_REASON_KEYS[reason ?? ""];
  return key === undefined ? t("screens.cluster.pairing.reason.unknown") : t(key);
}

/**
 * The titled error dialog of a terminal pairing failure (issue 542): every
 * `failed` outcome word and every joining-side `refused` reason that is not
 * the incompatible-version dialog. Title `Pairing failed`, body the reason
 * sentence — the `unknown` bucket states explicitly that the cause is unknown
 * and what to do next. `null` for the code-mistake outcomes (`wrong code`,
 * `expired`, `cancelled`), `paired` and the version-mismatch refusals.
 *
 * Issue 808: on the joining side (the device that typed the code) an
 * `unreachable` failure marks `switchSides`, so the dialog offers the bypass —
 * show this device's own code and let the other device dial out to it (works
 * even when the other side's firewall drops incoming TCP 47820).
 */
export function pairingFailureDialog(
  outcome: ClusterPairingOutcomeDto | null,
  side: PairingSide = "admitting"
): { title: string; body: string; switchSides?: boolean } | null {
  if (outcome === null) return null;
  if (outcome.state === PAIRING_STATES.failed) {
    const dialog: { title: string; body: string; switchSides?: boolean } = {
      title: t("screens.cluster.enterCode.failed"),
      body: pairingFailureReasonText(outcome.reason)
    };
    if (side === "joining" && outcome.reason === "unreachable") dialog.switchSides = true;
    return dialog;
  }
  if (outcome.state === PAIRING_STATES.refused) {
    const reason = outcome.reason ?? "";
    if (reason === "protocol version" || reason === "data version") return null;
    return {
      title: t("screens.cluster.enterCode.failed"),
      body: refusalReasonText(reason)
    };
  }
  return null;
}

/** Which device reads an outcome line: the one typing the code or the one showing it. */
export type PairingSide = "joining" | "admitting";

/** `4 attempts left` / `1 attempt left` — the remaining attempts of a `wrong code` outcome. */
export function attemptsLeftText(attemptsLeft: number): string {
  const word =
    attemptsLeft === 1
      ? t("screens.cluster.enterCode.attemptOne")
      : t("screens.cluster.enterCode.attemptOther");
  return `${attemptsLeft} ${word}`;
}

/**
 * The inline line of a pairing outcome (DSN-13 copy, issue 515). The joining
 * side is the device typing the code, the admitting side shows the last attempt
 * under the code it displays. `""` for `paired` (the dialog closes) and for an
 * unknown state word.
 */
export function pairingOutcomeLine(
  outcome: ClusterPairingOutcomeDto | null,
  side: PairingSide
): string {
  if (outcome === null) return "";
  switch (outcome.state) {
    case PAIRING_STATES.wrongCode:
      return outcome.attemptsLeft === null
        ? t("screens.cluster.enterCode.wrong")
        : `${t("screens.cluster.enterCode.wrong")} ${attemptsLeftText(outcome.attemptsLeft)}.`;
    case PAIRING_STATES.expired:
      return t(
        side === "joining"
          ? "screens.cluster.enterCode.expired"
          : "screens.cluster.pairing.endedExpired"
      );
    case PAIRING_STATES.cancelled:
      return t(
        side === "joining"
          ? "screens.cluster.enterCode.cancelled"
          : "screens.cluster.pairing.endedCancelled"
      );
    case PAIRING_STATES.failed:
      return `${t("screens.cluster.enterCode.failed")} — ${pairingFailureReasonText(
        outcome.reason
      )}`;
    case PAIRING_STATES.refused:
      if (side === "joining") {
        return `${t("screens.cluster.enterCode.failed")} — ${refusalReasonText(outcome.reason)}`;
      }
      return outcome.reason === null || outcome.reason === ""
        ? `${t("screens.cluster.pairing.endedRefused")}.`
        : `${t("screens.cluster.pairing.endedRefused")} — ${outcome.reason}.`;
    default:
      return "";
  }
}

/**
 * The DSN-13 incompatible-peer dialog (`Cannot join — data version` /
 * `protocol version`) for a `refused` outcome, or null for every other outcome
 * and every other refusal reason: the decision falls on `pairingOutcome`
 * (issue 515), never on an error message text. The title and the body name my
 * own version from the DTO and the peer by name; the wording is DSN-13's.
 */
export function refusalForOutcome(
  dto: ClusterStateDto | null,
  peerName: string,
  outcome: ClusterPairingOutcomeDto | null
): { title: string; body: string } | null {
  if (outcome?.state !== PAIRING_STATES.refused) return null;
  const data = outcome.reason === "data version";
  if (!data && outcome.reason !== "protocol version") return null;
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
  status: HTMLDivElement;
  statusDot: HTMLSpanElement;
  statusSpinner: HTMLSpanElement;
  statusWord: HTMLSpanElement;
  statusSub: HTMLDivElement;
  statusCaption: HTMLSpanElement;
  statusRole: HTMLSpanElement;
  statusChip: HTMLSpanElement;
  band: HTMLDivElement;
  bandNotice: HTMLDivElement;
  bandDot: HTMLSpanElement;
  bandLabel: HTMLParagraphElement;
  bandResting: HTMLDivElement;
  restingLabel: HTMLParagraphElement;
  membersSection: HTMLElement;
  membersTable: HTMLDivElement;
  membersColumns: HTMLDivElement;
  membersList: HTMLUListElement;
  nonmembersSection: HTMLElement;
  nonmembersTable: HTMLDivElement;
  nonmembersColumns: HTMLDivElement;
  nonmembersList: HTMLUListElement;
  nearbyEmpty: HTMLParagraphElement;
  nearbyScan: HTMLParagraphElement;
  leasesSection: HTMLElement;
  leasesTable: HTMLDivElement;
  leasesColumns: HTMLDivElement;
  leasesList: HTMLUListElement;
  leasesEmpty: HTMLParagraphElement;
  rememberedSection: HTMLElement;
  rememberedList: HTMLUListElement;
  compactPair: ButtonPrimary;
  pairingShell: DialogShell;
  pairingForm: DialogForm;
  pairingCode: HTMLParagraphElement;
  pairingCaption: HTMLParagraphElement;
  pairingOutcome: HTMLParagraphElement;
  pairingError: HTMLParagraphElement;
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
  failureDialog: ErrorDialog;
}

/**
 * The row a row action fired on: its kind and device id (issue 515). Every
 * device row carries `data-kind`; the rows with an action carry
 * `data-device-id`. No row at all (a stray action on the screen) is null.
 */
function rowTargetFrom(event: Event): { kind: string; deviceId: string } | null {
  const row = (event.target as Element).closest<HTMLElement>("[data-kind]");
  if (row === null) return null;
  return {
    kind: row.dataset.kind as string,
    deviceId: row.dataset.deviceId as string
  };
}

interface RowActionSpec {
  label: string;
  action: string;
}

export class ScreenCluster extends SbElement {
  static readonly observedAttributes = ["wide"];
  static override readonly booleanAttributes = ["wide"];

  #wide = false;
  #appliedWide: boolean | null = null;
  #parts: ClusterParts | null = null;
  #dto: ClusterStateDto | null = null;
  #dtoJson = "";
  #sectionOrder = "";
  #error: ErrorDto | null = null;
  #busy = false;
  #enterCode: ClusterPeerDto | null = null;
  /** The control that opened `Enter the code`; Cancel/Close hands focus back (issue 810). */
  #enterOpener: HTMLElement | null = null;
  #enterError = "";
  #enterCancelled = false;
  #enterBusy = false;
  #enterToken = 0;
  /** The DSN-13 notice dialog: an incompatible peer's refusal or a `Pair a device` failure. */
  #refusal: { title: string; body: string; footer: string } | null = null;
  /** The row action that failed: its row, so the line sits at the control (issue 515). */
  #rowError: { kind: string; deviceId: string; message: string } | null = null;
  /** The inline failure of `cluster_cancel_pairing` inside the admitting dialog. */
  #pairingError = "";
  /** True while the admitting dialog is open — also after the session ended to show its reason. */
  #admittingOpen = false;
  /** The admitting side's outcome line once the code session ended (issue 515). */
  #admittingEnded = "";
  /** The titled error dialog of a terminal pairing failure (issue 542). */
  #pairingFailure: { title: string; body: string; switchSides?: boolean } | null = null;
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

  /** The row action failure (its row and message), or null (issue 515). */
  get rowError(): { kind: string; deviceId: string; message: string } | null {
    return this.#rowError;
  }

  /** The inline failure of the admitting dialog's cancel command, or "". */
  get pairingError(): string {
    return this.#pairingError;
  }

  /** The admitting side's outcome line after the code session ended, or "". */
  get admittingEnded(): string {
    return this.#admittingEnded;
  }

  /** The peer the `Enter the code` dialog is open for, or null. */
  get enterPeer(): ClusterPeerDto | null {
    return this.#enterCode;
  }

  /** The inline error line of the `Enter the code` dialog. */
  get enterError(): string {
    return this.#enterError;
  }

  /** True after the code was invalidated (ten wrong attempts / cancelled). */
  get enterCancelled(): boolean {
    return this.#enterCancelled;
  }

  /** True while the refusal dialog (`Cannot join — …`) is open. */
  get refusalOpen(): boolean {
    return this.#refusal !== null;
  }

  /** The failed pairing's error dialog (title + reason sentence), or null. */
  get pairingFailure(): { title: string; body: string; switchSides?: boolean } | null {
    return this.#pairingFailure;
  }

  /** Accept one `cluster_state()` answer (tests call it directly too). */
  applyState(dto: ClusterStateDto): void {
    this.applyDto(dto);
  }

  /** Take a fresh DTO: the read error clears and the admitting session follows it. */
  private applyDto(dto: ClusterStateDto): void {
    // The 100 ms poll answers the same snapshot most of the time: an unchanged
    // DTO causes no render, so the sections are not re-attached and their busy
    // rings keep their node and animation (issue 731). The JSON snapshot is
    // compared as text so an in-place mutation of the same DTO object still
    // counts as a change.
    const json = JSON.stringify(dto);
    if (json === this.#dtoJson) return;
    this.#dtoJson = json;
    this.#dto = dto;
    this.#error = null;
    this.admitOutcome(dto);
    this.requestRender();
  }

  /**
   * Follow the admitting side's session (issue 515): the dialog opens while
   * `pairing` is set and stays open after the session ended to show its reason.
   * A successful pair, or an ended session without an outcome, closes it; the
   * operator's own cancel closed it locally before the command went out.
   */
  private admitOutcome(dto: ClusterStateDto): void {
    const pairing = dto.pairing ?? null;
    if (pairing !== null) {
      this.#admittingOpen = true;
      this.#admittingEnded = "";
      this.#pairingFailure = null;
      return;
    }
    if (!this.#admittingOpen || this.#admittingEnded !== "") return;
    const outcome = dto.pairingOutcome ?? null;
    // issue 542: a terminal failure opens the titled error dialog with its
    // named reason instead of a bare line inside the code panel.
    const failure =
      outcome !== null && outcome.state === PAIRING_STATES.failed
        ? pairingFailureDialog(outcome, "admitting")
        : null;
    if (failure !== null) {
      this.#admittingOpen = false;
      this.#admittingEnded = "";
      this.#pairingFailure = failure;
      return;
    }
    const line = pairingOutcomeLine(outcome, "admitting");
    if (line === "") {
      this.#admittingOpen = false;
      return;
    }
    this.#admittingEnded = line;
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
    this.dataset.layout = wide ? "wide" : "compact";
    const parts = this.ensureParts();
    this.applyLayout(parts);

    let phase = "ready";
    if (this.#error !== null) phase = "error";
    else if (this.#dto === null) phase = "loading";
    this.dataset.phase = phase;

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

    const dto = ready ? this.#dto : null;
    if (dto !== null) this.renderDto(parts, dto);

    this.renderDialogs(parts);

    const busy = this.#busy || dto?.pairing !== null && dto?.pairing !== undefined;
    if (wide) {
      // The wide header subtitle is the discovery sentence; a newer scalar
      // applies silently, so there is no replaced-value line (plan §10.12).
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

    const session = dto.session ?? null;
    const statusRaw = String(dto.clusterStatus ?? "").trim();
    this.renderStatus(parts, dto);
    const memberRows = clusterMemberRows(dto);
    const nonmemberRows = clusterNotInClusterRows(dto);
    const collisions = displayNameCollisions([...memberRows, ...nonmemberRows]);
    this.renderDeviceLists(parts, dto, memberRows, nonmemberRows, collisions);
    this.renderRemembered(parts, dto);

    // Section order (issue 668, design comment §1): status head -> notice
    // band (only while a session runs) -> Cluster members -> Not in the
    // cluster -> Leases -> Remembered (only while non-empty). The STORE —
    // line was removed in issue 693.
    // `Cluster members` attaches only while a session runs with rows; `Not in
    // the cluster` only while it has rows; the remembered list only while the
    // session carries entries.
    const blocks: HTMLElement[] = [parts.status];
    if (session !== null) blocks.push(parts.band);
    if (session !== null && memberRows.length > 0) blocks.push(parts.membersSection);
    if (nonmemberRows.length > 0) blocks.push(parts.nonmembersSection);
    if (session !== null) {
      blocks.push(parts.leasesSection);
      if (clusterRememberedRows(dto).length > 0) blocks.push(parts.rememberedSection);
    }
    const remembered = clusterRememberedRows(dto);
    const order = [
      "status",
      session !== null ? "band" : "",
      session !== null && memberRows.length > 0 ? "members" : "",
      nonmemberRows.length > 0 ? "nonmembers" : "",
      session !== null ? "leases" : "",
      session !== null && remembered.length > 0 ? "remembered" : ""
    ].join("|");
    // Only touch the section container when the set of attached blocks
    // changed: re-attaching a persistent block would restart the busy ring of
    // the status head and the scanning line (issue 731).
    if (order !== this.#sectionOrder) {
      this.#sectionOrder = order;
      parts.sections.replaceChildren(...blocks);
    }
    if (session !== null) this.renderSession(parts, session, statusRaw);
  }

  // ---- the big cluster status head (issue 668, design comment §3) ----------

  /**
   * The head reads `ClusterStateDto.clusterStatus` ONLY (never the raw
   * aggregate `clusterState`, which flips at 1 Hz and stays for the
   * Diagnostics cluster log). The nodes are persistent parts, so a 1 Hz
   * repaint that keeps the same word rewrites nothing and the head's node
   * identity holds (NFR-53). No timer lives in the UI — the settle latch is
   * the core's.
   */
  private renderStatus(parts: ClusterParts, dto: ClusterStateDto): void {
    const words = clusterHeadWords(dto);
    const raw = words.status;
    setHiddenIfChanged(parts.status, words.word === "");
    if (words.word === "") {
      removeAttributeIfPresent(parts.status, "data-status");
      removeAttributeIfPresent(parts.status, "data-mark");
      removeAttributeIfPresent(parts.status, "data-tone");
      setHiddenIfChanged(parts.statusDot, true);
      setHiddenIfChanged(parts.statusSpinner, true);
      setTextIfChanged(parts.statusWord, "");
      setHiddenIfChanged(parts.statusCaption, true);
      setTextIfChanged(parts.statusCaption, "");
      setHiddenIfChanged(parts.statusRole, true);
      setTextIfChanged(parts.statusRole, "");
      setHiddenIfChanged(parts.statusChip, true);
      setTextIfChanged(parts.statusChip, "");
      setHiddenIfChanged(parts.statusSub, true);
      return;
    }
    const mark = clusterStatusMark(raw);
    setAttributeIfChanged(parts.status, "data-status", raw);
    setAttributeIfChanged(parts.status, "data-mark", mark);
    setAttributeIfChanged(parts.status, "data-tone", clusterStatusTone(raw));
    setHiddenIfChanged(parts.statusDot, mark !== "dot");
    setHiddenIfChanged(parts.statusSpinner, mark === "dot");
    setTextIfChanged(parts.statusWord, words.word);
    const role =
      words.role === "" ? "" : `${words.role}${t("screens.cluster.words.join")}`;
    setHiddenIfChanged(parts.statusCaption, words.caption === "");
    setTextIfChanged(parts.statusCaption, words.caption);
    setHiddenIfChanged(parts.statusRole, role === "");
    setTextIfChanged(parts.statusRole, role);
    setHiddenIfChanged(parts.statusChip, words.chip === "");
    setTextIfChanged(parts.statusChip, words.chip);
    if (words.chip !== "") {
      setAttributeIfChanged(parts.statusChip, "data-held", words.held ? "true" : "false");
    }
    setHiddenIfChanged(
      parts.statusSub,
      words.caption === "" && role === "" && words.chip === ""
    );
  }

  // ---- the two device lists (issue 668, design comment §4) -----------------

  /** Both device lists: table semantics and captions on wide, the rows, and
   * the discovery lines in the `Not in the cluster` slot. */
  private renderDeviceLists(
    parts: ClusterParts,
    dto: ClusterStateDto,
    memberRows: readonly ClusterDeviceRow[],
    nonmemberRows: readonly ClusterDeviceRow[],
    collisions: ReadonlySet<string>
  ): void {
    const wide = this.#wide;
    this.syncDeviceTable(
      parts,
      wide,
      parts.membersTable,
      parts.membersColumns,
      parts.membersList,
      t("screens.cluster.sections.members")
    );
    this.syncDeviceTable(
      parts,
      wide,
      parts.nonmembersTable,
      parts.nonmembersColumns,
      parts.nonmembersList,
      t("screens.cluster.sections.notInCluster")
    );
    this.renderDeviceRows(parts.membersList, memberRows, collisions, false);
    this.renderDeviceRows(parts.nonmembersList, nonmemberRows, collisions, true);

    // issue 499: the scanning line stands in the slot of the empty note while
    // the core's always-on look runs (`discovery === "scanning"`, issue 509) and
    // no peer was found yet; found peers win.
    const scanning = dto.discovery === DISCOVERY_SCANNING && dto.nearby.length === 0;
    parts.nearbyScan.hidden = !scanning;
    parts.nearbyEmpty.hidden = dto.nearby.length > 0 || scanning;
  }

  /** Table semantics and the caption row exist on the wide layout only (issue 634). */
  private syncDeviceTable(
    _parts: ClusterParts,
    wide: boolean,
    table: HTMLDivElement,
    columns: HTMLDivElement,
    list: HTMLUListElement,
    label: string
  ): void {
    if (wide) {
      table.setAttribute("role", "table");
      table.setAttribute("aria-label", label);
      list.setAttribute("role", "presentation");
      if (columns.parentElement !== table) table.insertBefore(columns, list);
      return;
    }
    table.removeAttribute("role");
    table.removeAttribute("aria-label");
    list.removeAttribute("role");
    columns.remove();
  }

  /** Rebuild one list only when a row fact changed (same node identities
   * across a repaint that changes nothing; a flapping `clusterState` never
   * reaches the signature). */
  private renderDeviceRows(
    list: HTMLUListElement,
    rows: readonly ClusterDeviceRow[],
    collisions: ReadonlySet<string>,
    withPairedColumn: boolean
  ): void {
    const signature = [
      this.#wide ? "wide" : "compact",
      ...rows.map((row) => {
        const idText = rowShortIdText(row, collisions);
        return [
          row.kind,
          row.deviceId,
          row.name,
          row.platform,
          idText,
          row.role,
          row.linkLevel === null ? "-" : String(row.linkLevel),
          withPairedColumn ? row.paired : "",
          row.meta,
          row.canPair ? 1 : 0,
          row.canUnpair ? 1 : 0,
          row.canForget ? 1 : 0
        ].join("|");
      }),
      this.rowErrorKey()
    ].join("\n");
    if (list.dataset.signature === signature) return;
    list.dataset.signature = signature;
    const items: HTMLElement[] = [];
    for (const row of rows) {
      items.push(this.createDeviceRow(row, rowShortIdText(row, collisions), withPairedColumn));
      const failure = this.rowFailure(row.kind, row.deviceId);
      if (failure !== null) items.push(failure);
    }
    list.replaceChildren(...items);
  }

  private createDeviceRow(
    row: ClusterDeviceRow,
    idText: string,
    withPairedColumn: boolean
  ): HTMLLIElement {
    const join = t("screens.cluster.words.join");
    const line = deviceLineText(row.name, row.platform);
    const meta = [row.meta, idText].filter((part) => part !== "").join(join);
    const item = document.createElement("li");
    item.className = "sb-screen-cluster__row";
    item.dataset.kind = row.kind;
    if (row.deviceId !== "") item.dataset.deviceId = row.deviceId;
    const rowEl: ClusterRowWide | ClusterRowPhone = this.#wide
      ? (document.createElement("sb-cluster-row-wide") as ClusterRowWide)
      : (document.createElement("sb-cluster-row-phone") as ClusterRowPhone);
    if (this.#wide) {
      item.setAttribute("role", "none");
      rowEl.setAttribute("role", "row");
      // issue 638 / 668: the DEVICE cell's second line holds `this device` and,
      // on a name collision, the short id; a refusal beside a pairing stays on
      // the member row's subline.
      const subline = [
        row.kind === "this" ? t("screens.cluster.words.thisDevice") : "",
        idText,
        row.note
      ]
        .filter((part) => part !== "")
        .join(join);
      rowEl.applyProps({
        name: line,
        subline,
        role: row.role,
        // Issue 633: the CONNECTION cell shows the three-bar indicator on a
        // paired row (member or not) and `—` on every other row.
        owns: row.linkLevel === null ? t("screens.cluster.words.none") : "",
        // Issue 668: the STATE cell is gone (`controls` collapses), the PAIRED
        // cell exists on `Not in the cluster` only, and the contract's `state`
        // layer stays collapsed with `""`.
        controls: "",
        fence: withPairedColumn ? row.paired : "",
        state: ""
      });
    } else {
      rowEl.applyProps({
        name: line,
        meta,
        state: ""
      });
    }
    if (row.linkLevel !== null) {
      rowEl.connectionSlot.append(
        createLinkBars(row.linkLevel, deviceLinkLabel(row.linkLevel))
      );
    }
    item.append(rowEl);
    for (const entry of this.deviceActions(row)) {
      const button = document.createElement("sb-button-secondary") as ButtonSecondary;
      button.classList.add("sb-screen-cluster__row-action");
      button.applyProps({ label: entry.label, action: entry.action });
      rowEl.actionSlot.append(button);
    }
    return item;
  }

  /** Rebuild the read-only `Remembered` list only when a field changed. */
  private renderRemembered(parts: ClusterParts, dto: ClusterStateDto): void {
    const rows = clusterRememberedRows(dto);
    const signature = [
      this.#wide ? "wide" : "compact",
      ...rows.map((row) => [row.deviceId, row.name, row.meta].join("|"))
    ].join("\n");
    if (parts.rememberedList.dataset.signature === signature) return;
    parts.rememberedList.dataset.signature = signature;
    parts.rememberedList.replaceChildren(
      ...rows.map((row) => {
        const item = document.createElement("li");
        item.className = "sb-screen-cluster__remembered";
        item.dataset.kind = "remembered";
        item.dataset.deviceId = row.deviceId;
        const name = document.createElement("span");
        name.className = "sb-screen-cluster__remembered-name";
        writeNameCell(name, row.name);
        const meta = document.createElement("span");
        meta.className = "sb-screen-cluster__remembered-meta";
        meta.textContent = row.meta;
        item.append(name, meta);
        return item;
      })
    );
  }

  /** The actions a device row offers: `Pair…` | `Unpair` | `Forget` (issue 633: no Connect/Disconnect — pairing is the only switch). */
  private deviceActions(row: ClusterDeviceRow): RowActionSpec[] {
    const actions: RowActionSpec[] = [];
    if (row.canPair) {
      actions.push({ label: t("screens.cluster.actions.pair"), action: CLUSTER_ACTIONS.openPair });
    }
    if (row.canUnpair) {
      actions.push({ label: t("screens.cluster.actions.unpair"), action: CLUSTER_ACTIONS.unpair });
    }
    if (row.canForget) {
      actions.push({ label: t("screens.cluster.actions.forget"), action: CLUSTER_ACTIONS.unpair });
    }
    return actions;
  }

  /** The signature part of the inline row failure, "" while none is open (issue 515). */
  private rowErrorKey(): string {
    const error = this.#rowError;
    return error === null ? "" : `!${error.kind}|${error.deviceId}|${error.message}`;
  }

  /** The inline failure line under the row whose control failed (issue 515). */
  private rowFailure(kind: string, deviceId: string): HTMLLIElement | null {
    const error = this.#rowError;
    if (error?.kind !== kind || error.deviceId !== deviceId) return null;
    const item = document.createElement("li");
    item.className = "sb-screen-cluster__action-error";
    item.setAttribute("role", "alert");
    item.textContent = error.message;
    return item;
  }

  // ---- session block (CS-12) ------------------------------------------------

  /** The session parts of the screen: the notice band and the LEASES table;
   * the quorum chip, the drop rule's `reconnecting cluster` word and the
   * aggregate word live in the big status head (issue 668). */
  private renderSession(parts: ClusterParts, session: ClusterSessionDto, statusRaw: string): void {
    this.renderBand(parts, session, statusRaw);
    this.renderLeases(parts, session);
  }

  /** CLU-12 / issue 697: the reserved 56 px band holds exactly one visible
   * row — a notice while one is open, the resting status line otherwise,
   * never a stack (issue 763: an `error` status outranks an open notice).
   * Both rows are persistent siblings toggled by `hidden`, so a notice
   * arriving or clearing moves no box (NFR-53 node identity, 0 px). */
  private renderBand(parts: ClusterParts, session: ClusterSessionDto, statusRaw: string): void {
    const notice = session.notice ?? null;
    // Issue 763: the settled `error` status outranks an open notice — it is the
    // one head word with no notice kind of its own. The notice stays queued
    // (`band[data-notice]`) and returns when the status leaves `error`.
    const errorWins = statusRaw === CLUSTER_STATUS_ERROR;
    parts.band.dataset.notice = notice === null ? "" : notice.kind;
    const showNotice = notice !== null && !errorWins;
    parts.bandNotice.hidden = !showNotice;
    if (notice !== null && showNotice) {
      parts.bandNotice.dataset.kind = notice.kind;
      parts.bandNotice.dataset.severity = notice.severity;
      parts.bandLabel.textContent = noticeText(notice.kind);
      parts.bandResting.hidden = true;
      parts.restingLabel.textContent = "";
      delete parts.bandResting.dataset.status;
      parts.band.dataset.state = "notice";
      return;
    }
    parts.bandLabel.textContent = "";
    if (statusRaw !== "" && statusRaw !== CLUSTER_STATUS_NO_SESSION) {
      parts.bandResting.hidden = false;
      parts.bandResting.dataset.status = statusRaw;
      parts.restingLabel.textContent = restingText(statusRaw);
      parts.band.dataset.state = "resting";
      return;
    }
    parts.bandResting.hidden = true;
    parts.restingLabel.textContent = "";
    delete parts.bandResting.dataset.status;
    parts.band.dataset.state = "empty";
  }

  /** CLU-15 / CLU-19: the peripheral inventory with score bars, owner +
   * capability, the on-demand permit (fence, TTL) and the row state, in its own
   * captioned table on wide (issue 634). */
  private renderLeases(parts: ClusterParts, session: ClusterSessionDto): void {
    const wide = this.#wide;
    const leases = session.leases;
    parts.leasesEmpty.hidden = leases.length > 0;
    parts.leasesTable.hidden = leases.length === 0;
    this.syncLeasesTable(parts, wide);
    const signature = [
      wide ? "wide" : "compact",
      ...leases.map((lease) => leaseSignature(lease))
    ].join("\n");
    if (parts.leasesList.dataset.signature === signature) return;
    parts.leasesList.dataset.signature = signature;
    parts.leasesList.replaceChildren(...leases.map((lease) => this.createLeaseRow(lease)));
  }

  /** Table roles and the caption row on the wide LEASES table (issue 634). */
  private syncLeasesTable(parts: ClusterParts, wide: boolean): void {
    if (wide) {
      parts.leasesTable.setAttribute("role", "table");
      parts.leasesTable.setAttribute("aria-label", t("screens.cluster.session.sections.leases"));
      parts.leasesList.setAttribute("role", "presentation");
      if (parts.leasesColumns.parentElement !== parts.leasesTable) {
        parts.leasesTable.insertBefore(parts.leasesColumns, parts.leasesList);
      }
      return;
    }
    parts.leasesTable.removeAttribute("role");
    parts.leasesTable.removeAttribute("aria-label");
    parts.leasesList.removeAttribute("role");
    parts.leasesColumns.remove();
  }

  private createLeaseRow(lease: ClusterSessionLeaseDto): HTMLLIElement {
    const join = t("screens.cluster.words.join");
    const wide = this.#wide;
    const item = document.createElement("li");
    item.className = "sb-screen-cluster__lease";
    item.dataset.kind = "lease";
    item.dataset.peripheralId = lease.peripheralId;
    item.dataset.state = lease.state;

    const row = document.createElement("div");
    row.className = "sb-screen-cluster__lease-row";
    if (wide) {
      item.setAttribute("role", "none");
      row.setAttribute("role", "row");
    }

    const name = document.createElement("span");
    name.className = "sb-screen-cluster__lease-name";
    writeNameCell(name, lease.name);

    const bars = createLinkBars(lease.score, scoreLinkLabel(lease.score));

    const owner = document.createElement("span");
    owner.className = "sb-screen-cluster__lease-owner";
    const via =
      lease.viaDeviceName === null
        ? ""
        : `${join}${t("screens.cluster.session.via")} ${lease.viaDeviceName}`;
    owner.textContent = [
      lease.ownerDeviceName,
      capabilityWord(lease.capability)
    ].join(join) + via;

    const permit = document.createElement("span");
    permit.className = "sb-screen-cluster__lease-permit";
    const active = lease.activePermit;
    permit.textContent =
      active === null
        ? t("screens.cluster.session.lease.noPermit")
        : [
            t("screens.cluster.session.lease.permit"),
            `${t("screens.cluster.session.lease.fence")} ${active.fence}`,
            permitTtlText(active.expiresInMs)
          ].join(join);

    const state = document.createElement("span");
    state.className = "sb-screen-cluster__lease-state";
    state.textContent = leaseStateWord(lease.state);

    if (wide) {
      for (const cell of [name, owner, permit, state]) cell.setAttribute("role", "cell");
    }
    row.append(name, bars, owner, permit, state);
    item.append(row);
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
        parts.loading,
        parts.errorBlock
      );
      this.replaceChildren(parts.body);
    } else {
      parts.body.replaceChildren(
        parts.sections,
        parts.compactPair,
        parts.loading,
        parts.errorBlock
      );
      this.replaceChildren(parts.header, parts.body);
    }
  }

  private renderDialogs(parts: ClusterParts): void {
    this.renderAdmitting(parts);
    this.renderEnterCode(parts);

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
      parts.refusalFooter.hidden = refusal.footer === "";
      parts.refusalFooter.textContent = refusal.footer;
    }
    this.toggleShell(parts.refusalShell, refusalOpen);

    const failure = this.#pairingFailure;
    if (failure !== null) {
      const switchSides = failure.switchSides === true;
      parts.failureDialog.applyProps({
        title: failure.title,
        body: failure.body,
        note: "",
        // issue 808: on an `unreachable` joining-side failure the primary is
        // the bypass (show this device's own code); otherwise `Close`.
        primaryLabel: switchSides
          ? t("screens.cluster.enterCode.showCodeInstead")
          : t("screens.cluster.actions.close"),
        primaryName: switchSides ? CLUSTER_ACTIONS.switchSides : CLUSTER_ACTIONS.closeFailure,
        secondaryLabel: switchSides ? t("screens.cluster.actions.close") : "",
        secondaryName: switchSides ? CLUSTER_ACTIONS.closeFailure : "",
        cancelName: CLUSTER_ACTIONS.closeFailure
      });
    }
    this.toggleShell(parts.failureDialog, failure !== null);
  }

  /**
   * The admitting side (issue 515): the code panel with the last outcome under
   * it. While the session runs the dialog offers `Cancel`; once the session
   * ended with a reason the dialog stays and offers `Close` — that reason is
   * the operator's notice (not every ending writes a refused row).
   */
  private renderAdmitting(parts: ClusterParts): void {
    const pairing = this.#dto?.pairing ?? null;
    const outcome = this.#dto?.pairingOutcome ?? null;
    const open = this.#admittingOpen && (pairing !== null || this.#admittingEnded !== "");
    if (!open) {
      this.toggleShell(parts.pairingShell, false);
      return;
    }
    const ended = this.#admittingEnded !== "";
    parts.pairingShell.applyProps({
      dismissName: ended ? CLUSTER_ACTIONS.closePairing : CLUSTER_ACTIONS.cancelPairing
    });
    parts.pairingForm.applyProps({
      title: t("screens.cluster.pairing.title"),
      body: t("screens.cluster.pairing.subtitle"),
      closable: true,
      closeName: ended ? CLUSTER_ACTIONS.closePairing : CLUSTER_ACTIONS.cancelPairing,
      primaryLabel: ended ? t("screens.cluster.actions.close") : "",
      primaryName: ended ? CLUSTER_ACTIONS.closePairing : "",
      secondaryLabel: ended ? "" : t("screens.cluster.actions.cancel"),
      secondaryName: ended ? "" : CLUSTER_ACTIONS.cancelPairing
    });
    parts.pairingCode.hidden = ended;
    parts.pairingCode.textContent = pairing === null ? "" : formatPairingCode(pairing.code);
    parts.pairingCaption.hidden = ended;
    const line = ended ? this.#admittingEnded : pairingOutcomeLine(outcome, "admitting");
    parts.pairingOutcome.hidden = line === "";
    parts.pairingOutcome.textContent = line;
    parts.pairingError.hidden = this.#pairingError === "";
    parts.pairingError.textContent = this.#pairingError;
    this.toggleShell(parts.pairingShell, true);
  }

  /** The joining side (issue 515): `Enter the code`, its outcome line and the busy ring. */
  private renderEnterCode(parts: ClusterParts): void {
    const peer = this.#enterCode;
    if (peer === null) {
      this.toggleShell(parts.codeShell, false);
      return;
    }
    const code = this.codeDigits();
    parts.codeShell.applyProps({ dismissName: CLUSTER_ACTIONS.cancelPair });
    parts.codeForm.applyProps({
      title: t("screens.cluster.enterCode.title"),
      body: `${t("screens.cluster.enterCode.shownOn")} ${peer.name}${t(
        "screens.cluster.words.join"
      )}${peer.platform}`,
      closable: true,
      closeName: CLUSTER_ACTIONS.cancelPair,
      primaryLabel: this.#enterBusy
        ? t("screens.cluster.enterCode.busy")
        : t("screens.cluster.actions.pairConfirm"),
      primaryName: CLUSTER_ACTIONS.pair,
      primaryDisabled: code.length !== 6 || this.#enterBusy || this.#enterCancelled,
      secondaryLabel: t("screens.cluster.actions.cancel"),
      secondaryName: CLUSTER_ACTIONS.cancelPair
    });
    parts.codeError.hidden = this.#enterError === "";
    parts.codeError.textContent = this.#enterError;
    for (const input of parts.codeInputs) input.disabled = this.#enterBusy || this.#enterCancelled;
    // ButtonPrimary builds its label span on its own render, so the ring joins
    // the primary two microtask hops later (the Pair sheet precedent,
    // ISSUE-272) — the word `Pairing…` carries the state, the ring is the scan
    // aid (style-guide §11 rule 4).
    queueMicrotask(() => {
      queueMicrotask(() => this.syncCodeSpinner(parts));
    });
    this.toggleShell(parts.codeShell, true);
  }

  /** Attach/remove the shared busy ring inside the code dialog's primary (issue 515). */
  private syncCodeSpinner(parts: ClusterParts): void {
    const primary = parts.codeForm.querySelector(".sb-dialog-form__primary") as HTMLElement;
    const existing = primary.querySelector(".sb-screen-cluster__spinner");
    if (this.#enterBusy) {
      if (existing === null) primary.append(createSpinner("sb-screen-cluster__spinner"));
    } else if (existing !== null) {
      existing.remove();
    }
  }

  private toggleShell(shell: HTMLElement, open: boolean): void {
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
        this.runAction(() => clusterStartPairing(), (message) => {
          // issue 515: `Pair a device` sits in the shell footer on wide, where
          // no line can sit beside it — the failure opens the DSN-13 notice
          // dialog instead of a paragraph at the page foot.
          this.#refusal = {
            title: t("screens.cluster.enterCode.failed"),
            body: message,
            footer: ""
          };
        });
        break;
      case CLUSTER_ACTIONS.cancelPairing:
        this.cancelAdmitting();
        break;
      case CLUSTER_ACTIONS.closePairing:
        // The session already ended: the reason dialog's Close sends nothing.
        this.closeAdmitting();
        break;
      case CLUSTER_ACTIONS.closeFailure:
        // issue 542: the failed pairing's error dialog Close/Escape sends nothing.
        this.#pairingFailure = null;
        this.requestRender();
        break;
      case CLUSTER_ACTIONS.switchSides:
        // issue 808: bypass a blocked incoming dial — start this device's own
        // pairing session (the code-showing dialog) so the other device dials
        // out to this one.
        this.#pairingFailure = null;
        this.#enterCode = null;
        this.runAction(() => clusterStartPairing(), (message) => {
          this.#refusal = {
            title: t("screens.cluster.enterCode.failed"),
            body: message,
            footer: ""
          };
        });
        break;
      case CLUSTER_ACTIONS.openPair: {
        const target = rowTargetFrom(event);
        if (target !== null) this.openEnterCode(target.deviceId, event.target as HTMLElement);
        break;
      }
      case CLUSTER_ACTIONS.pair:
        this.submitCode();
        break;
      case CLUSTER_ACTIONS.cancelPair:
        this.closeEnterCode();
        break;
      case CLUSTER_ACTIONS.unpair:
        this.runRowAction(clusterUnpair, event);
        break;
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
      this.handleKeydownEscape(event);
      return;
    }
    this.handleCodeInputKeydown(event);
  };

  private handleKeydownEscape(event: KeyboardEvent): void {
    if (this.#enterCode !== null) {
      event.preventDefault();
      this.closeEnterCode();
    } else if (this.#refusal !== null) {
      event.preventDefault();
      this.#refusal = null;
      this.requestRender();
    } else if (this.#admittingOpen) {
      event.preventDefault();
      if (this.#admittingEnded !== "") this.closeAdmitting();
      else this.cancelAdmitting();
    }
  }

  private handleCodeInputKeydown(event: KeyboardEvent): void {
    const target = event.target as HTMLInputElement;
    const inputs = this.ensureParts().codeInputs;
    const index = inputs.indexOf(target);
    if (index < 0) return;
    if (this.handleCodeInputEditKey(event, inputs, index, target)) return;
    if (event.key.length === 1 && /\D/.test(event.key)) event.preventDefault();
  }

  private handleCodeInputEditKey(
    event: KeyboardEvent,
    inputs: readonly HTMLInputElement[],
    index: number,
    target: HTMLInputElement
  ): boolean {
    if (this.handleBackspaceKey(event, inputs, index, target)) return true;
    if (event.key === "ArrowLeft" && index > 0) {
      event.preventDefault();
      inputs[index - 1]?.focus();
      return true;
    }
    if (event.key === "ArrowRight" && index < inputs.length - 1) {
      event.preventDefault();
      inputs[index + 1]?.focus();
      return true;
    }
    return false;
  }

  private handleBackspaceKey(
    event: KeyboardEvent,
    inputs: readonly HTMLInputElement[],
    index: number,
    target: HTMLInputElement
  ): boolean {
    if (event.key !== "Backspace" || target.value !== "" || index <= 0) return false;
    event.preventDefault();
    const previous = inputs[index - 1] as HTMLInputElement;
    previous.value = "";
    previous.focus();
    this.requestRender();
    return true;
  }

  private retryRead(): void {
    this.#error = null;
    this.requestRender();
    // issue 499: `Retry` is a fresh look — it re-arms the always-on look at
    // once (issue 509).
    requestRefresh(this, clusterScan);
  }

  /**
   * Run one cluster command and route its failure to the control that sent it
   * (`onFailure`, issue 515 — never a paragraph at the page foot).
   */
  private runAction(
    run: () => Promise<ClusterStateDto>,
    onFailure: (message: string) => void
  ): void {
    if (this.#busy) return;
    this.#busy = true;
    this.#rowError = null;
    this.#pairingError = "";
    this.requestRender();
    run().then(
      (dto) => {
        this.#busy = false;
        if (!this.isConnected) return;
        this.applyDto(dto);
        requestRefresh(this);
      },
      (error: unknown) => {
        this.#busy = false;
        if (!this.isConnected) return;
        onFailure(toErrorDto(error).message);
        this.requestRender();
      }
    );
  }

  /**
   * Run one row action and put its failure line under that row (issue 515);
   * an action with no row around it is a no-op.
   */
  private runRowAction(
    run: (deviceId: string) => Promise<ClusterStateDto>,
    event: Event
  ): void {
    const target = rowTargetFrom(event);
    if (target === null) return;
    this.runAction(
      () => run(target.deviceId),
      (message) => {
        this.#rowError = { ...target, message };
      }
    );
  }

  /** Close the admitting dialog locally — our own cancel is no reason line (issue 515). */
  private closeAdmitting(): void {
    this.#admittingOpen = false;
    this.#admittingEnded = "";
    this.#pairingError = "";
    this.requestRender();
  }

  /**
   * Cancel the running code session (issue 515): the dialog closes at once, so
   * the core's own `cancelled` outcome is not read back as a reason. A failed
   * command brings the dialog back with its failure line while the session
   * still runs on the core.
   */
  private cancelAdmitting(): void {
    this.closeAdmitting();
    this.runAction(
      () => clusterCancelPairing(),
      (message) => {
        this.#pairingError = message;
        this.#admittingOpen = (this.#dto?.pairing ?? null) !== null;
      }
    );
  }

  private openEnterCode(deviceId: string, opener: HTMLElement | null): void {
    const dto = this.#dto;
    if (dto === null) return;
    const peer = dto.nearby.find((entry) => entry.deviceId === deviceId) ?? null;
    if (peer === null || peer.paired) return;
    this.#enterCode = peer;
    this.#enterOpener = opener;
    this.#enterError = "";
    this.#pairingFailure = null;
    this.#enterCancelled = false;
    this.#enterBusy = false;
    this.#enterToken += 1;
    const parts = this.ensureParts();
    for (const input of parts.codeInputs) input.value = "";
    // Issue 810: attach the dialog and focus the first cell synchronously,
    // still inside the tap's user gesture — mobile browsers only raise the
    // soft keyboard for a focus() there, and requestRender() defers the
    // attach to a microtask. The render keeps the same persistent inputs, so
    // focus survives the first pass and a poll re-render leaves it alone.
    this.renderEnterCode(parts);
    parts.codeInputs[0]?.focus({ preventScroll: true });
    this.requestRender();
  }

  private closeEnterCode(): void {
    if (this.#enterCode === null) return;
    this.#enterToken += 1;
    this.#enterCode = null;
    this.#enterError = "";
    this.#enterCancelled = false;
    this.#enterBusy = false;
    this.requestRender();
    this.restoreEnterFocus();
  }

  /** Hand focus back to the control that opened `Enter the code` (issue 810). */
  private restoreEnterFocus(): void {
    const opener = this.#enterOpener;
    this.#enterOpener = null;
    if (opener !== null && opener.isConnected) opener.focus({ preventScroll: true });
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
        this.applyPairOutcome(peer, dto);
        requestRefresh(this);
      },
      () => {
        // issue 542: a command that could not run carries no `pairingOutcome` —
        // the explicit unknown reason opens the titled error dialog, never the
        // raw error text and never a bare `Pairing failed`.
        if (token !== this.#enterToken || !this.isConnected) return;
        this.#enterBusy = false;
        this.#enterCode = null;
        this.#enterError = "";
        this.#enterCancelled = false;
        this.#pairingFailure = {
          title: t("screens.cluster.enterCode.failed"),
          body: pairingFailureReasonText("unknown")
        };
        this.requestRender();
        requestRefresh(this);
      }
    );
  }

  /**
   * Read the pairing result from `pairingOutcome` (issue 515, issue 542) —
   * DSN-13 copy, never message text: `paired` closes the dialog, an
   * incompatible version opens the refusal dialog, a terminal failure (every
   * `failed` word, a joining-side refusal, and no outcome at all) opens the
   * titled error dialog with its named reason, and the code-mistake outcomes
   * (`wrong code` with the remaining attempts, `expired`, `cancelled`) stay
   * inline in the enter-code dialog.
   */
  private applyPairOutcome(peer: ClusterPeerDto, dto: ClusterStateDto): void {
    const outcome = dto.pairingOutcome ?? null;
    this.applyDto(dto);
    const refusal = refusalForOutcome(dto, peer.name, outcome);
    if (refusal !== null) {
      this.#enterCode = null;
      this.#enterError = "";
      this.#enterCancelled = false;
      this.#pairingFailure = null;
      this.#refusal = { ...refusal, footer: t("screens.cluster.refusal.footer") };
    } else if (outcome !== null && outcome.state === PAIRING_STATES.paired) {
      this.#enterCode = null;
      this.#enterError = "";
      this.#enterCancelled = false;
      this.#pairingFailure = null;
    } else {
      const failure = pairingFailureDialog(outcome, "joining");
      if (failure !== null || outcome === null) {
        this.#enterCode = null;
        this.#enterError = "";
        this.#enterCancelled = false;
        this.#pairingFailure = failure ?? {
          title: t("screens.cluster.enterCode.failed"),
          body: pairingFailureReasonText("unknown")
        };
      } else {
        this.#enterError = pairingOutcomeLine(outcome, "joining");
        this.#enterCancelled = outcome.state === PAIRING_STATES.cancelled;
      }
    }
    this.requestRender();
  }

  // ---- parts ----------------------------------------------------------------

  /** One wide caption row (issue 634): columnheader cells placed on the row's
   * grid areas — the caption and the cells share one track definition. */
  private createColumns(
    extraClass: string,
    cells: readonly { className: string; key: StringKey }[]
  ): HTMLDivElement {
    const row = document.createElement("div");
    row.className = extraClass === "" ? "sb-screen-cluster__columns" : `sb-screen-cluster__columns ${extraClass}`;
    row.setAttribute("role", "row");
    for (const cell of cells) {
      const header = document.createElement("span");
      header.className = `sb-screen-cluster__column ${cell.className}`;
      header.setAttribute("role", "columnheader");
      header.textContent = t(cell.key);
      row.append(header);
    }
    return row;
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

    // ---- the big cluster status head (issue 668) -------------------------
    const status = document.createElement("div");
    status.className = "sb-screen-cluster__status";
    status.hidden = true;
    const statusMark = document.createElement("span");
    statusMark.className = "sb-screen-cluster__status-mark";
    statusMark.setAttribute("aria-hidden", "true");
    const statusDot = document.createElement("span");
    statusDot.className = "sb-screen-cluster__status-dot";
    statusDot.hidden = true;
    const statusSpinner = createSpinner("sb-screen-cluster__status-spinner");
    statusSpinner.hidden = true;
    statusMark.append(statusDot, statusSpinner);
    const statusText = document.createElement("div");
    statusText.className = "sb-screen-cluster__status-text";
    const statusWord = document.createElement("span");
    statusWord.className = "sb-screen-cluster__status-word";
    statusWord.setAttribute("role", "status");
    statusWord.setAttribute("aria-live", "polite");
    const statusSub = document.createElement("div");
    statusSub.className = "sb-screen-cluster__status-sub";
    const statusCaption = document.createElement("span");
    statusCaption.className = "sb-screen-cluster__status-caption";
    statusCaption.hidden = true;
    const statusRole = document.createElement("span");
    statusRole.className = "sb-screen-cluster__status-role";
    statusRole.hidden = true;
    const statusChip = document.createElement("span");
    statusChip.className = "sb-screen-cluster__quorum-chip";
    statusChip.hidden = true;
    statusSub.append(statusCaption, statusRole, statusChip);
    statusText.append(statusWord, statusSub);
    status.append(statusMark, statusText);

    // ---- the notice band (CLU-12, CS-12) ---------------------------------
    const band = document.createElement("div");
    band.className = "sb-screen-cluster__band";
    const bandNotice = document.createElement("div");
    bandNotice.className = "sb-screen-cluster__notice";
    bandNotice.hidden = true;
    const bandDot = document.createElement("span");
    bandDot.className = "sb-screen-cluster__notice-dot";
    bandDot.setAttribute("aria-hidden", "true");
    const bandLabel = document.createElement("p");
    bandLabel.className = "sb-screen-cluster__notice-label";
    bandNotice.append(bandDot, bandLabel);
    // Issue 697: the band's resting status row — a second persistent sibling,
    // appended after the notice row in fixed order, so the band swaps words by
    // toggling `hidden` and never rebuilds its children.
    const bandResting = document.createElement("div");
    bandResting.className = "sb-screen-cluster__resting";
    bandResting.hidden = true;
    const restingDot = document.createElement("span");
    restingDot.className = "sb-screen-cluster__resting-dot";
    restingDot.setAttribute("aria-hidden", "true");
    const restingLabel = document.createElement("p");
    restingLabel.className = "sb-screen-cluster__resting-label";
    bandResting.append(restingDot, restingLabel);
    band.append(bandNotice, bandResting);

    // ---- the two device lists (issue 668, design comment §4) --------------
    const buildList = (
      labelKey: StringKey,
      listClass: string,
      columns: HTMLDivElement
    ): { section: HTMLElement; table: HTMLDivElement; columns: HTMLDivElement; list: HTMLUListElement } => {
      const section = document.createElement("section");
      section.className = "sb-screen-cluster__section";
      const head = document.createElement("div");
      head.className = "sb-screen-cluster__section-head";
      const label = document.createElement("sb-section-label") as SectionLabel;
      label.classList.add("sb-screen-cluster__label");
      label.applyProps({ label: t(labelKey) });
      head.append(label);
      const rule = document.createElement("div");
      rule.className = "sb-screen-cluster__rule";
      rule.setAttribute("aria-hidden", "true");
      const table = document.createElement("div");
      // The rounded card block is the shared `.sb-table-surface`
      // (ui/src/lib/tableSurface.css); the wide role="table" element is the
      // surface itself, never a second wrapper.
      table.className = "sb-screen-cluster__devices-table sb-table-surface";
      const list = document.createElement("ul");
      list.className = `sb-screen-cluster__list ${listClass}`;
      table.append(list);
      section.append(head, rule, table);
      return { section, table, columns, list };
    };
    const membersColumns = this.createColumns("sb-screen-cluster__members-columns", [
      { className: "sb-screen-cluster__column-device", key: "screens.cluster.columns.device" },
      { className: "sb-screen-cluster__column-role", key: "screens.cluster.columns.role" },
      { className: "sb-screen-cluster__column-connection", key: "screens.cluster.columns.connection" }
    ]);
    const members = buildList(
      "screens.cluster.sections.members",
      "sb-screen-cluster__members-list",
      membersColumns
    );
    const nonmembersColumns = this.createColumns("sb-screen-cluster__nonmembers-columns", [
      { className: "sb-screen-cluster__column-device", key: "screens.cluster.columns.device" },
      { className: "sb-screen-cluster__column-paired", key: "screens.cluster.columns.paired" },
      { className: "sb-screen-cluster__column-connection", key: "screens.cluster.columns.connection" }
    ]);
    const nonmembers = buildList(
      "screens.cluster.sections.notInCluster",
      "sb-screen-cluster__nonmembers-list",
      nonmembersColumns
    );
    // issue 512: the discovery status lines stay children of the
    // `Not in the cluster` section after the table (the slot of the empty
    // note, issue 668), never an item of the list; Cluster.css gives them the
    // rows' padding-block so the line sits in the row rhythm.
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
    nonmembers.section.append(nearbyEmpty, nearbyScan);

    // ---- Remembered: read-only sensors after Leases (issue 668 §4.3) ------
    const rememberedSection = document.createElement("section");
    rememberedSection.className = "sb-screen-cluster__section";
    const rememberedHead = document.createElement("div");
    rememberedHead.className = "sb-screen-cluster__section-head";
    const rememberedLabel = document.createElement("sb-section-label") as SectionLabel;
    rememberedLabel.classList.add("sb-screen-cluster__label");
    rememberedLabel.applyProps({ label: t("screens.cluster.sections.remembered") });
    rememberedHead.append(rememberedLabel);
    const rememberedRule = document.createElement("div");
    rememberedRule.className = "sb-screen-cluster__rule";
    rememberedRule.setAttribute("aria-hidden", "true");
    const rememberedList = document.createElement("ul");
    rememberedList.className = "sb-screen-cluster__list sb-screen-cluster__remembered-list";
    const rememberedTable = document.createElement("div");
    rememberedTable.className = "sb-screen-cluster__remembered-table sb-table-surface";
    rememberedTable.append(rememberedList);
    rememberedSection.append(rememberedHead, rememberedRule, rememberedTable);

    // ---- LEASES (CLU-15, CLU-19; CS-12) ----------------------------------
    const leasesSection = document.createElement("section");
    leasesSection.className = "sb-screen-cluster__section";
    const leasesLabel = document.createElement("sb-section-label") as SectionLabel;
    leasesLabel.classList.add("sb-screen-cluster__label");
    leasesLabel.applyProps({ label: t("screens.cluster.session.sections.leases") });
    const leasesRule = document.createElement("div");
    leasesRule.className = "sb-screen-cluster__rule";
    leasesRule.setAttribute("aria-hidden", "true");
    const leasesTable = document.createElement("div");
    leasesTable.className = "sb-screen-cluster__leases-table sb-table-surface";
    const leasesColumns = this.createColumns("sb-screen-cluster__lease-columns", [
      { className: "sb-screen-cluster__column-peripheral", key: "screens.cluster.session.lease.columns.peripheral" },
      { className: "sb-screen-cluster__column-owner", key: "screens.cluster.session.lease.columns.owner" },
      { className: "sb-screen-cluster__column-permit", key: "screens.cluster.session.lease.columns.permit" },
      { className: "sb-screen-cluster__column-lease-state", key: "screens.cluster.session.lease.columns.state" }
    ]);
    const leasesList = document.createElement("ul");
    leasesList.className = "sb-screen-cluster__leases";
    leasesTable.append(leasesList);
    const leasesEmpty = document.createElement("p");
    leasesEmpty.className = "sb-screen-cluster__session-empty";
    leasesEmpty.textContent = t("screens.cluster.session.lease.empty");
    leasesEmpty.hidden = true;
    leasesSection.append(leasesLabel, leasesRule, leasesTable, leasesEmpty);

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
    // issue 515: the last attempt's outcome under the code (remaining attempts,
    // cancel/refusal reason) and, beside it, a failed `cluster_cancel_pairing`.
    const pairingOutcome = document.createElement("p");
    pairingOutcome.className =
      "sb-screen-cluster__dialog-error sb-screen-cluster__pairing-outcome";
    pairingOutcome.setAttribute("role", "alert");
    pairingOutcome.hidden = true;
    const pairingError = document.createElement("p");
    pairingError.className = "sb-screen-cluster__dialog-error sb-screen-cluster__pairing-error";
    pairingError.setAttribute("role", "alert");
    pairingError.hidden = true;
    pairingBody.append(pairingCode, pairingOutcome, pairingCaption, pairingTrust, pairingError);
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

    // ---- failed pairing: the shared titled error dialog (issue 542) -------
    const failureDialog = document.createElement("sb-error-dialog") as ErrorDialog;

    this.#parts = {
      header,
      body,
      block,
      sections,
      loading,
      errorBlock,
      errorView,
      permissionJump,
      status,
      statusDot,
      statusSpinner,
      statusWord,
      statusSub,
      statusCaption,
      statusRole,
      statusChip,
      band,
      bandNotice,
      bandDot,
      bandLabel,
      bandResting,
      restingLabel,
      membersSection: members.section,
      membersTable: members.table,
      membersColumns: members.columns,
      membersList: members.list,
      nonmembersSection: nonmembers.section,
      nonmembersTable: nonmembers.table,
      nonmembersColumns: nonmembers.columns,
      nonmembersList: nonmembers.list,
      nearbyEmpty,
      nearbyScan,
      leasesSection,
      leasesTable,
      leasesColumns,
      leasesList,
      leasesEmpty,
      rememberedSection,
      rememberedList,
      compactPair,
      pairingShell,
      pairingForm,
      pairingCode,
      pairingCaption,
      pairingOutcome,
      pairingError,
      codeShell,
      codeForm,
      codeBody,
      codeCells,
      codeInputs,
      codeError,
      refusalShell,
      refusalForm,
      refusalBody,
      refusalFooter,
      failureDialog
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
  screen.dataset.route = ctx.route;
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
