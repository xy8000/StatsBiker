// Fixture for the ButtonSecondary DOM test. The sample label comes from the
// one English string catalogue through t() (PLT-19, NFR-57), never a literal.
import { t } from "../../src/copy/strings";

export const buttonSecondaryFixture = {
  label: t("common.cancel"),
  action: "cancel"
};
