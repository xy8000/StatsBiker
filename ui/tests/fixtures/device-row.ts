// Fixture for the DeviceRow DOM test. Copy comes from the catalogue through
// t() (PLT-19, NFR-57); the values differ from the master samples so the
// props under test are proven to win over the defaults.
import { t } from "../../src/copy/strings";

export const deviceRowFixture = {
  name: "Garmin HRM",
  meta: t("screens.preRideCheck.deviceRole.heartRate"),
  state: t("screens.preRideCheck.deviceState.ready"),
  tone: "success"
};
