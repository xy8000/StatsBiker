// Fixture for the EmptyState DOM test. Every string comes from the catalogue
// through t() (PLT-19, NFR-57): title, body and the optional action of the
// history filter state (DSN-06).
import { t } from "../../src/copy/strings";

export const emptyStateFixture = {
  title: t("components.emptyState.title"),
  body: t("components.emptyState.body"),
  actionLabel: t("components.emptyState.actionLabel"),
  actionName: "clear"
};
