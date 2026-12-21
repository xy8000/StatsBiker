import { describe, expect, it } from "vitest";

import { t } from "../copy/strings";
import { contentionLabel } from "./contention";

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
