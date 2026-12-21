// The wide rail foot's device rows, derived from the app's real device state
// (ISSUE-234: the rail no longer shows the master's three sample devices — it
// lists the peripherals the app currently holds a link to, with their own
// state word and tone in the one vocabulary the Devices table and the pre-ride
// check use).
//
// Rules (ISSUE-234 review, target image §2(a)):
//   - only rows with state `ready` (tone `success`) or `degraded` (tone
//     `warning`) are listed; remembered devices that did not answer
//     (`lost`/`closed`) and transient states (`idle`/`scanning`/`connecting`/
//     `reconnecting`) belong to the L08 Devices surface, not the rail;
//   - the label is `<kind> · <advertised name> · <state word>` — the kind word
//     of `deviceKindLabel`, the name of `DevicesDto`, the state word of
//     `deviceStateLabel` (so `Not connected` never appears here: `lost` is not
//     a rail row).

import type { NavRailDeviceRow, NavRailDeviceTone } from "../components/NavRail";
import { t } from "../copy/strings";
import type { DeviceRowDto, DevicesDto } from "../ipc";
import { deviceKindLabel } from "../screens/Pair";
import { deviceStateLabel } from "../screens/PreRideCheck";

/** The only DEV-05 states the rail foot lists, with the tone of their dot. */
const RAIL_TONES: Readonly<Record<string, NavRailDeviceTone>> = {
  ready: "success",
  degraded: "warning"
};

/** One rail-foot row for a device row of `devices_state()`, or null when it has no live link. */
export function railDeviceRow(row: DeviceRowDto): NavRailDeviceRow | null {
  const tone = RAIL_TONES[row.line.state];
  if (tone === undefined) return null;
  const line = row.line;
  const separator = t("screens.devices.panel.joinDot");
  return {
    label: `${deviceKindLabel(row.kind)}${separator}${line.name}${separator}${deviceStateLabel(line.state)}`,
    tone
  };
}

/** The rail-foot rows of one `devices_state()` answer; `[]` when nothing is live. */
export function railDeviceRows(
  dto: Pick<DevicesDto, "devices"> | null | undefined
): NavRailDeviceRow[] {
  const devices = dto?.devices;
  if (!Array.isArray(devices)) return [];
  return devices
    .map(railDeviceRow)
    .filter((entry): entry is NavRailDeviceRow => entry !== null);
}
