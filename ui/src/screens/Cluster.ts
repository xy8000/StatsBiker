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
// `cluster_state()` at 1 Hz (`CLUSTER_POLL_MS = 1000`), one request at a time;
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
  type ClusterPairingOutcomeDto,
  type ClusterPeerDto,
  type ClusterRefusedPeerDto,
  type ClusterReplicationDto,
  type ClusterSessionDto,
  type ClusterSessionKnownDto,
  type ClusterSessionLeaseDto,
  type ClusterSessionMemberDto,
  type ClusterSessionQuorumDto,
  type ClusterStateDto,
  type ErrorDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { ErrorDialog } from "../lib/errorDialog";
import { formatClockTime, formatClockTimeSeconds } from "../lib/format";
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
  closePairing: "clusterClosePairing",
  closeFailure: "clusterCloseFailure",
  openPermissions: "clusterOpenPermissions"
} as const;

/** The six `WHAT TRUST MEANS` statements in the plan §4.1 order. */
export const TRUST_KEYS: readonly StringKey[] = [
  "screens.cluster.trust.grant",
  "screens.cluster.trust.only",
  "screens.cluster.trust.pin",
  "screens.cluster.trust.unpair",
  "screens.cluster.trust.lan",
  // CLU-23: DSN-10 is approved, so the trust block states the replication
  // truth (it replaces the MVP sentence `screens.cluster.trust.mvp`).
  "screens.cluster.trust.replication"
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

// ---- session block (CS-12; CLU-03, CLU-06, CLU-07, CLU-12, CLU-15, CLU-19) --

const SESSION_ROLE_KEYS: Readonly<Record<string, StringKey>> = {
  main: "screens.cluster.session.roles.main",
  mirrored: "screens.cluster.session.roles.mirrored",
  joining: "screens.cluster.session.roles.joining",
  lost: "screens.cluster.session.roles.lost",
  displayOnly: "screens.cluster.session.roles.displayOnly"
};

/** The role word of a member row or of this device (`main` -> `Main`). */
export function roleWord(role: string): string {
  const key = SESSION_ROLE_KEYS[role];
  return key === undefined ? role : t(key);
}

const PRESENCE_KEYS: Readonly<Record<string, StringKey>> = {
  current: "screens.cluster.session.presence.current",
  silent: "screens.cluster.session.presence.silent",
  lost: "screens.cluster.session.presence.lost"
};

/** The presence word of a member row; an unknown word prints as-is. */
export function presenceWord(presence: string): string {
  const key = PRESENCE_KEYS[presence];
  return key === undefined ? presence : t(key);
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

const DEVICE_KIND_KEYS: Readonly<Record<string, StringKey>> = {
  trainer: "screens.preRideCheck.deviceRole.control",
  control: "screens.preRideCheck.deviceRole.control",
  power: "screens.preRideCheck.deviceRole.power",
  cadence: "screens.preRideCheck.deviceRole.cadence",
  heart_rate: "screens.preRideCheck.deviceRole.heartRate",
  heartRate: "screens.preRideCheck.deviceRole.heartRate",
  speed: "screens.preRideCheck.deviceRole.speed"
};

/** The peripheral kind / remembered role word (`trainer` -> `Trainer`). */
export function deviceKindWord(kind: string): string {
  const key = DEVICE_KIND_KEYS[kind];
  return key === undefined ? kind : t(key);
}

/** The owned kinds of a member row (`Trainer, Heart rate`); `—` when none. */
export function ownsText(owns: readonly string[]): string {
  if (owns.length === 0) return t("screens.cluster.replication.never");
  return owns.map(deviceKindWord).join(", ");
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

// ---- CLU-23 replication words (DSN-10 REPLICATION block) -------------------

/** The DSN-10 state word of `replication.state`; an unknown word is printed unchanged. */
const REPLICATION_STATE_KEYS: Readonly<Record<string, StringKey>> = {
  current: "screens.cluster.replication.states.current",
  pending: "screens.cluster.replication.states.pending",
  stale: "screens.cluster.replication.states.stale",
  blocked: "screens.cluster.replication.states.blocked"
};

export function replicationStateWord(state: string | null | undefined): string {
  const word = String(state ?? "").trim();
  const key = REPLICATION_STATE_KEYS[word];
  return key === undefined ? word : t(key);
}

/** `<n> pending` — PLT-05's count word, never an error state. */
export function pendingCountText(count: number | null | undefined): string {
  const value = typeof count === "number" && Number.isFinite(count) ? Math.max(0, Math.round(count)) : 0;
  return `${value} ${t("screens.cluster.replication.pending")}`;
}

/**
 * `10:42:07` — the convergence clock alone, from
 * `replication.lastConvergedAtMs` (24-hour clock; `—` while the peer never
 * converged). DSN-10 draws `0.2 s ago`; the DTO carries an instant, so the
 * table prints the clock under the LAST CONVERGED column caption.
 */
export function lastConvergedClockText(replication: ClusterReplicationDto | null | undefined): string {
  const at = replication?.lastConvergedAtMs ?? null;
  const clock = at === null ? "" : formatClockTimeSeconds(at);
  return clock === "" ? t("screens.cluster.replication.never") : clock;
}

/** `LAST CONVERGED 10:42:07` — the compact meta line carries the caption word too. */
export function lastConvergedText(replication: ClusterReplicationDto | null | undefined): string {
  return `${t("screens.cluster.replication.lastConverged")} ${lastConvergedClockText(replication)}`;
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

/** `refused — not in the trust list · asked 12:34` — the refusal note on a row (CLU-02). */
export function refusalNoteText(peer: ClusterRefusedPeerDto): string {
  const asked = `${t("screens.cluster.words.asked")} ${formatClockTime(peer.askedAtMs)}`;
  const word = t("screens.cluster.words.refused");
  const join = t("screens.cluster.words.join");
  return peer.reason === ""
    ? `${word}${join}${asked}`
    : `${word} — ${peer.reason}${join}${asked}`;
}

/** The state word of a NEARBY row: a pairing keeps its state, a refusal reason stands alone. */
export function nearbyStateWord(peer: ClusterPeerDto): string {
  if (peer.paired) {
    return peer.connected
      ? t("screens.cluster.words.connected")
      : t("screens.cluster.words.notReachable");
  }
  if (typeof peer.refusedReason === "string" && peer.refusedReason !== "") {
    return peer.refusedReason;
  }
  return t("screens.cluster.words.nearby");
}

/**
 * What a NEARBY row offers: `pair` (discovered, or refused-only — entering a
 * new code is the path forward, CLU-02 issue 544), `connect` (paired, offline)
 * or none.
 */
export function nearbyAction(peer: ClusterPeerDto): "pair" | "connect" | "" {
  if (!peer.paired) return "pair";
  return peer.connected ? "" : "connect";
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
 */
export function pairingFailureDialog(
  outcome: ClusterPairingOutcomeDto | null
): { title: string; body: string } | null {
  if (outcome === null) return null;
  if (outcome.state === PAIRING_STATES.failed) {
    return {
      title: t("screens.cluster.enterCode.failed"),
      body: pairingFailureReasonText(outcome.reason)
    };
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
  thisSection: HTMLElement;
  thisList: HTMLUListElement;
  nearbySection: HTMLElement;
  nearbyList: HTMLUListElement;
  nearbyEmpty: HTMLParagraphElement;
  nearbyScan: HTMLParagraphElement;
  pairedSection: HTMLElement;
  pairedList: HTMLUListElement;
  replicationSection: HTMLElement;
  replicationList: HTMLUListElement;
  replicationCaption: HTMLParagraphElement;
  replicationEmpty: HTMLParagraphElement;
  refusedSection: HTMLElement;
  refusedList: HTMLUListElement;
  trustSection: HTMLElement;
  trustList: HTMLUListElement;
  sessionEmpty: HTMLParagraphElement;
  band: HTMLDivElement;
  bandNotice: HTMLDivElement;
  bandDot: HTMLSpanElement;
  bandLabel: HTMLParagraphElement;
  membersSection: HTMLElement;
  membersList: HTMLUListElement;
  quorumSection: HTMLElement;
  quorumChip: HTMLSpanElement;
  quorumState: HTMLSpanElement;
  quorumRole: HTMLParagraphElement;
  quorumReconnect: HTMLParagraphElement;
  leasesSection: HTMLElement;
  leasesList: HTMLUListElement;
  leasesEmpty: HTMLParagraphElement;
  knownSection: HTMLElement;
  knownList: HTMLUListElement;
  knownEmpty: HTMLParagraphElement;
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
  #error: ErrorDto | null = null;
  #busy = false;
  #enterCode: ClusterPeerDto | null = null;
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
  #pairingFailure: { title: string; body: string } | null = null;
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
  get pairingFailure(): { title: string; body: string } | null {
    return this.#pairingFailure;
  }

  /** Accept one `cluster_state()` answer (tests call it directly too). */
  applyState(dto: ClusterStateDto): void {
    this.applyDto(dto);
  }

  /** Take a fresh DTO: the read error clears and the admitting session follows it. */
  private applyDto(dto: ClusterStateDto): void {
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
        ? pairingFailureDialog(outcome)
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
    this.renderThis(parts, dto);
    this.renderNearby(parts, dto);
    this.renderPaired(parts, dto);
    this.renderReplication(parts, dto);
    // CLU-02 (issue 544): a refusal beside a pairing is a note on the paired
    // row, so only a refused-only entry gets a REFUSED row and section.
    const refusedPeers = refusedOnlyPeers(dto);
    this.renderRefused(parts, dto, refusedPeers);

    // CS-12: the session block (notice band + MEMBERS / QUORUM / LEASES /
    // KNOWN) sits above REPLICATION in the DSN-10 order and is attached only
    // while a session runs; without one the screen states the empty state.
    const session = dto.session ?? null;
    if (session !== null) this.renderSession(parts, session);

    // "Rendered only when non-empty": the REFUSED block is attached only
    // while the list has rows (the skill's optional-block rule).
    const blocks: HTMLElement[] = [];
    if (session !== null) {
      blocks.push(
        parts.band,
        parts.membersSection,
        parts.quorumSection,
        parts.leasesSection,
        parts.knownSection
      );
    } else {
      blocks.push(parts.sessionEmpty);
    }
    blocks.push(
      parts.thisSection,
      parts.nearbySection,
      parts.pairedSection,
      parts.replicationSection
    );
    if (refusedPeers.length > 0) blocks.push(parts.refusedSection);
    blocks.push(parts.trustSection);
    parts.sections.replaceChildren(...blocks);
  }

  // ---- session block (CS-12) ------------------------------------------------

  /** The session sections and the 56 px notice band, from `ClusterSessionDto`. */
  private renderSession(parts: ClusterParts, session: ClusterSessionDto): void {
    this.renderBand(parts, session);
    this.renderMembers(parts, session);
    this.renderQuorum(parts, session);
    this.renderLeases(parts, session);
    this.renderKnown(parts, session);
  }

  /** CLU-12: the reserved 56 px band holds one notice (or none) — never a stack. */
  private renderBand(parts: ClusterParts, session: ClusterSessionDto): void {
    const notice = session.notice ?? null;
    parts.band.dataset.notice = notice === null ? "" : notice.kind;
    parts.bandNotice.hidden = notice === null;
    if (notice === null) {
      parts.bandLabel.textContent = "";
      return;
    }
    parts.bandNotice.dataset.kind = notice.kind;
    parts.bandNotice.dataset.severity = notice.severity;
    parts.bandLabel.textContent = noticeText(notice.kind);
  }

  /** CLU-03: one row per member — the role word, presence and transport. */
  private renderMembers(parts: ClusterParts, session: ClusterSessionDto): void {
    const members = session.members;
    const signature = [
      this.#wide ? "wide" : "compact",
      ...members.map((member) =>
        [
          member.deviceId,
          member.name,
          member.platform,
          member.role,
          member.presence,
          member.transport,
          member.owns.join(","),
          member.displayOnly ? 1 : 0
        ].join("|")
      )
    ].join("\n");
    if (parts.membersList.dataset.signature === signature) return;
    parts.membersList.dataset.signature = signature;
    parts.membersList.replaceChildren(...members.map((member) => this.createMemberRow(member)));
  }

  private createMemberRow(member: ClusterSessionMemberDto): HTMLLIElement {
    const join = t("screens.cluster.words.join");
    const role = roleWord(member.role);
    const transport = transportWord(member.transport);
    const presence = presenceWord(member.presence);
    return this.buildRow({
      deviceId: member.deviceId,
      kind: "member",
      wide: {
        name: member.name,
        role,
        owns: ownsText(member.owns),
        controls: transport,
        fence: "",
        state: presence
      },
      phone: {
        name: member.name,
        meta: [member.platform, role, transport].join(join),
        state: presence
      },
      actions: []
    });
  }

  /** CLU-06: the quorum chip, the no-quorum word, this device's role, the drop
   * rule's `reconnecting cluster` word and the CLU-20 `STORE —` line. */
  private renderQuorum(parts: ClusterParts, session: ClusterSessionDto): void {
    const quorum = session.quorum;
    parts.quorumChip.textContent = quorumChipText(quorum);
    parts.quorumChip.dataset.held = quorum.held ? "true" : "false";
    parts.quorumChip.dataset.pair = quorum.pair ? "true" : "false";
    parts.quorumState.textContent = t(
      quorum.held
        ? "screens.cluster.session.quorum.held"
        : "screens.cluster.session.quorum.noQuorum"
    );
    parts.quorumState.dataset.held = quorum.held ? "true" : "false";
    parts.quorumRole.textContent = [
      t("screens.cluster.session.roleLead"),
      roleWord(session.role)
    ].join(t("screens.cluster.words.join"));
    parts.quorumReconnect.hidden = !session.reconnecting;
    parts.quorumReconnect.textContent = session.reconnecting
      ? t("screens.cluster.session.reconnecting")
      : "";
  }

  /** CLU-15 / CLU-19: the peripheral inventory with score bars, owner +
   * capability, the on-demand permit (fence, TTL) and the row state. */
  private renderLeases(parts: ClusterParts, session: ClusterSessionDto): void {
    const leases = session.leases;
    parts.leasesEmpty.hidden = leases.length > 0;
    parts.leasesList.hidden = leases.length === 0;
    const signature = [
      this.#wide ? "wide" : "compact",
      ...leases.map((lease) => leaseSignature(lease))
    ].join("\n");
    if (parts.leasesList.dataset.signature === signature) return;
    parts.leasesList.dataset.signature = signature;
    parts.leasesList.replaceChildren(...leases.map((lease) => this.createLeaseRow(lease)));
  }

  private createLeaseRow(lease: ClusterSessionLeaseDto): HTMLLIElement {
    const join = t("screens.cluster.words.join");
    const item = document.createElement("li");
    item.className = "sb-screen-cluster__lease";
    item.dataset.kind = "lease";
    item.dataset.peripheralId = lease.peripheralId;
    item.dataset.state = lease.state;

    const row = document.createElement("div");
    row.className = "sb-screen-cluster__lease-row";

    const name = document.createElement("span");
    name.className = "sb-screen-cluster__lease-name";
    name.textContent = lease.name;

    const bars = document.createElement("span");
    bars.className = "sb-screen-cluster__bars";
    bars.dataset.score = String(lease.score);
    bars.setAttribute("role", "img");
    bars.setAttribute(
      "aria-label",
      [
        t("screens.cluster.session.scoreLabel"),
        String(lease.score),
        t("screens.cluster.session.scoreOutOf")
      ].join(" ")
    );
    for (let index = 0; index < 3; index += 1) {
      const bar = document.createElement("span");
      bar.className = "sb-screen-cluster__bar";
      bar.dataset.lit = index < lease.score ? "true" : "false";
      bars.append(bar);
    }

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

    row.append(name, bars, owner, permit, state);
    item.append(row);
    return item;
  }

  /** Q66 = b: the remembered device list, read-only — names, roles, priority,
   * no control and no score (the DTO carries neither). */
  private renderKnown(parts: ClusterParts, session: ClusterSessionDto): void {
    const known = session.known;
    parts.knownEmpty.hidden = known.length > 0;
    parts.knownList.hidden = known.length === 0;
    const signature = [
      this.#wide ? "wide" : "compact",
      ...known.map((entry) =>
        [
          entry.deviceId,
          entry.name,
          entry.role,
          entry.priority ?? "",
          entry.rememberedByDeviceId,
          entry.rememberedByDeviceName
        ].join("|")
      )
    ].join("\n");
    if (parts.knownList.dataset.signature === signature) return;
    parts.knownList.dataset.signature = signature;
    parts.knownList.replaceChildren(...known.map((entry) => this.createKnownRow(entry)));
  }

  /** One read-only `KNOWN` row: name, role word, the source-priority rank when
   * the role has one (CLU-15 reports `null` for `control`), and the member
   * whose remembered list carries it. No control affordance, no score. */
  private createKnownRow(known: ClusterSessionKnownDto): HTMLLIElement {
    const join = t("screens.cluster.words.join");
    const role = deviceKindWord(known.role);
    const priority =
      known.priority === null
        ? ""
        : `${t("screens.cluster.session.known.priority")} ${known.priority}`;
    const remembered = `${t("screens.cluster.session.known.rememberedBy")} ${known.rememberedByDeviceName}`;
    const meta = [role, priority, remembered].filter((part) => part !== "").join(join);
    return this.buildRow({
      deviceId: known.deviceId,
      kind: "known",
      wide: {
        name: known.name,
        role,
        owns: "",
        controls: "",
        fence: priority,
        state: remembered
      },
      phone: {
        name: known.name,
        meta,
        state: ""
      },
      actions: []
    });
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
    if (parts.thisList.dataset.signature === signature) return;
    parts.thisList.dataset.signature = signature;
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
      ),
      this.rowErrorSignature("nearby")
    ].join("\n");
    if (parts.nearbyList.dataset.signature === signature) return;
    parts.nearbyList.dataset.signature = signature;
    const items: HTMLLIElement[] = [];
    for (const peer of peers) {
      items.push(this.createNearbyRow(peer));
      const failure = this.rowFailure("nearby", peer.deviceId);
      if (failure !== null) items.push(failure);
    }
    parts.nearbyList.replaceChildren(...items);
  }

  private createNearbyRow(peer: ClusterPeerDto): HTMLLIElement {
    const state = nearbyStateWord(peer);
    const action = nearbyAction(peer);
    const actions: RowActionSpec[] = [];
    if (action === "pair") {
      actions.push({ label: t("screens.cluster.actions.pair"), action: CLUSTER_ACTIONS.openPair });
    } else if (action === "connect") {
      actions.push({
        label: t("screens.cluster.actions.connect"),
        action: CLUSTER_ACTIONS.connect
      });
    }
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
      ...peers.map((peer) => {
        // CLU-02 (issue 544): a refusal beside the pairing is a note on this
        // row, so its reason and time are part of the signature too.
        const note = refusalNoteFor(dto, peer.deviceId);
        const noteKey = note === null ? "" : `${note.reason}|${note.askedAtMs}`;
        return `${peer.deviceId}|${peer.name}|${peer.platform}|${peer.pairedAtMs}|${
          peer.keyPinned ? 1 : 0
        }|${peer.connected ? 1 : 0}|${peer.lastSeenAgeMs ?? ""}|${noteKey}`;
      }),
      this.rowErrorSignature("paired")
    ].join("\n");
    if (parts.pairedList.dataset.signature === signature) return;
    parts.pairedList.dataset.signature = signature;
    const items: HTMLLIElement[] = [];
    for (const peer of peers) {
      items.push(this.createPairedRow(peer, refusalNoteFor(dto, peer.deviceId)));
      const failure = this.rowFailure("paired", peer.deviceId);
      if (failure !== null) items.push(failure);
    }
    parts.pairedList.replaceChildren(...items);
  }

  /** The signature part of the inline row failure, "" while it is on another list (issue 515). */
  private rowErrorSignature(kind: string): string {
    const error = this.#rowError;
    return error !== null && error.kind === kind ? `!${error.deviceId}|${error.message}` : "";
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

  private createPairedRow(
    peer: ClusterPairedPeerDto,
    note: ClusterRefusedPeerDto | null
  ): HTMLLIElement {
    const reachable = isReachable(peer);
    const state = reachable
      ? t("screens.cluster.words.connected")
      : t("screens.cluster.words.notReachable");
    const baseMeta = pairedMeta(peer);
    // CLU-02 (issue 544): a refusal never demotes the paired row — it stays a
    // note beside the pairing, so `Unpair` keeps its row and the state word
    // stays the pairing's own.
    const meta =
      note === null
        ? baseMeta
        : `${baseMeta}${t("screens.cluster.words.join")}${refusalNoteText(note)}`;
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

  /**
   * CLU-23 / DSN-10 REPLICATION block: one row per paired peer carrying the
   * state word, the pending count and the last convergence, and the honest
   * empty note while nothing is paired. A newer scalar applies silently:
   * there is no replaced-value line (plan §10.12).
   */
  private renderReplication(parts: ClusterParts, dto: ClusterStateDto): void {
    const peers = dto.paired;
    parts.replicationCaption.hidden = !this.#wide || peers.length === 0;
    parts.replicationEmpty.hidden = peers.length > 0;
    parts.replicationList.hidden = peers.length === 0;

    const signature = [
      this.#wide ? "wide" : "compact",
      ...peers.map((peer) => {
        const replication = peer.replication;
        const hlc = replication.lastHlc;
        const hlcKey =
          hlc === null ? "" : `${hlc.physMs}|${hlc.logical}|${hlc.deviceShortId}`;
        return [
          peer.deviceId,
          peer.name,
          peer.platform,
          replication.state,
          replication.pendingCount,
          replication.lastConvergedAtMs ?? "",
          hlcKey
        ].join("|");
      })
    ].join("\n");
    if (parts.replicationList.dataset.signature === signature) return;
    parts.replicationList.dataset.signature = signature;
    parts.replicationList.replaceChildren(
      ...peers.map((peer) => this.createReplicationRow(peer))
    );
  }

  private createReplicationRow(peer: ClusterPairedPeerDto): HTMLLIElement {
    const replication = peer.replication;
    const state = replicationStateWord(replication.state);
    const converged = lastConvergedText(replication);
    const convergedClock = lastConvergedClockText(replication);
    const pending = pendingCountText(replication.pendingCount);
    return this.buildRow({
      deviceId: peer.deviceId,
      kind: "replication",
      wide: {
        name: peer.name,
        role: peer.platform,
        // The barer `owns` cell is the bare 24-hour clock under the section's
        // `LAST CONVERGED · PENDING · STATE` caption (DSN-10's table keeps the
        // column ~150 px wide; the labelled form wraps at 1200).
        owns: convergedClock,
        controls: pending,
        fence: "",
        state
      },
      phone: {
        name: peer.name,
        // The compact meta carries the same convergence clock and count as the
        // wide cells without the platform (the PAIRED DEVICES row above names
        // it), so the line stays on one line at 390 px (NFR-63 row rhythm).
        meta: [converged, pending].join(t("screens.cluster.words.join")),
        state
      },
      actions: []
    });
  }

  private renderRefused(
    parts: ClusterParts,
    dto: ClusterStateDto,
    peers: readonly ClusterRefusedPeerDto[]
  ): void {
    const nearbyIds = new Set(dto.nearby.map((peer) => peer.deviceId));
    const signature = [
      this.#wide ? "wide" : "compact",
      ...peers.map(
        (peer) =>
          `${peer.deviceId}|${peer.name}|${peer.platform}|${peer.askedAtMs}|${peer.reason}|${
            nearbyIds.has(peer.deviceId) ? 1 : 0
          }`
      ),
      this.rowErrorSignature("refused")
    ].join("\n");
    if (parts.refusedList.dataset.signature === signature) return;
    parts.refusedList.dataset.signature = signature;
    const items: HTMLLIElement[] = [];
    for (const peer of peers) {
      items.push(this.createRefusedRow(peer, nearbyIds.has(peer.deviceId)));
      const failure = this.rowFailure("refused", peer.deviceId);
      if (failure !== null) items.push(failure);
    }
    parts.refusedList.replaceChildren(...items);
  }

  private createRefusedRow(peer: ClusterRefusedPeerDto, nearby: boolean): HTMLLIElement {
    const asked = `${t("screens.cluster.words.asked")} ${formatClockTime(peer.askedAtMs)}`;
    // CLU-02 (issue 544): every refused row can be undone through the existing
    // `cluster_unpair` command (`Forget` — the peer was never trusted), and a
    // peer that is nearby offers `Pair…` again so the row is never a dead end.
    const actions: RowActionSpec[] = [];
    if (nearby) {
      actions.push({
        label: t("screens.cluster.actions.pair"),
        action: CLUSTER_ACTIONS.openPair
      });
    }
    actions.push({ label: t("screens.cluster.actions.forget"), action: CLUSTER_ACTIONS.unpair });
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
      actions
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
    item.dataset.kind = spec.kind;
    if (spec.deviceId !== "") item.dataset.deviceId = spec.deviceId;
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
      parts.failureDialog.applyProps({
        title: failure.title,
        body: failure.body,
        note: "",
        primaryLabel: t("screens.cluster.actions.close"),
        primaryName: CLUSTER_ACTIONS.closeFailure,
        secondaryLabel: "",
        secondaryName: "",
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
      case CLUSTER_ACTIONS.openPair: {
        const target = rowTargetFrom(event);
        if (target !== null) this.openEnterCode(target.deviceId);
        break;
      }
      case CLUSTER_ACTIONS.pair:
        this.submitCode();
        break;
      case CLUSTER_ACTIONS.cancelPair:
        this.closeEnterCode();
        break;
      case CLUSTER_ACTIONS.connect:
        this.runRowAction(clusterConnect, event);
        break;
      case CLUSTER_ACTIONS.disconnect:
        this.runRowAction(clusterDisconnect, event);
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

  private openEnterCode(deviceId: string): void {
    const dto = this.#dto;
    if (dto === null) return;
    const peer = dto.nearby.find((entry) => entry.deviceId === deviceId) ?? null;
    if (peer === null || nearbyAction(peer) !== "pair") return;
    this.#enterCode = peer;
    this.#enterError = "";
    this.#pairingFailure = null;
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
      const failure = pairingFailureDialog(outcome);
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
    // CLU-23 / DSN-10 REPLICATION section: the honest empty note and the HLC
    // line sit in the section slot after the list (the NEARBY empty-note
    // pattern, issue 512), never as list items.
    const replicationParts = this.createSection(
      "screens.cluster.sections.replication",
      "sb-screen-cluster__list sb-screen-cluster__replication-list"
    );
    const replicationEmpty = document.createElement("p");
    replicationEmpty.className = "sb-screen-cluster__replicated-empty";
    replicationEmpty.textContent = t("screens.cluster.replication.empty");
    replicationEmpty.hidden = true;
    // The wide table's column caption (DSN-10 `LAST CONVERGED / PENDING /
    // STATE`); the compact rows carry the words in their meta line.
    const replicationCaption = document.createElement("p");
    replicationCaption.className = "sb-screen-cluster__replication-caption";
    replicationCaption.textContent = t("screens.cluster.replication.caption");
    replicationCaption.hidden = true;
    replicationParts.list.before(replicationCaption);
    replicationParts.section.append(replicationEmpty);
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

    // ---- session block (CS-12): the 56 px notice band and the MEMBERS /
    // QUORUM / LEASES / KNOWN sections above REPLICATION (DSN-10 order) ----
    const sessionEmpty = document.createElement("p");
    sessionEmpty.className = "sb-screen-cluster__session-empty";
    sessionEmpty.textContent = t("screens.cluster.session.empty");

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
    band.append(bandNotice);

    const membersParts = this.createSection(
      "screens.cluster.session.sections.members",
      "sb-screen-cluster__list sb-screen-cluster__members-list"
    );

    const quorumSection = document.createElement("section");
    quorumSection.className = "sb-screen-cluster__section";
    const quorumLabel = document.createElement("sb-section-label") as SectionLabel;
    quorumLabel.classList.add("sb-screen-cluster__label");
    quorumLabel.applyProps({ label: t("screens.cluster.session.sections.quorum") });
    const quorumRule = document.createElement("div");
    quorumRule.className = "sb-screen-cluster__rule";
    quorumRule.setAttribute("aria-hidden", "true");
    const quorumBlock = document.createElement("div");
    quorumBlock.className = "sb-screen-cluster__quorum";
    const quorumRow = document.createElement("div");
    quorumRow.className = "sb-screen-cluster__quorum-row";
    const quorumChip = document.createElement("span");
    quorumChip.className = "sb-screen-cluster__quorum-chip";
    const quorumState = document.createElement("span");
    quorumState.className = "sb-screen-cluster__quorum-state";
    quorumRow.append(quorumChip, quorumState);
    const quorumRole = document.createElement("p");
    quorumRole.className = "sb-screen-cluster__quorum-role";
    const quorumReconnect = document.createElement("p");
    quorumReconnect.className = "sb-screen-cluster__quorum-reconnect";
    quorumReconnect.hidden = true;
    const quorumStore = document.createElement("p");
    quorumStore.className = "sb-screen-cluster__store";
    quorumStore.textContent = t("screens.cluster.session.store");
    quorumBlock.append(quorumRow, quorumRole, quorumReconnect, quorumStore);
    quorumSection.append(quorumLabel, quorumRule, quorumBlock);

    const leasesParts = this.createSection(
      "screens.cluster.session.sections.leases",
      "sb-screen-cluster__leases"
    );
    const leasesEmpty = document.createElement("p");
    leasesEmpty.className = "sb-screen-cluster__session-empty";
    leasesEmpty.textContent = t("screens.cluster.session.lease.empty");
    leasesEmpty.hidden = true;
    leasesParts.section.append(leasesEmpty);

    const knownParts = this.createSection(
      "screens.cluster.session.sections.known",
      "sb-screen-cluster__list sb-screen-cluster__known-list"
    );
    const knownEmpty = document.createElement("p");
    knownEmpty.className = "sb-screen-cluster__session-empty";
    knownEmpty.textContent = t("screens.cluster.session.known.empty");
    knownEmpty.hidden = true;
    knownParts.section.append(knownEmpty);

    this.#parts = {
      header,
      body,
      block,
      sections,
      loading,
      errorBlock,
      errorView,
      permissionJump,
      thisSection: thisParts.section,
      thisList: thisParts.list,
      nearbySection: nearbyParts.section,
      nearbyList: nearbyParts.list,
      nearbyEmpty,
      nearbyScan,
      pairedSection: pairedParts.section,
      pairedList: pairedParts.list,
      replicationSection: replicationParts.section,
      replicationList: replicationParts.list,
      replicationEmpty,
      replicationCaption,
      refusedSection: refusedParts.section,
      refusedList: refusedParts.list,
      trustSection: trustParts.section,
      trustList: trustParts.list as HTMLUListElement,
      sessionEmpty,
      band,
      bandNotice,
      bandDot,
      bandLabel,
      membersSection: membersParts.section,
      membersList: membersParts.list,
      quorumSection,
      quorumChip,
      quorumState,
      quorumRole,
      quorumReconnect,
      leasesSection: leasesParts.section,
      leasesList: leasesParts.list,
      leasesEmpty,
      knownSection: knownParts.section,
      knownList: knownParts.list,
      knownEmpty,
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
