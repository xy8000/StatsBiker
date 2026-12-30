// Cluster-Session CS-13: the ride's cluster surfaces — the topbar role/state
// slot, the bottom-bar peripheral chips with score, capability word and
// `via <device>`, the cluster notices of the reserved rail and the
// acknowledgement rule of a control pressed on a non-Main (CLU-10, CLU-12,
// CLU-19, PLT-03, NFR-27, NFR-50).
//
// Everything here reads the `session` block of `ClusterStateDto` (the shell's
// 1 Hz read, plan §4.6): the role word, the membership table, the peripheral
// inventory with owner, active permit, score, capability and the proxy path,
// the drop-rule flag and the newest notice. No weight, no reach, no rating:
// the DTO carries none and nothing here derives one (NFR-55).
//
// The five role/state slot words (CS-13 scope): `Main`, `Mirrored · <device>
// leads`, `Main · no write`, `Record only`, `reconnecting cluster`. Every
// member shows the same workout layout with every control — there is no
// read-only mirror and no `Take over` (Q16 = c, Q18 = c, Q65 = a): a control
// pressed on a non-Main spins until the Main acknowledges it and falls back to
// one quiet `not applied` notice after [ACK_TIMEOUT_MS] (PLT-03).
import { DeviceChip } from "../../components/DeviceChip";
import type { NoticeTone } from "../../components/NoticeBadge";
import type { ControlMode } from "../../components/SegmentedControl";
import { t, type StringKey } from "../../copy/strings";
import type {
  ClusterSessionDto,
  ClusterSessionLeaseDto,
  SessionStateDto
} from "../../ipc";
import { setHiddenIfChanged } from "../../lib/element";
import { WORKOUT_ACTIONS } from "./actions";
import type { WideParts } from "./parts";
import { modeOf } from "./readouts";

/** The acknowledgement budget of a control pressed on a non-Main (PLT-03, CLU-10). */
export const ACK_TIMEOUT_MS = 5000;

/** The scale bounds the step intent is clamped to (WKT-29, 50…200 %). */
export const SCALE_MIN_PERCENT = 50;
export const SCALE_MAX_PERCENT = 200;

// ---- role / state slot -----------------------------------------------------

/** The session roles that are not the leading member (Plan §4.6 words). */
const NON_MAIN_ROLES: readonly string[] = ["mirrored", "joining", "lost", "displayOnly"];

/** True while the role word names a member other than the Main. */
export function isNonMainRole(role: string | null | undefined): boolean {
  return typeof role === "string" && NON_MAIN_ROLES.includes(role);
}

/** True while the session runs on another member: controls wait for its acknowledgement. */
export function isNonMainSession(session: ClusterSessionDto | null | undefined): boolean {
  if (session === null || session === undefined) return false;
  return isNonMainRole(session.role);
}

/** The member row that leads the session (role `main`), or null when the table names none. */
export function leadingMemberName(session: ClusterSessionDto | null | undefined): string {
  const members = Array.isArray(session?.members) ? session.members : [];
  const lead = members.find((member) => member.role === "main");
  return lead === undefined ? "" : lead.name;
}

/**
 * Record-only (CLU-06, CLU-07, DEV-05): the session holds no live
 * control-capable peripheral — the clock and recording run, no setpoint is
 * written. The core owns the rule (CS-08) and the DTO carries its answer.
 */
export function isRecordOnly(session: ClusterSessionDto | null | undefined): boolean {
  return session?.recordOnly === true;
}

/**
 * The topbar role/state slot word for the session, or "" without a session
 * (a standalone ride shows no slot). The five states of the CS-13 scope:
 * `reconnecting cluster`, `Record only`, `Main · no write`, `Main`,
 * `Mirrored · <device> leads` (plus the neutral `Joining` / `Display only`
 * words for the two remaining contract roles).
 */
export function roleSlotText(session: ClusterSessionDto | null | undefined): string {
  if (session === null || session === undefined) return "";
  if (session.reconnecting === true) return t("screens.workout.cluster.role.reconnecting");
  if (isRecordOnly(session)) return t("screens.workout.cluster.role.recordOnly");
  const join = t("screens.workout.cluster.join");
  switch (session.role) {
    case "main":
      return session.quorum?.held === true
        ? t("screens.workout.cluster.role.main")
        : t("screens.workout.cluster.role.mainNoWrite");
    case "mirrored": {
      const lead = leadingMemberName(session);
      if (lead === "") return t("screens.workout.cluster.role.mirrored");
      return `${t("screens.workout.cluster.role.mirrored")}${join}${lead} ${t("screens.workout.cluster.role.leads")}`;
    }
    case "joining":
      return t("screens.workout.cluster.role.joining");
    case "lost":
      return t("screens.workout.cluster.role.reconnecting");
    case "displayOnly":
      return t("screens.workout.cluster.role.displayOnly");
    default:
      return "";
  }
}

