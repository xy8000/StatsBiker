// Fixture for the DialogForm DOM test. Every string comes from the one
// English string catalogue through t() (PLT-19, NFR-57): the WKT-13 library
// error dialog shape — a title, the count line, one OK action, no close.
import { t } from "../../src/copy/strings";

export const dialogFormFixture = {
  title: `${t("screens.chooseWorkout.loadError.title")} 4 ${t("screens.chooseWorkout.loadError.files")}`,
  body: `4 ${t("screens.chooseWorkout.loadError.of")} 8 ${t("screens.chooseWorkout.loadError.templates")}`,
  closable: false,
  secondaryLabel: "",
  primaryLabel: t("screens.chooseWorkout.loadError.action"),
  primaryName: "dismissLibraryError"
};
