import { describe, expect, it } from "vitest";

import { t } from "../copy/strings";
import { deviceNoteLabel, contentionLabel } from "./contention";

describe("Bluetooth contention copy (issue 286)", () => {
  it("maps the two wire words to the honest catalogue sentences", () => {
    expect(contentionLabel("busy")).toBe(t("common.bluetoothContention.busy"));
    expect(contentionLabel("noAnswer")).toBe(t("common.bluetoothContention.noAnswer"));
    expect(contentionLabel("busy")).toContain("another program may be");
    expect(contentionLabel("noAnswer")).toContain("another program may be");
  });

  it("answers nothing for a device without a note or an unknown word", () => {
    expect(contentionLabel(null)).toBe("");
    expect(contentionLabel(undefined)).toBe("");
    expect(contentionLabel("somethingElse")).toBe("");
  });
});

describe("device line note: adapter connection limit (DEV-14 / F4)", () => {
  const limit =
    "2 devices are connected and this Bluetooth adapter cannot hold another connection. Disconnect a device and try again.";

  it("prints the core's limit sentence instead of the contention suspicion", () => {
    expect(deviceNoteLabel({ contention: "busy", connectionLimit: limit })).toBe(limit);
    expect(deviceNoteLabel({ contention: null, connectionLimit: limit })).toBe(limit);
    expect(
      deviceNoteLabel({ contention: "busy", connectionLimit: limit })
    ).not.toContain("another program");
  });

  it("falls back to the contention copy and answers nothing without either", () => {
    expect(deviceNoteLabel({ contention: "busy", connectionLimit: null })).toBe(
      t("common.bluetoothContention.busy")
    );
    expect(deviceNoteLabel({ contention: null, connectionLimit: null })).toBe("");
    expect(deviceNoteLabel({})).toBe("");
  });
});
