// The Settings action table and the backup-flow element constants (the
// assertions moved from `screens/Settings.test.ts` unchanged).

import { describe, expect, it } from "vitest";
import { BACKUP_FLOW_CLOSE_ACTION, BACKUP_FLOW_TAG, SETTINGS_ACTIONS } from "./actions";

describe("settings action table", () => {
  it("pins the action names and the backup-flow constants", () => {
    expect(SETTINGS_ACTIONS.retry).toBe("retry");
    expect(SETTINGS_ACTIONS.openDevices).toBe("openDevices");
    // issue 344: the Sync card's action name.
    expect(SETTINGS_ACTIONS.openSync).toBe("openSync");
    expect(SETTINGS_ACTIONS.editAthleteName).toBe("editAthleteName");
    expect(SETTINGS_ACTIONS.deleteConfirm).toBe("deleteOldConfirm");
    expect(BACKUP_FLOW_TAG).toBe("sb-backup-flow");
    expect(BACKUP_FLOW_CLOSE_ACTION).toBe("backupFlowClose");
    const names = Object.values(SETTINGS_ACTIONS);
    expect(new Set(names).size).toBe(names.length);
  });
});
