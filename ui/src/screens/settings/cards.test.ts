// The Settings card copy formatters (pure move from
// `screens/Settings.test.ts`: the assertions are unchanged).

import { describe, expect, it } from "vitest";
import athleteSettingsFixture from "../../../tests/fixtures/athlete-settings.json";
import devicesStateFixture from "../../../tests/fixtures/devices-state.json";
import estimateMaxHrFixture from "../../../tests/fixtures/estimate-max-hr.json";
import saveMaxHrFixture from "../../../tests/fixtures/save-max-hr.json";
import type {
  AthleteSettingsDto,
  CapabilityRowDto,
  DevicesDto,
  StarterRestoreDto
} from "../../ipc";
import {
  athleteNameCaption,
  athleteNameValue,
  devicesCardValue,
  ftpCaption,
  maxHrCaption,
  maxHrValue,
  powerZoneName,
  starterRestoreText,
  sweetSpotText
} from "./cards";

function freshDto(): AthleteSettingsDto {
  return structuredClone(athleteSettingsFixture) as unknown as AthleteSettingsDto;
}

function measuredDto(): AthleteSettingsDto {
  return structuredClone(saveMaxHrFixture) as unknown as AthleteSettingsDto;
}

function estimatedDto(): AthleteSettingsDto {
  return structuredClone(estimateMaxHrFixture) as unknown as AthleteSettingsDto;
}

function freshDevices(): DevicesDto {
  return structuredClone(devicesStateFixture) as unknown as DevicesDto;
}

/** UI-46: the capability rows of the one capability read (`diagnostics()`). */
function capabilityRows(ble = true): CapabilityRowDto[] {
  return [
    { row: "ble", state: ble ? "available" : "notOnThisDevice" },
    { row: "ant", state: "notOnThisDevice" },
    { row: "backgroundRecording", state: "notOnThisDevice" },
    { row: "notifications", state: "allowed" }
  ];
}

/** UI-42: the default `restore_starter_workouts` answer — two added, three kept. */
function starterAnswer(): StarterRestoreDto {
  return {
    added: ["starter-norwegian-4x4", "starter-sweet-spot-3x20"],
    kept: ["starter-over-under-3x12", "starter-the-long-ride", "starter-vo2max-30-15"]
  };
}

describe("settings card copy", () => {
  it("labels the FTP caption and the max HR value/caption", () => {
    expect(ftpCaption(freshDto())).toBe("defaults to 200 W");
    expect(ftpCaption(measuredDto())).toBe("applies from the next segment boundary");

    expect(maxHrValue(freshDto())).toBe("Not set");
    expect(maxHrValue(measuredDto())).toBe("185");
    expect(maxHrCaption(freshDto())).toBe("");
    expect(maxHrCaption(measuredDto())).toBe("measured");
    expect(maxHrCaption(estimatedDto())).toBe("estimated ±10–12 bpm");
    // An unknown source word prints as-is (never a silent empty caption).
    expect(maxHrCaption({ maxHrBpm: 180, maxHrSource: "derived" })).toBe("derived");
    expect(maxHrCaption({ maxHrBpm: 180, maxHrSource: null })).toBe("");
  });
  it("labels the power-zone rows and the Sweet Spot band line", () => {
    expect(powerZoneName({ zone: "z1", name: "Active recovery" })).toBe("Z1 Active recovery");
    expect(powerZoneName({ zone: "z5", name: "VO₂max" })).toBe("Z5 VO₂max");
    // An unknown word prints as-is; an empty name keeps the word alone.
    expect(powerZoneName({ zone: "z9", name: "Sprint" })).toBe("z9 Sprint");
    expect(powerZoneName({ zone: "z3", name: "  " })).toBe("Z3");
    expect(powerZoneName({ zone: "", name: "Tempo" })).toBe("Tempo");
    // A malformed name falls back to the zone word alone.
    expect(powerZoneName({ zone: "z1", name: null as unknown as string })).toBe("Z1");
    expect(
      sweetSpotText({ name: "Sweet Spot", percentRange: "88–94 %", wattRange: "198–212 W" })
    ).toBe("Sweet Spot · 88–94 % · 198–212 W");
    expect(sweetSpotText({ name: "Sweet Spot", percentRange: "", wattRange: "198–212 W" })).toBe(
      "Sweet Spot · 198–212 W"
    );
    expect(sweetSpotText({ name: "", percentRange: "", wattRange: "" })).toBe("");
    // A malformed band field is dropped, never printed as a word.
    expect(
      sweetSpotText({
        name: "Sweet Spot",
        percentRange: null as unknown as string,
        wattRange: "198–212 W"
      })
    ).toBe("Sweet Spot · 198–212 W");
  });

  it("labels the Athlete-name card value and caption", () => {
    expect(athleteNameValue(freshDto())).toBe("Not set");
    expect(athleteNameValue({ athleteName: "Ada Lovelace" })).toBe("Ada Lovelace");
    expect(athleteNameValue({ athleteName: "  Ada Lovelace  " })).toBe("Ada Lovelace");
    expect(athleteNameValue({ athleteName: "   " })).toBe("Not set");
    // A malformed read (no string) falls back to the `Not set` state safely.
    expect(athleteNameValue({ athleteName: null as unknown as string })).toBe("Not set");
    expect(athleteNameCaption(freshDto())).toBe("");
    expect(athleteNameCaption({ athleteName: "Ada Lovelace" })).toBe(
      "shown in the navigation rail"
    );
    expect(athleteNameCaption({ athleteName: null as unknown as string })).toBe("");
  });

  it("formats the Devices and Cluster row values", () => {
    const devices = freshDevices();
    expect(devicesCardValue(devices, capabilityRows())).toBe("3 paired · BLE available");
    expect(devicesCardValue(devices, capabilityRows(false))).toBe(
      "BLE not available on this device"
    );
    // UI-46: the BLE statement reads the diagnostics capability matrix rows —
    // the `devices_state` DTO's own `capabilities` copy never decides it.
    const staleDevices = freshDevices();
    staleDevices.capabilities.ble = false;
    expect(devicesCardValue(staleDevices, capabilityRows(true))).toBe(
      "3 paired · BLE available"
    );
    // Malformed reads fall back safely (no capability rows → the capability
    // line, a missing devices array → 0 paired).
    expect(
      devicesCardValue({ devices: null as unknown as DevicesDto["devices"] }, null)
    ).toBe("BLE not available on this device");
    expect(
      devicesCardValue({ devices: null as unknown as DevicesDto["devices"] }, undefined)
    ).toBe("BLE not available on this device");
    expect(
      devicesCardValue({ devices: null as unknown as DevicesDto["devices"] }, capabilityRows(true))
    ).toBe("0 paired · BLE available");
    expect(
      devicesCardValue(devices, [{ row: "ble", state: "notOnThisDevice" }])
    ).toBe("BLE not available on this device");
  });

  it("formats the added/kept counts and tolerates a malformed DTO", () => {
    expect(starterRestoreText(starterAnswer())).toBe("2 added · 3 kept");
    expect(starterRestoreText({ added: [], kept: [] })).toBe("0 added · 0 kept");
    expect(
      starterRestoreText({ added: null, kept: undefined } as unknown as StarterRestoreDto)
    ).toBe("0 added · 0 kept");
  });
});
