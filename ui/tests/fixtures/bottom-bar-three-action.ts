// Fixture for the BottomBarThreeAction DOM test. Every label comes from the
// catalogue through t() (PLT-19, NFR-57): the ride bar's Pause / Next shape
// with the phone's slot-prev hidden (LIVE-12: no back control on the phone).
import { t } from "../../src/copy/strings";

export const bottomBarThreeActionFixture = {
  prevLabel: "",
  prevAction: "prev",
  primaryLabel: t("common.pause"),
  primaryAction: "pause",
  nextLabel: t("common.next"),
  nextAction: "next"
};
