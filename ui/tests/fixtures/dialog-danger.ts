// Fixture for the DialogDanger DOM test (UI-22): the guarded mid-workout leave
// dialog every string from the one English catalogue through t() (PLT-19,
// NFR-57) — the title, the consequence line naming the ride and the split
// row's two labels.
import { t } from "../../src/copy/strings";

export const dialogDangerFixture = {
  title: t("screens.workout.leave.title"),
  body: t("screens.workout.leave.body"),
  primaryLabel: t("screens.workout.leave.end"),
  primaryName: "leave",
  secondaryLabel: t("screens.workout.leave.stay"),
  secondaryName: "stay"
};