// ---- bottom-bar chips -------------------------------------------------------

/** One peripheral chip: score 1–3, label with the capability word and the proxy path. */
export interface ClusterChip {
  readonly key: string;
  readonly label: string;
  /** The link score 1–3 (three bars). */
  readonly score: number;
  /** `via <device>` while the peripheral is proxied through another member, else "". */
  readonly via: string;
}

const KIND_LABELS: Readonly<Record<string, StringKey>> = {
  trainer: "screens.workout.cluster.kind.trainer",
  power: "screens.workout.cluster.kind.power",
  heart_rate: "screens.workout.cluster.kind.heartRate",
  cadence: "screens.workout.cluster.kind.cadence"
};

/** A whole score 1…3 (an unknown figure reads the floor). */
export function chipScore(score: unknown): number {
  const value = typeof score === "number" && Number.isFinite(score) ? Math.round(score) : 1;
  return Math.min(3, Math.max(1, value));
}

/** One lease's chip label: `<Kind> · <name> · <capability>` (DSN-10 record-only ride). */
export function clusterChipLabel(lease: ClusterSessionLeaseDto): string {
  const kindKey = KIND_LABELS[lease.kind];
  const kind = kindKey === undefined ? String(lease.kind ?? "") : t(kindKey);
  return [kind, String(lease.name ?? ""), String(lease.capability ?? "")]
    .filter((part) => part !== "")
    .join(t("screens.workout.cluster.join"));
}

/**
 * The bottom-bar chips of the session (CLU-19): one per live peripheral of
 * the inventory — a `lost` peripheral has no link and keeps no chip. Each
 * chip reads its score (three bars), `<Kind> · <name> · <capability>` and, for
 * a proxied stream, `via <device>` (CLU-16).
 */
export function clusterChips(
  session: ClusterSessionDto | null | undefined
): ClusterChip[] {
  const leases = Array.isArray(session?.leases) ? session.leases : [];
  return leases
    .filter((lease) => lease.state !== "lost")
    .map((lease) => {
      const name = typeof lease.viaDeviceName === "string" ? lease.viaDeviceName.trim() : "";
      return {
        key: String(lease.peripheralId ?? ""),
        label: clusterChipLabel(lease),
        score: chipScore(lease.score),
        // `Heart rate · HRM · read · via Pixel 8` (CLU-16): the proxy path
        // follows the capability word in the same chip line.
        via:
          name === ""
            ? ""
            : `${t("screens.workout.cluster.join")}${t("screens.workout.cluster.via")} ${name}`
      };
    });
}

// ---- cluster notices --------------------------------------------------------

/** One cluster notice as the reserved rail renders it: tone, copy, optional dismiss action. */
export interface ClusterNotice {
  readonly key: string;
  readonly tone: NoticeTone;
  readonly label: string;
  readonly cause: string;
  /** The sb-action that dismisses the notice, or "" for a notice that just stands. */
  readonly action: string;
}

const NOTICE_COPY: Readonly<Record<string, { label: StringKey; cause: StringKey }>> = {
  role_change: {
    label: "screens.workout.cluster.notice.roleChange.label",
    cause: "screens.workout.cluster.notice.roleChange.cause"
  },
  link_step: {
    label: "screens.workout.cluster.notice.linkStep.label",
    cause: "screens.workout.cluster.notice.linkStep.cause"
  },
  quorum_loss: {
    label: "screens.workout.cluster.notice.quorumLoss.label",
    cause: "screens.workout.cluster.notice.quorumLoss.cause"
  },
  quorum_restored: {
    label: "screens.workout.cluster.notice.quorumRestored.label",
    cause: "screens.workout.cluster.notice.quorumRestored.cause"
  },
  controller_change: {
    label: "screens.workout.cluster.notice.controllerChange.label",
    cause: "screens.workout.cluster.notice.controllerChange.cause"
  },
  peripheral_lost: {
    label: "screens.workout.cluster.notice.peripheralLost.label",
    cause: "screens.workout.cluster.notice.peripheralLost.cause"
  },
  claim_conflict: {
    label: "screens.workout.cluster.notice.claimConflict.label",
    cause: "screens.workout.cluster.notice.claimConflict.cause"
  },
  no_eligible_main: {
    label: "screens.workout.cluster.notice.noEligibleMain.label",
    cause: "screens.workout.cluster.notice.noEligibleMain.cause"
  },
  pairing_request: {
    label: "screens.workout.cluster.notice.pairingRequest.label",
    cause: "screens.workout.cluster.notice.pairingRequest.cause"
  },
  record_only: {
    label: "screens.workout.cluster.notice.recordOnly.label",
    cause: "screens.workout.cluster.notice.recordOnly.cause"
  }
};

