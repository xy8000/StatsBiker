// Fixture for the ScreenHeader DOM test (laptop header). Every string comes
// from the catalogue through t() (PLT-19, NFR-57).
import { t } from "../../src/copy/strings";

export const screenHeaderFixture = {
  title: t("screens.chooseWorkout.title"),
  subtitle: t("common.notAvailable"),
  back: true
};
