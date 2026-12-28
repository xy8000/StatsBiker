// The capability matrix helpers (PLT-12, DSN-09, UI-45 / UI-46): the row and
// state catalogue words, and the one capability truth the pair surface and the
// Settings Devices card state their BLE / ANT+ availability from.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { describe, expect, it } from "vitest";
import { t } from "../copy/strings";
import type { CapabilityRowDto } from "../ipc";
import {
  capabilityAvailable,
  capabilityLabel,
  capabilityRowState,
  capabilityStateOf,
  capabilityStateText,
  capabilityStateWord
} from "./capabilities";

const FULL_MATRIX: CapabilityRowDto[] = [
  { row: "ble", state: "available" },
  { row: "ant", state: "notOnThisDevice" },
  { row: "backgroundRecording", state: "allowed" },
  { row: "notifications", state: "notAsked" },
  { row: "localNetwork", state: "allowed" }
];

describe("capability matrix helpers", () => {
  it("maps the capability row and state words; unknown words print as-is", () => {
    expect(capabilityLabel("ble")).toBe("BLE");
    expect(capabilityLabel("ant")).toBe("ANT+");
    expect(capabilityLabel("backgroundRecording")).toBe("Background recording");
    expect(capabilityLabel("notifications")).toBe("Notifications");
    expect(capabilityLabel("localNetwork")).toBe("Local network");
    expect(capabilityLabel("replication")).toBe("replication");
    expect(capabilityLabel("")).toBe("");
    expect(capabilityLabel(7 as unknown as string)).toBe("");
    expect(capabilityStateWord("available")).toBe("Available");
    expect(capabilityStateWord("notOnThisDevice")).toBe("Not on this device");
    expect(capabilityStateWord("allowed")).toBe("Allowed");
    expect(capabilityStateWord("denied")).toBe("Denied");
    expect(capabilityStateWord("notAsked")).toBe("Not asked");
    expect(capabilityStateWord("weird")).toBe("weird");
    expect(capabilityStateWord(null as unknown as string)).toBe("");
  });

  it("normalises one row's state word and prints `Unknown` when it carries none", () => {
    expect(capabilityStateOf({ row: "ble", state: "  allowed " })).toBe("allowed");
    expect(capabilityStateOf({ row: "ble", state: 7 as unknown as string })).toBe("");
    expect(capabilityStateOf({ row: "ble", state: "" })).toBe("");
    expect(capabilityStateOf(undefined as unknown as CapabilityRowDto)).toBe("");
    expect(capabilityStateOf(null as unknown as CapabilityRowDto)).toBe("");
    expect(capabilityStateText({ row: "ble", state: "" })).toBe(t("screens.diagnostics.unknown"));
    expect(capabilityStateText({ row: "ble", state: "denied" })).toBe("Denied");
    expect(capabilityStateText({ row: "ble", state: "available" })).toBe("Available");
  });

  it("finds a row of the capability matrix by its row word", () => {
    expect(capabilityRowState(FULL_MATRIX, "ble")).toBe("available");
    expect(capabilityRowState(FULL_MATRIX, "ant")).toBe("notOnThisDevice");
    expect(capabilityRowState(FULL_MATRIX, "backgroundRecording")).toBe("allowed");
    expect(capabilityRowState(FULL_MATRIX, "notifications")).toBe("notAsked");
    expect(capabilityRowState(FULL_MATRIX, "localNetwork")).toBe("allowed");
    // A missing row, an empty list, a malformed list and a row with no state.
    expect(capabilityRowState(FULL_MATRIX, "replication")).toBe("");
    expect(capabilityRowState([], "ble")).toBe("");
    expect(capabilityRowState(null, "ble")).toBe("");
    expect(capabilityRowState(undefined, "ble")).toBe("");
    expect(capabilityRowState({} as unknown as CapabilityRowDto[], "ble")).toBe("");
    expect(
      capabilityRowState([null as unknown as CapabilityRowDto, { row: "ble", state: "  " }], "ble")
    ).toBe("");
    expect(
      capabilityRowState(
        [undefined as unknown as CapabilityRowDto, { row: "ble", state: "available" }],
        "ble"
      )
    ).toBe("available");
  });

  it("reads `available` / `allowed` as usable and every other state as not available", () => {
    expect(capabilityAvailable(FULL_MATRIX, "ble")).toBe(true);
    expect(capabilityAvailable(FULL_MATRIX, "backgroundRecording")).toBe(true);
    expect(capabilityAvailable(FULL_MATRIX, "ant")).toBe(false);
    expect(capabilityAvailable(FULL_MATRIX, "notifications")).toBe(false);
    expect(capabilityAvailable(FULL_MATRIX, "localNetwork")).toBe(true);
    expect(capabilityAvailable(FULL_MATRIX, "replication")).toBe(false);
    expect(capabilityAvailable(null, "ble")).toBe(false);
    expect(capabilityAvailable(undefined, "ble")).toBe(false);
    expect(capabilityAvailable([{ row: "ble", state: "allowed" }], "ble")).toBe(true);
    expect(capabilityAvailable([{ row: "ble", state: "denied" }], "ble")).toBe(false);
    expect(capabilityAvailable([{ row: "ble", state: "notAsked" }], "ble")).toBe(false);
    expect(capabilityAvailable([{ row: "ble", state: "weird" }], "ble")).toBe(false);
  });
});
