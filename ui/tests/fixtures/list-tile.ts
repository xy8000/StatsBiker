// Fixture for the ListTile DOM test. Every string comes from the catalogue
// through t() (PLT-19, NFR-57): a paired-device row with its state and an
// action name.
import { t } from "../../src/copy/strings";

export const listTileFixture = {
  title: t("components.deviceChip.label"),
  meta: t("components.listTile.meta"),
  status: t("components.statusChip.label"),
  action: "open"
};
