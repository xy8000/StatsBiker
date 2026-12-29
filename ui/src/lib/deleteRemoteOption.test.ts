// Q48 = c (issue 417): the shared opt-in row of a delete confirmation —
// `Also delete in Intervals.icu` beside a native checkbox, off by default.

import { describe, expect, it } from "vitest";
import {
  DELETE_REMOTE_DESTINATION,
  DELETE_REMOTE_OPTION_CLASS,
  createDeleteRemoteOption
} from "./deleteRemoteOption";

describe("delete remote option row", () => {
  it("builds a label row with a native, unchecked checkbox and the catalogue caption", () => {
    const option = createDeleteRemoteOption("Also delete in Intervals.icu");

    expect(option.row.tagName).toBe("LABEL");
    expect(option.row.className).toBe(DELETE_REMOTE_OPTION_CLASS);
    expect(option.input.tagName).toBe("INPUT");
    expect(option.input.type).toBe("checkbox");
    expect(option.input.checked).toBe(false);
    expect(option.input.classList.contains("sb-delete-remote-option__input")).toBe(true);
    expect(option.input.hasAttribute("checked")).toBe(false);
    const caption = option.row.querySelector(".sb-delete-remote-option__label");
    expect(caption?.textContent).toBe("Also delete in Intervals.icu");
    expect(caption?.tagName).toBe("SPAN");
    // The box is the label's first child, so the caption toggles it.
    expect(option.row.firstElementChild === option.input).toBe(true);
    expect(option.row.lastElementChild === caption).toBe(true);
  });

  it("reports the checked state the owner reads when it builds the payload", () => {
    const option = createDeleteRemoteOption("Also delete in Intervals.icu");
    option.input.checked = true;
    expect(option.input.checked).toBe(true);
    option.input.checked = false;
    expect(option.input.checked).toBe(false);
  });

  it("names Intervals.icu as the one remote-delete destination", () => {
    // SYNC-13: Strava has no delete-activity operation and Garmin is pull-only.
    expect(DELETE_REMOTE_DESTINATION).toBe("intervals");
  });
});
