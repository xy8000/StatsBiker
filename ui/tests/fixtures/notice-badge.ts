// Fixture for the NoticeBadge DOM test (UI-12). The tone, count and cleared
// count differ from the master's defaults (Tone=warning, hidden pill, sample
// `1`) so the props under test are proven to win over the defaults.
import { t } from "../../src/copy/strings";

export const noticeBadgeFixture = {
  tone: "danger",
  count: 3,
  clearedCount: 2,
  label: t("components.noticeBadge.label"),
  action: "openNotice"
};
