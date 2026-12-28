// Rail-foot device rows (ISSUE-234): the pure mapping from `devices_state()`
// rows to the NavRail's `{ label, tone }` prop — only live links (`ready` /
// `degraded`), `<kind> · <name> · <state>` in the shared device vocabulary,
// no sample data and no placeholder.

import { describe, expect, it } from "vitest";
import devicesStateFixture from "../../tests/fixtures/devices-state.json";
import type { DeviceLineDto, DeviceRowDto, DevicesDto } from "../ipc";
import { railDeviceRow, railDeviceRows } from "./deviceRail";

function line(overrides: Partial<DeviceLineDto> = {}): DeviceLineDto {
  return {
    id: "ble:device",
    name: "Test device",
    role: "power",
    state: "ready",
    control: false,
    simulation: false,
    resistance: false,
    power: true,
    cadence: false,
    heartRate: false,
    speed: false,
    missingCharacteristics: [],
    readOnlyReason: null,
    contention: null,
    connectionLimit: null,
    ready: true,
    ...overrides
  };
}

function row(overrides: Partial<DeviceLineDto> = {}, kind = "cyclingPower", signal = "good"): DeviceRowDto {
  return {
    line: line(overrides),
    kind,
    signal,
    sensor: kind === "trainer" ? null : { batteryPercent: null, bodyLocation: null }
  };
}

describe("railDeviceRows (ISSUE-234)", () => {
  it("lists the ready and degraded devices as kind · name · state with their tone", () => {
    const dto = structuredClone(devicesStateFixture) as unknown as DevicesDto;
    expect(railDeviceRows(dto)).toEqual([
      { label: "Trainer · Wahoo Kickr · Ready", tone: "success", state: "ready" },
      { label: "Power · Assioma Duo · Ready", tone: "success", state: "ready" },
      {
        label: "Heart rate · HRM-Pro Plus:123456 · Ready",
        tone: "success",
        state: "ready"
      }
    ]);
  });

  it("keeps a degraded device in warning and drops every device without a live link", () => {
    const rows: DeviceRowDto[] = [
      row({ id: "ble:t", name: "Wahoo Kickr", role: "control", state: "ready", ready: true }, "trainer"),
      row({ id: "ble:c", name: "Wahoo cadence", role: "cadence", state: "degraded", ready: false }, "speedCadence"),
      row({ id: "ble:h", name: "Garmin HRM", role: "heartRate", state: "lost", ready: false }, "heartRate"),
      row({ id: "ble:x", name: "Idle sensor", role: "power", state: "idle", ready: false }, "cyclingPower"),
      row({ id: "ble:y", name: "Scanning sensor", role: "power", state: "scanning", ready: false }, "cyclingPower"),
      row({ id: "ble:z", name: "Closed sensor", role: "power", state: "closed", ready: false }, "cyclingPower")
    ];
    expect(railDeviceRows({ devices: rows })).toEqual([
      { label: "Trainer · Wahoo Kickr · Ready", tone: "success", state: "ready" },
      {
        label: "Speed and cadence · Wahoo cadence · Degraded",
        tone: "warning",
        state: "degraded"
      }
    ]);
  });

  it("lists connecting and reconnecting rows in warning so the strip stays visible while a link is established", () => {
    const rows: DeviceRowDto[] = [
      row({ id: "ble:t", name: "Wahoo Kickr", role: "control", state: "connecting", ready: false }, "trainer"),
      row({ id: "ble:h", name: "Polar H10", role: "heartRate", state: "reconnecting", ready: false }, "heartRate")
    ];
    expect(railDeviceRows({ devices: rows })).toEqual([
      { label: "Trainer · Wahoo Kickr · Connecting", tone: "warning", state: "connecting" },
      { label: "Heart rate · Polar H10 · Reconnecting", tone: "warning", state: "reconnecting" }
    ]);
  });

  it("returns no row for a device without a live link and no list for a missing DTO", () => {
    expect(railDeviceRow(row({ state: "lost", ready: false }))).toBeNull();
    expect(railDeviceRows({ devices: [] })).toEqual([]);
    expect(railDeviceRows(null)).toEqual([]);
    expect(railDeviceRows(undefined)).toEqual([]);
    expect(railDeviceRows({ devices: null as unknown as DeviceRowDto[] })).toEqual([]);
  });
});
