// The persistent parts of the Settings screen: the nine entry rows of
// one layout master and the attach/detach helpers the dialog shells use.

import { describe, expect, it } from "vitest";
import { attach, createSettingsRowSet, detach } from "./parts";

function hosts(): {
  devices: HTMLDivElement;
  sync: HTMLDivElement;
  privacy: HTMLDivElement;
  app: HTMLDivElement;
} {
  return {
    devices: document.createElement("div"),
    sync: document.createElement("div"),
    privacy: document.createElement("div"),
    app: document.createElement("div")
  };
}

describe("settings parts", () => {
  it("builds the nine entry rows on the phone master", () => {
    const host = hosts();
    const rows = createSettingsRowSet(false, host.devices, host.sync, host.privacy, host.app);
    expect(rows.pairedRow.tagName.toLowerCase()).toBe("sb-pref-row-phone");
    expect(rows.clusterRow.classList.contains("sb-screen-settings__cluster")).toBe(true);
    expect(rows.pairedRow.hidden).toBe(true);
    // issue 759: the Cluster row is built visible (always present in DEVICES).
    expect(rows.clusterRow.hidden).toBe(false);
    expect(rows.syncRows).toHaveLength(3);
    expect(rows.syncRows.map((row) => row.getAttribute("data-destination"))).toEqual([
      "intervals",
      "strava",
      "garmin"
    ]);
    expect(rows.syncRows.every((row) => row.hidden)).toBe(true);
    expect(rows.retentionRow.hidden).toBe(true);
    expect(rows.backupRow.hidden).toBe(true);
    expect(rows.backupRow.classList.contains("sb-screen-settings__backup")).toBe(true);
    expect(rows.backupRow.getAttribute("action")).toBe("openBackup");
    expect(rows.diagnosticsRow.hidden).toBe(false);
    expect(rows.setupRow.hidden).toBe(false);
    expect(host.devices.children).toHaveLength(2);
    expect(host.sync.children).toHaveLength(3);
    expect(host.privacy.children).toHaveLength(2);
    expect(host.app.children).toHaveLength(2);
  });

  it("builds the same rows on the laptop master", () => {
    const host = hosts();
    const rows = createSettingsRowSet(true, host.devices, host.sync, host.privacy, host.app);
    expect(rows.pairedRow.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    expect(rows.retentionRow.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    expect(rows.backupRow.tagName.toLowerCase()).toBe("sb-pref-row-wide");
    expect(rows.syncRows).toHaveLength(3);
  });

  it("attaches and detaches a dialog shell once", () => {
    const host = document.createElement("div");
    const node = document.createElement("div");
    attach(host, node);
    expect(node.parentElement).toBe(host);
    attach(host, node);
    expect(host.children).toHaveLength(1);
    detach(host, node);
    expect(host.children).toHaveLength(0);
    detach(host, node);
    expect(host.children).toHaveLength(0);
  });
});
