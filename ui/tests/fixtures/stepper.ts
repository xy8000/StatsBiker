// Fixture for the Stepper DOM test. The labels come from the one English
// string catalogue through t() (PLT-19, NFR-57): the repeat stepper of the
// choose screen (WKT-06/WKT-08), value 3 inside 1..99.
import { t } from "../../src/copy/strings";

export const stepperFixture = {
  label: t("screens.chooseWorkout.repeatsLabel"),
  value: 3,
  unit: t("screens.chooseWorkout.repeatUnit"),
  bounds: "1 – 99",
  min: 1,
  max: 99,
  step: 1,
  decreaseName: "repeatDown",
  increaseName: "repeatUp"
};
