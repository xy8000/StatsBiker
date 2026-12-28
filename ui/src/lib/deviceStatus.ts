// The one device status model of the UI (DEV-04 role words and DEV-05 state
// words; operator rule „Komponenten statt Kopien", style-guide §20 rules 3
// and 8). Every surface that lists a device line consumes it — the L08
// Devices table, the L02 pre-ride check and the Pair screen (`DeviceRow`),
// the 01 Home list (`ListTile`) and the laptop rail foot (`NavRail`) — so the
// mapping exists once and no screen keeps its own copy.
//
//   - deviceRoleLabel / deviceStateLabel: the catalogue lookup of a DEV-04
//     role or a DEV-05 state key; an unknown word prints as-is. The one
//     catalogue table sits under `screens.preRideCheck.deviceRole` /
//     `deviceState` (`ui/src/copy/strings.ts`).
//   - deviceTone: ready -> success, closed -> danger, every other state
//     (idle, scanning, connecting, degraded, reconnecting and the resting
//     `lost`) -> warning. The word always travels beside the colour
//     (style-guide §20 rule 3).
//   - deviceStateBusy: the states in which the core is establishing a link —
//     `connecting` (start reconnect, pair, add) and `reconnecting` (after a
//     drop, DEV-07).
//   - createDeviceStatus: the shared connecting presentation — the state word
//     plus, while busy, the shared busy ring `.sb-spinner`
//     (`ui/src/lib/spinner.css`, §20 rule 8). The ring is `aria-hidden` and
//     the word carries the state (§11 rule 4); the reduced-motion resting
//     picture is the global `base.css` rule, never a local `@media`. Each
//     surface keeps its own type step through `wordClass`; the ring rides in
//     the same inline-flex line as the word and adds no layout of its own.

import "./deviceStatus.css";
import type { DeviceTone } from "../components/DeviceRow";
import { t, type StringKey } from "../copy/strings";
import type { DeviceLineDto } from "../ipc";
import { createSpinner } from "./spinner";

const ROLE_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.preRideCheck.deviceRole.control",
  power: "screens.preRideCheck.deviceRole.power",
  cadence: "screens.preRideCheck.deviceRole.cadence",
  heartRate: "screens.preRideCheck.deviceRole.heartRate",
  speed: "screens.preRideCheck.deviceRole.speed"
};

const STATE_KEYS: Readonly<Record<string, StringKey>> = {
  idle: "screens.preRideCheck.deviceState.idle",
  scanning: "screens.preRideCheck.deviceState.scanning",
  connecting: "screens.preRideCheck.deviceState.connecting",
  ready: "screens.preRideCheck.deviceState.ready",
  degraded: "screens.preRideCheck.deviceState.degraded",
  reconnecting: "screens.preRideCheck.deviceState.reconnecting",
  lost: "screens.preRideCheck.deviceState.lost",
  closed: "screens.preRideCheck.deviceState.closed"
};

/** The DEV-05 states in which a link is being established. */
const BUSY_STATES: readonly string[] = ["connecting", "reconnecting"];

/** The catalogue label of a DEV-04 role word; an unknown word prints as-is. */
export function deviceRoleLabel(role: string): string {
  const key = ROLE_KEYS[role];
  return key === undefined ? role : t(key);
}

/** The catalogue label of a DEV-05 state word; an unknown word prints as-is. */
export function deviceStateLabel(state: string): string {
  const key = STATE_KEYS[state];
  return key === undefined ? state : t(key);
}

/**
 * The tone of a device line: a ready device is the master's success state, a
 * closed one is danger, any other not-ready state (idle, scanning, connecting,
 * degraded, reconnecting and — at rest — lost, ISSUE-234: a remembered,
 * switched-off device is `Not connected`, not a fault) is the warning mark.
 * The word always travels beside the colour (style-guide §20 rule 3).
 */
export function deviceTone(device: DeviceLineDto): DeviceTone {
  if (device.ready) return "success";
  if (device.state === "closed") return "danger";
  return "warning";
}

/** True while the core is establishing the link (the busy ring shows). */
export function deviceStateBusy(state: string): boolean {
  return BUSY_STATES.includes(state);
}

/** One surface's view of the shared status presentation. */
export type DeviceStatusView = {
  /** DEV-05 state key: drives the busy ring and, without `word`, the word. */
  state?: string | undefined;
  /** The printed word; defaults to `deviceStateLabel(state)`. */
  word?: string | undefined;
  /** Busy override; defaults to `deviceStateBusy(state)`. */
  busy?: boolean | undefined;
  /** The surface's own class for the word span (its type step). */
  wordClass?: string | undefined;
};

/**
 * The shared device status line: `<span class="sb-device-status">` holding —
 * while busy — the shared busy ring and the state word. The ring is
 * `aria-hidden`; the word beside it carries the state (§20 rule 3, §11
 * rule 4). The word span takes the surface class so each screen keeps its own
 * typography; the wrapper is the one inline-flex line every surface mounts.
 */
export function createDeviceStatus(view: DeviceStatusView): HTMLSpanElement {
  const state = view.state ?? "";
  const busy = view.busy ?? deviceStateBusy(state);
  const word = view.word ?? deviceStateLabel(state);
  const host = document.createElement("span");
  host.className = "sb-device-status";
  if (state !== "") host.setAttribute("data-state", state);
  if (busy) {
    host.setAttribute("data-busy", "true");
    host.append(createSpinner("sb-device-status__ring"));
  }
  const label = document.createElement("span");
  label.className =
    view.wordClass === undefined
      ? "sb-device-status__word"
      : `sb-device-status__word ${view.wordClass}`;
  label.textContent = word;
  host.append(label);
  return host;
}
