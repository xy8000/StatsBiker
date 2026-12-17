// Fixture for the NavRail DOM test (contract component, UI-18). The prop
// values differ from the catalogue samples where an assertion reflects them.
import { t } from "../../src/copy/strings";

export const navRailFixture = {
  active: "workouts",
  athlete: "A. Rider",
  devices: ["Trainer · Tacx", "Power · Favero"]
};

export const navRailSampleDevices = [
  t("components.navRail.devices.trainer"),
  t("components.navRail.devices.power"),
  t("components.navRail.devices.heartRate")
];
