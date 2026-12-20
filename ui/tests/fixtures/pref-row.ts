// Fixture for the PrefRow DOM test. Copy comes from the catalogue through t()
// (PLT-19, NFR-57); the label and value differ from the master samples so the
// props under test are proven to win over the defaults.
import { t } from "../../src/copy/strings";

export const prefRowFixture = {
  label: t("screens.preRideCheck.ftp"),
  value: "225 W"
};
