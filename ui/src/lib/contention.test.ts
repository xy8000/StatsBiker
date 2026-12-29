import { describe, expect, it } from "vitest";

import { t } from "../copy/strings";
import { contentionLabel, contentionNote, deviceLimitNote } from "./contention";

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

describe("page contention note (issue 553)", () => {
  it("prints the contention suspicion once for a page of two stuck devices", () => {
    const note = contentionNote([{ contention: "noAnswer" }, { contention: "noAnswer" }]);
    expect(note).toEqual({
      word: "noAnswer",
      label: t("common.bluetoothContention.noAnswer")
    });
    expect(note?.label).toContain("another program may be using this device");
  });

  it("takes the first contention word and answers null without one", () => {
    expect(contentionNote([{ contention: null }, { contention: "busy" }, { contention: "noAnswer" }])).toEqual({
      word: "busy",
      label: t("common.bluetoothContention.busy")
    });
    expect(contentionNote([{ contention: "somethingElse" }, { contention: "noAnswer" }])?.word).toBe(
      "noAnswer"
    );
    expect(contentionNote([])).toBeNull();
    expect(contentionNote([{ contention: null }, { contention: "somethingElse" }])).toBeNull();
    expect(contentionNote([{}])).toBeNull();
  });
});

describe("device line note: adapter connection limit (DEV-14 / F4)", () => {
  const limit =
    "2 devices are connected and this Bluetooth adapter cannot hold another connection. Disconnect a device and try again.";

  it("prints the core's limit sentence and never the contention suspicion", () => {
    expect(deviceLimitNote({ contention: "busy", connectionLimit: limit })).toBe(limit);
    expect(deviceLimitNote({ contention: null, connectionLimit: limit })).toBe(limit);
    expect(deviceLimitNote({ contention: "busy", connectionLimit: limit })).not.toContain(
      "another program"
    );
  });

  it("keeps the contention suspicion off the line and answers nothing without a limit", () => {
    expect(deviceLimitNote({ contention: "busy", connectionLimit: null })).toBe("");
    expect(deviceLimitNote({ contention: "noAnswer", connectionLimit: null })).toBe("");
    expect(deviceLimitNote({ contention: null, connectionLimit: null })).toBe("");
    expect(deviceLimitNote({})).toBe("");
  });
});
