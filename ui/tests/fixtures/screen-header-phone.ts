// Fixture for the ScreenHeaderPhone DOM test. Every string comes from the
// catalogue through t() (PLT-19, NFR-57). The action slot uses the master's
// hidden action icon, as 01 Home does for its settings glyph.
import { t } from "../../src/copy/strings";

export const screenHeaderPhoneFixture = {
  title: t("screens.chooseWorkout.title"),
  back: true,
  actionLabel: t("components.menuButton.label"),
  actionName: "overflow"
};
