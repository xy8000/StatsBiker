// Fixture for the SegmentedControl DOM test. Labels come from the one English
// string catalogue through t() (PLT-19, NFR-57): the pre-ride check's ERG|SIM
// mode switch (WKT-17) carried in SIM so the fixture differs from the master's
// library default (Mode=ERG).
import { t } from "../../src/copy/strings";

export const segmentedControlFixture = {
  mode: "sim",
  label: t("components.segmentedControl.mode"),
  ergLabel: t("components.segmentedControl.erg"),
  simLabel: t("components.segmentedControl.sim"),
  action: "mode"
};
