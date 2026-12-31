// The shared one-line device-name cell (issue 732): writeNameCell writes the
// text, adds `.sb-name-cell` and repeats the whole name in `title`; an empty
// name clears the tooltip; clearNameCell removes the class and the tooltip.

import { describe, expect, it } from "vitest";
import { clearNameCell, NAME_CELL_CLASS, writeNameCell } from "./nameCell";

const LONG_NAME = "Garmin HRM-Pro Plus Heart Rate Monitor:1234567890";

describe("nameCell", () => {
  it("writes a one-line name cell with the full name in title", () => {
    const el = document.createElement("span");
    writeNameCell(el, LONG_NAME);
    expect(el.classList.contains(NAME_CELL_CLASS)).toBe(true);
    expect(el.textContent).toBe(LONG_NAME);
    expect(el.getAttribute("title")).toBe(LONG_NAME);
  });

  it("clears the tooltip for an empty name but keeps the class", () => {
    const el = document.createElement("span");
    writeNameCell(el, "Kickr");
    writeNameCell(el, "");
    expect(el.textContent).toBe("");
    expect(el.getAttribute("title")).toBeNull();
    expect(el.classList.contains(NAME_CELL_CLASS)).toBe(true);
  });

  it("clearNameCell removes the class and the tooltip", () => {
    const el = document.createElement("span");
    writeNameCell(el, "Kickr");
    clearNameCell(el);
    expect(el.classList.contains(NAME_CELL_CLASS)).toBe(false);
    expect(el.getAttribute("title")).toBeNull();
  });
});
