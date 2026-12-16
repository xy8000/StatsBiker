// Fixture for the BottomBarTwoAction DOM test. Every label comes from the
// catalogue through t() (PLT-19, NFR-57): the three-tap bar's Back / GO shape
// (PLT-15).
import { t } from "../../src/copy/strings";

export const bottomBarTwoActionFixture = {
  secondaryLabel: t("common.back"),
  secondaryAction: "back",
  primaryLabel: t("screens.preRideCheck.go"),
  primaryAction: "go"
};