/**
 * The newest cluster notice of the session (CLU-12): the DTO carries the kind
 * word, the severity and the instant, the catalogue the copy. An unknown kind
 * falls back to the neutral cluster line rather than inventing a word.
 */
export function sessionClusterNotice(
  session: ClusterSessionDto | null | undefined
): ClusterNotice | null {
  const notice = session?.notice ?? null;
  if (notice === null) return null;
  const copy = NOTICE_COPY[notice.kind];
  return {
    key: `${notice.kind}@${notice.atMs}`,
    tone: notice.severity === "warning" ? "warning" : "info",
    label: t(copy?.label ?? "screens.workout.cluster.notice.generic.label"),
    cause: t(copy?.cause ?? "screens.workout.cluster.notice.generic.cause"),
    action: ""
  };
}

/** The one quiet `not applied` notice of a control the Main never acknowledged (PLT-03). */
export function notAppliedClusterNotice(): ClusterNotice {
  return {
    key: "not-applied",
    tone: "info",
    label: t("screens.workout.cluster.notice.notApplied.label"),
    cause: t("screens.workout.cluster.notice.notApplied.cause"),
    action: WORKOUT_ACTIONS.dismissClusterNotice
  };
}

/**
 * The cluster notice the reserved rail shows: the local `not applied` notice
 * while it stands (the athlete's own action feedback), else the newest
 * session notice. It queues behind an open core notice — the rail never
 * replaces a standing ERG notice with it (CLU-12).
 */
export function queuedClusterNotice(
  session: ClusterSessionDto | null | undefined,
  local: ClusterNotice | null
): ClusterNotice | null {
  return local ?? sessionClusterNotice(session);
}

// ---- the acknowledgement rule (PLT-03, CLU-10) -----------------------------

/** The control a pending press belongs to. */
export type PendingAction = "pause" | "resume" | "next" | "scale" | "target" | "gear" | "mode";

/**
 * True when two session blocks are the same (CS-13, NFR-50): the 1 Hz read of
 * an unchanged session must not re-render the ride screen, so the graph and
 * the value rows see no DOM churn while the session stands still.
 */
export function sameClusterSession(
  a: ClusterSessionDto | null,
  b: ClusterSessionDto | null
): boolean {
  if (a === b) return true;
  if (a === null || b === null) return false;
  return JSON.stringify(a) === JSON.stringify(b);
}

/** The pending press of a control on a non-Main: what was pressed and the state it expects. */
export interface PendingControl {
  readonly action: PendingAction;
  /** The ride-relative instant of the press (the ack budget starts here). */
  readonly atMs: number;
  /** `scale`: the scale percent the press asked for. */
  readonly scalePercent: number | null;
  /** `target`: the manual ERG watt target the press asked for. */
  readonly targetW: number | null;
  /** `gear`: the SIM gear the press asked for. */
  readonly gear: number | null;
  /** `mode`: the control mode the press asked for. */
  readonly mode: ControlMode | null;
  /** `next`: the block index before the press. */
  readonly blockIndex: number | null;
}

/** What a control press asked for, as the shell knows it before sending the command. */
export interface PendingRequest {
  readonly scaleDelta?: number;
  readonly targetW?: number | null;
  readonly gear?: number | null;
  readonly mode?: ControlMode | null;
}

const PENDING_ACTIONS: Readonly<Record<string, PendingAction>> = {
  pause: "pause",
  resume: "resume",
  next: "next",
  next_block: "next",
  scaleUp: "scale",
  scaleDown: "scale",
  step_scale: "scale",
  freeTargetUp: "target",
  freeTargetDown: "target",
  set_free_target: "target",
  resistanceUp: "gear",
  resistanceDown: "gear",
  set_gear: "gear",
  mode: "mode",
  sim: "mode",
  set_control_mode: "mode"
};

/** The pending control word of an sb-action or command name, or null for a command that is not a control. */
export function pendingActionOf(name: unknown): PendingAction | null {
  return typeof name === "string" ? (PENDING_ACTIONS[name] ?? null) : null;
}

