// The wide rail foot's device rows, derived from the app's real device state
// (ISSUE-234: the rail no longer shows the master's three sample devices — it
// lists the peripherals the app currently holds a link to or is connecting,
// with their own state word and tone in the one shared device status model,
// `ui/src/lib/deviceStatus.ts`, that the Devices table and the pre-ride check
// use).
//
// Rules (ISSUE-234 review, target image §2(a); device report F2 2026-12-28):
//   - rows with a live or establishing link are listed: `ready` (success),
//     `degraded` (warning) and the busy states `connecting` / `reconnecting`
//     (warning — the row draws the shared busy ring beside its word);
//     remembered devices that did not answer (`lost`/`closed`) and the
//     resting-off states (`idle`/`scanning`) belong to the L08 Devices
//     surface, not the rail;
//   - the label is `<kind> · <advertised name> · <state word>` — the kind word
//     of `deviceKindLabel`, the name of `DevicesDto`, the state word of
//     `deviceStateLabel` (so `Not connected` never appears here: `lost` is not
//     a rail row). The row carries its DEV-05 `state` key too, so the rail
//     foot shows the same busy ring while the core establishes the link.

import type { NavRailDeviceRow, NavRailDeviceTone } from "../components/NavRail";
import { t } from "../copy/strings";
import type { DeviceRowDto, DevicesDto } from "../ipc";
import { deviceKindLabel } from "../screens/Pair";
import { deviceStateLabel } from "./deviceStatus";

/**
 * The DEV-05 states the rail foot lists, with the tone of their dot: the live
 * links plus the two busy states (a connecting device stays visible with its
 * busy ring instead of vanishing from the strip until it answers).
 */
const RAIL_TONES: Readonly<Record<string, NavRailDeviceTone>> = {
  ready: "success",
  degraded: "warning",
  connecting: "warning",
  reconnecting: "warning"
};

/** One rail-foot row for a device row of `devices_state()`, or null when it has no link or attempt. */
export function railDeviceRow(row: DeviceRowDto): NavRailDeviceRow | null {
  const line = row.line;
  const tone = RAIL_TONES[line.state];
  if (tone === undefined) return null;
  const separator = t("screens.devices.panel.joinDot");
  return {
    label: `${deviceKindLabel(row.kind)}${separator}${line.name}${separator}${deviceStateLabel(line.state)}`,
    tone,
    state: line.state
  };
}

/** The rail-foot rows of one `devices_state()` answer; `[]` when nothing is linked or connecting. */
export function railDeviceRows(
  dto: Pick<DevicesDto, "devices"> | null | undefined
): NavRailDeviceRow[] {
  const devices = dto?.devices;
  if (!Array.isArray(devices)) return [];
  return devices
    .map(railDeviceRow)
    .filter((entry): entry is NavRailDeviceRow => entry !== null);
}
