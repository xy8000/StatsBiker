// Fixture for the SegmentedControlThree DOM test. Labels come from the one
// English string catalogue through t() (PLT-19, NFR-57): the export flow's
// FORMAT control carried on TCX (index 1) so the fixture differs from the
// master's library default (index 0, Off / Download / Two-way).
import { t } from "../../src/copy/strings";

export const segmentedControlThreeFixture = {
  selected: 1,
  label: t("screens.exportFlow.formatLabel"),
  firstLabel: t("screens.exportFlow.format.fit"),
  secondLabel: t("screens.exportFlow.format.tcx"),
  thirdLabel: t("screens.exportFlow.format.csv"),
  action: "exportFlowFormat"
};
