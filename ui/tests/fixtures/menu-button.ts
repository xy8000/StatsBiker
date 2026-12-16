// Fixture for the MenuButton DOM test. The master has no text layer; the
// accessible name comes from the catalogue through t() (PLT-19, NFR-57).
import { t } from "../../src/copy/strings";

export const menuButtonFixture = {
  label: t("components.menuButton.label"),
  action: "menu"
};
