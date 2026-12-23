// Fixture for the ToggleRow DOM test (UI-37). The label differs from the
// master sample `Metadata (FTP, max HR)`, the switch is On (the master's
// default row shows the hidden meta/state layers) and the action name is the
// sync screen's switch action.
import { t } from "../../src/copy/strings";

export const toggleRowFixture = {
  label: t("screens.sync.switch.rideUpload"),
  checked: true,
  action: "syncToggle"
};