/** The pending control of one press, or null when the press names no state to wait for. */
export function pendingControl(
  name: unknown,
  request: PendingRequest,
  dto: SessionStateDto | null,
  atMs: number
): PendingControl | null {
  const action = pendingActionOf(name);
  if (action === null) return null;
  const base = {
    action,
    atMs,
    scalePercent: null,
    targetW: null,
    gear: null,
    mode: null,
    blockIndex: null
  };
  switch (action) {
    case "pause":
    case "resume":
      return base;
    case "next":
      if (dto === null || typeof dto.blockIndex !== "number") return null;
      return { ...base, blockIndex: dto.blockIndex };
    case "scale": {
      if (dto === null) return null;
      const delta = typeof request.scaleDelta === "number" && Number.isFinite(request.scaleDelta) ? request.scaleDelta : 0;
      if (delta === 0) return null;
      const next = Math.min(SCALE_MAX_PERCENT, Math.max(SCALE_MIN_PERCENT, dto.scalePercent + delta));
      return { ...base, scalePercent: next };
    }
    case "target": {
      const targetW = request.targetW;
      if (typeof targetW !== "number" || !Number.isFinite(targetW)) return null;
      return { ...base, targetW };
    }
    case "gear": {
      const gear = request.gear;
      if (typeof gear !== "number" || !Number.isFinite(gear)) return null;
      return { ...base, gear };
    }
    case "mode": {
      const mode = request.mode;
      if (mode !== "erg" && mode !== "sim") return null;
      return { ...base, mode };
    }
  }
}

/**
 * True when the polled state shows the pressed control as applied — the
 * Main's acknowledgement (CLU-10, PLT-03). The control is never shown as
 * applied before this answer arrives.
 */
export function pendingAcknowledged(
  pending: PendingControl,
  after: SessionStateDto | null
): boolean {
  if (after === null) return false;
  switch (pending.action) {
    case "pause":
      return after.paused === true;
    case "resume":
      return after.paused === false;
    case "next":
      return after.blockIndex !== pending.blockIndex;
    case "scale":
      return after.scalePercent === pending.scalePercent;
    case "target":
      return after.targetW === pending.targetW;
    case "gear":
      return (after.live?.gearLevel ?? null) === pending.gear;
    case "mode":
      return modeOf(after) === pending.mode;
  }
}

// ---- the surfaces -----------------------------------------------------------

/** The topbar role/state slot word (wide L03 topbar; "" hides the slot). */
export function renderRoleSlot(
  wide: WideParts,
  session: ClusterSessionDto | null | undefined
): void {
  const text = roleSlotText(session);
  setHiddenIfChanged(wide.roleSlot, text === "");
  if (wide.roleSlot.textContent !== text) wide.roleSlot.textContent = text;
}

/** One chip element: score bars, the device chip and the `via <device>` word. */
function clusterChipElement(chip: ClusterChip): HTMLElement {
  const host = document.createElement("span");
  host.className = "sb-screen-workout__chip";
  host.dataset.chip = chip.key;

  const score = document.createElement("span");
  score.className = "sb-screen-workout__chip-score";
  score.dataset.score = String(chip.score);
  score.setAttribute("role", "img");
  score.setAttribute("aria-label", `${t("screens.workout.cluster.scoreLabel")} ${chip.score} / 3`);
  for (let index = 1; index <= 3; index += 1) {
    const bar = document.createElement("span");
    bar.className = "sb-screen-workout__chip-bar";
    bar.dataset.on = index <= chip.score ? "true" : "false";
    score.append(bar);
  }
  host.append(score);

  const label = document.createElement("sb-device-chip") as DeviceChip;
  label.classList.add("sb-screen-workout__chip-device");
  label.applyProps({ label: chip.label });
  host.append(label);

  if (chip.via !== "") {
    const via = document.createElement("span");
    via.className = "sb-screen-workout__chip-via";
    via.textContent = chip.via;
    host.append(via);
  }
  return host;
}

/**
 * The bottom-bar peripheral chips of the session (CLU-19): rebuilt only when
 * a chip's key, label, score or proxy path changed — the 100 ms poll and the
 * 1 Hz cluster read leave the row untouched otherwise (NFR-50: 0 px shift).
 */
export function renderClusterChips(
  wide: WideParts,
  session: ClusterSessionDto | null | undefined
): void {
  const chips = clusterChips(session);
  const signature = chips
    .map((chip) => `${chip.key}\u0001${chip.label}\u0001${chip.score}\u0001${chip.via}`)
    .join("\u0002");
  setHiddenIfChanged(wide.chips, chips.length === 0);
  if (wide.chips.dataset.signature === signature) return;
  wide.chips.dataset.signature = signature;
  wide.chips.replaceChildren(...chips.map(clusterChipElement));
}
