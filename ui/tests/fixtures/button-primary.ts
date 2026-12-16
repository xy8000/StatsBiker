// Fixture for the ButtonPrimary DOM test. The sample props come from the one
// English string catalogue through t() (PLT-19, NFR-57), never a literal copy.
import { t } from "../../src/copy/strings";

export const buttonPrimaryFixture = {
  label: t("screens.home.startWorkout"),
  action: "start-workout"
};
