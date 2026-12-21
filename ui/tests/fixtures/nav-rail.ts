// Fixture for the NavRail DOM test (contract component, UI-18; ISSUE-234
// structured device rows). The prop values differ from the catalogue samples
// where an assertion reflects them.
import type { NavRailDeviceRow } from "../../src/components/NavRail";
import { t } from "../../src/copy/strings";

export const navRailFixture: { active: string; devices: NavRailDeviceRow[] } = {
  active: "workouts",
  devices: [
    { label: "Trainer · Tacx · Ready", tone: "success" },
    { label: "Power · Favero · Degraded", tone: "warning" }
  ]
};

/** The master's three sample rows the component falls back to. */
export const navRailSampleDevices: NavRailDeviceRow[] = [
  { label: t("components.navRail.devices.trainer"), tone: "success" },
  { label: t("components.navRail.devices.power"), tone: "success" },
  { label: t("components.navRail.devices.heartRate"), tone: "success" }
];
