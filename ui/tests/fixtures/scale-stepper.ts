// Fixture for the ScaleStepper DOM test (UI-13). Every value differs from the
// master's library default (State=default, 100, SCALE, %, default action
// names) so the props under test are proven to win over the defaults: the
// ride's mid-block scale step (WKT-29) at 125 % with explicit bounds.
import { t } from "../../src/copy/strings";

export const scaleStepperFixture = {
  label: "RIDE SCALE",
  value: 125,
  unit: t("components.scaleStepper.unit"),
  min: 50,
  max: 200,
  step: 1,
  canDecrease: true,
  canIncrease: true,
  decreaseName: "scaleDown",
  increaseName: "scaleUp"
};
