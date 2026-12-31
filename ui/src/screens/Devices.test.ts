// <sb-screen-devices> DOM tests (UI-34, BLE plan order 12): the L08 wide
// table and the DEV-04 regulation line, the `DSN-01 · Devices — roles and
// states` detail panel (FTMS characteristics, ERG state, recording line,
// per-metric source priority), the Change role sheet, the Forget
// confirmation, the empty / error states, stale-answer guards and the module
// lifecycle.
//
// The token lint scans this file too (it sits under ui/src), so it carries no
// colour literal and no custom-property reference.

import { afterEach, describe, expect, it, vi } from "vitest";
import devicesEmptyFixture from "../../tests/fixtures/devices-empty.json";
import devicesStateFixture from "../../tests/fixtures/devices-state.json";
import deviceReadingsFixture from "../../tests/fixtures/device-readings.json";
import { t } from "../copy/strings";
import { createFixtureTransport } from "../fixtures/transport";
import { setTransport, type DeviceLineDto, type DeviceRowDto, type DeviceReadingsDto, type DevicesDto, type SensorFactsDto, type Transport } from "../ipc";
import {
  CHARACTERISTICS,
  DEVICES_ACTIONS,
  DEVICES_POLL_MS,
  ScreenDevices,
  VALUE_TYPES,
  characteristicVerdicts,
  deviceIsLive,
  deviceMetaText,
  deviceMetrics,
  devicePanelMetaText,
  ergRegulatesOnDeviceId,
  isReadOnly,
  liveCellState,
  liveValueText,
  priorityCellText,
  priorityOrderText,
  recordingText,
  regulationText,
  roleCaption,
  roleLabel,
  roleOptions,
  readingsSignature,
  roleRefusalKey,
  roleRefusalText,
  secondaryPowerText,
  sensorBatteryText,
  sensorFacts,
  sensorLocationText,
  sensorMeasurementText,
  signalBarsLit,
  signalWordLabel,
  staleMarkerText,
  stateSignature,
  targetSourceText,
  targetUnitText,
  valueTileState
} from "./Devices";
import * as Devices from "./Devices";
import { DEVICES_CHANGED_ACTION } from "./Pair";
import { deviceStateLabel, deviceTone } from "../lib/deviceStatus";
import type { ScreenContext } from "./screen";

const flush = async (turns = 40): Promise<void> => {
  for (let i = 0; i < turns; i += 1) await Promise.resolve();
};

function click(element: Element | null | undefined): void {
  if (element === null || element === undefined) throw new Error("click target missing");
  element.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
}

function press(element: Element | null | undefined, key: string): void {
  if (element === null || element === undefined) throw new Error("key target missing");
  element.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
}

function emitFrom(target: Element | null, detail: unknown): void {
  if (target === null) throw new Error("emit target missing");
  target.dispatchEvent(new CustomEvent("sb-action", { detail, bubbles: true }));
}

function devicesDto(): DevicesDto {
  return structuredClone(devicesStateFixture) as unknown as DevicesDto;
}

function emptyDto(): DevicesDto {
  return structuredClone(devicesEmptyFixture) as DevicesDto;
}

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

function dtoWith(devices: DeviceRowDto[], base: DevicesDto = devicesDto()): DevicesDto {
  const dto = base;
  dto.devices = devices;
  return dto;
}

/** The `SENSOR` block rows of a detail panel (HR-Tracker, ISSUE-236). */
function sensorRowsOf(panel: HTMLElement | null): HTMLElement[] {
  return [...(panel?.querySelectorAll<HTMLElement>(".sb-screen-devices__sensor-row") ?? [])];
}

/** A speed-and-cadence sensor with two role options beside the default pair. */
function cscDto(): DevicesDto {
  const dto = devicesDto();
  dto.devices.push(
    row(
      {
        id: "ble:csc",
        name: "Wahoo cadence",
        role: "cadence",
        cadence: true,
        speed: true,
        power: false
      },
      "speedCadence",
      "poor"
    )
  );
  const cadence = dto.priorities.find((entry) => entry.metric === "cadence");
  if (cadence !== undefined) cadence.deviceIds = ["ble:csc", "ble:aa:bb:cc:dd:ee:ff"];
  const speed = dto.priorities.find((entry) => entry.metric === "speed");
  if (speed !== undefined) speed.deviceIds = ["ble:csc"];
  return dto;
}

interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (error: unknown) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

interface Call {
  readonly command: string;
  readonly args: Record<string, unknown> | undefined;
}

interface World {
  readonly calls: Call[];
  readonly reject: Record<string, string>;
  readonly deferred: Record<string, Deferred<unknown>>;
  state: DevicesDto;
  readings: DeviceReadingsDto;
  readonly transport: Transport;
}

/** A stateful devices transport: the device commands update the world state. */
function deviceWorld(initial: DevicesDto): World {
  const state = structuredClone(initial) as DevicesDto;
  const world: World = {
    calls: [],
    reject: {},
    deferred: {},
    state,
    readings: structuredClone(deviceReadingsFixture) as unknown as DeviceReadingsDto,
    transport: (command, args) => {
      world.calls.push({ command, args });
      const held = world.deferred[command];
      if (held !== undefined) {
        delete world.deferred[command];
        return held.promise;
      }
      const refusal = world.reject[command];
      if (refusal !== undefined) {
        delete world.reject[command];
        return Promise.reject({ message: refusal, retryable: false });
      }
      if (command === "devices_state") return Promise.resolve(structuredClone(world.state));
      if (command === "device_readings") return Promise.resolve(structuredClone(world.readings));
      if (command === "set_device_role") {
        const deviceId = String(args?.deviceId ?? "");
        const role = String(args?.role ?? "");
        const entry = world.state.devices.find((candidate) => candidate.line.id === deviceId);
        if (entry !== undefined) entry.line.role = role;
        return Promise.resolve(world.state.devices.map((candidate) => structuredClone(candidate.line)));
      }
      if (command === "set_source_priority") {
        const metric = String(args?.metric ?? "");
        const order = Array.isArray(args?.order) ? (args.order as string[]) : [];
        const priority = world.state.priorities.find((entry) => entry.metric === metric);
        if (priority !== undefined) priority.deviceIds = [...order];
        const picked = order.find((id) => world.state.devices.some((entry) => entry.line.id === id));
        const resolved = world.state.resolved.find((entry) => entry.metric === metric);
        if (resolved !== undefined) {
          const pickedRow = world.state.devices.find((entry) => entry.line.id === picked);
          resolved.deviceId = picked ?? null;
          resolved.deviceName = pickedRow === undefined ? null : pickedRow.line.name;
        }
        return Promise.resolve({});
      }
      if (command === "forget_device") {
        const deviceId = String(args?.deviceId ?? "");
        world.state.devices = world.state.devices.filter((entry) => entry.line.id !== deviceId);
        for (const entry of world.state.priorities) {
          entry.deviceIds = entry.deviceIds.filter((id) => id !== deviceId);
        }
        for (const entry of world.state.resolved) {
          if (entry.deviceId === deviceId) {
            entry.deviceId = null;
            entry.deviceName = null;
          }
        }
        return Promise.resolve(structuredClone(world.state));
      }
      return createFixtureTransport("default")(command, args);
    }
  };
  return world;
}

interface Mounted {
  readonly root: HTMLElement;
  readonly screen: ScreenDevices;
  readonly headers: Array<{ title: string; subtitle: string }>;
  readonly footers: Array<{ label: string; action: string; disabled: boolean }>;
  readonly routed: Array<Record<string, unknown>>;
}

async function mountScreen(options: {
  fixture?: string;
  world?: World;
  settle?: number;
} = {}): Promise<Mounted> {
  setTransport(
    options.world !== undefined
      ? options.world.transport
      : createFixtureTransport(options.fixture ?? "default")
  );
  const root = document.createElement("div");
  document.body.append(root);
  const headers: Array<{ title: string; subtitle: string }> = [];
  const footers: Array<{ label: string; action: string; disabled: boolean }> = [];
  const routed: Array<Record<string, unknown>> = [];
  root.addEventListener("sb-action", (event) => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (
      typeof detail === "object" &&
      detail !== null &&
      typeof (detail as { route?: unknown }).route === "string"
    ) {
      routed.push(detail as Record<string, unknown>);
    }
  });
  const context: ScreenContext = {
    route: "devices",
    navigate: vi.fn(),
    wide: true,
    setHeader: (title: string, subtitle: string) => headers.push({ title, subtitle }),
    setFooterAction: (label: string, actionName: string, disabled = false) =>
      footers.push({ label, action: actionName, disabled })
  };
  Devices.mount(root, context);
  await flush(options.settle ?? 40);
  const screen = root.querySelector("sb-screen-devices") as ScreenDevices;
  return { root, screen, headers, footers, routed };
}

afterEach(() => {
  Devices.unmount();
  setTransport(null);
  document.body.replaceChildren();
});

describe("Devices helpers (UI-34)", () => {
  it("reads every list of a malformed state and readings answer defensively", () => {
    const malformed = {
      capabilities: { ble: false, ant: false, platform: null },
      devices: null,
      priorities: null,
      resolved: null,
      values: null,
      ergRegulatesOn: null
    } as unknown as DevicesDto & DeviceReadingsDto;
    expect(stateSignature(malformed)).toBe("false:false:|||");
    expect(readingsSignature(malformed)).toBe("||");
  });

  it("falls back to the empty list inside a row whose own lists are not arrays", () => {
    const base = devicesDto();
    const first = base.devices[0]!;
    const broken = {
      ...base,
      devices: [{ ...first, line: { ...first.line, missingCharacteristics: null } }],
      priorities: [{ metric: "power", deviceIds: null }]
    } as unknown as DevicesDto;
    expect(stateSignature(broken)).toContain("power=");

    const readings = {
      devices: [
        { deviceId: "d1", state: "ready", readings: null },
        { deviceId: "d2", state: "ready", readings: [{ metric: "power", value: null, stale: true, ageMs: null }] }
      ],
      values: null,
      ergRegulatesOn: null
    } as unknown as DeviceReadingsDto;
    expect(readingsSignature(readings)).toBe("|d1:ready:;d2:ready:power=stale@0|");
  });

  it("maps role, signal and label words with an as-is fallback", () => {
    expect(roleLabel("control")).toBe("Control");
    expect(roleLabel("heartRate")).toBe("Heart rate");
    expect(roleLabel("weird")).toBe("weird");
    expect(signalWordLabel("good")).toBe("Good");
    expect(signalWordLabel("fair")).toBe("Fair");
    expect(signalWordLabel("poor")).toBe("Poor");
    expect(signalWordLabel("unknown")).toBe("Unknown");
    expect(signalWordLabel("odd")).toBe("odd");
    expect(signalBarsLit("good")).toBe(3);
    expect(signalBarsLit("fair")).toBe(2);
    expect(signalBarsLit("poor")).toBe(1);
    expect(signalBarsLit("unknown")).toBe(0);
    expect(signalBarsLit("odd")).toBe(0);
  });

  it("reports the six characteristic verdicts from missingCharacteristics", () => {
    expect(CHARACTERISTICS).toHaveLength(6);
    const readOnly = line({
      missingCharacteristics: ["controlPoint", "simulation"],
      readOnlyReason: "FTMS Control Point missing"
    });
    const verdicts = characteristicVerdicts(readOnly);
    expect(verdicts.map((entry) => entry.word)).toEqual([
      "feature",
      "indoorBikeData",
      "controlPoint",
      "targetPower",
      "targetResistance",
      "simulation"
    ]);
    expect(verdicts.map((entry) => entry.verdict)).toEqual([
      "present",
      "present",
      "missing",
      "present",
      "present",
      "missing"
    ]);
    // A malformed DTO (missingCharacteristics not an array) reads all present.
    const broken = { ...line(), missingCharacteristics: null as unknown as string[] };
    expect(characteristicVerdicts(broken).every((entry) => entry.verdict === "present")).toBe(true);
    expect(isReadOnly(readOnly)).toBe(true);
    expect(isReadOnly(line())).toBe(false);
  });

  it("builds the sensor block rows from the DTO facts (ISSUE-236)", () => {
    // The measurement characteristic of each sensor kind, in catalogue words.
    expect(sensorMeasurementText("heartRate")).toBe("Heart Rate Measurement · 0x2A37");
    expect(sensorMeasurementText("cyclingPower")).toBe("Cycling Power Measurement · 0x2A63");
    expect(sensorMeasurementText("speedCadence")).toBe(
      "Cycling Speed and Cadence Measurement · 0x2A5B"
    );
    // A kind without a measurement word invents none.
    expect(sensorMeasurementText("trainer")).toBe("");
    expect(sensorMeasurementText("mystery")).toBe("");
    // The seven body sensor location words (0x2A38) and the as-is fallback.
    expect(sensorLocationText("other")).toBe("Other");
    expect(sensorLocationText("chest")).toBe("Chest");
    expect(sensorLocationText("wrist")).toBe("Wrist");
    expect(sensorLocationText("finger")).toBe("Finger");
    expect(sensorLocationText("hand")).toBe("Hand");
    expect(sensorLocationText("earLobe")).toBe("Ear lobe");
    expect(sensorLocationText("foot")).toBe("Foot");
    expect(sensorLocationText("tail")).toBe("tail");
    // `null` is `Not reported`, never `N.A.`.
    expect(sensorLocationText(null)).toBe(t("screens.devices.panel.sensor.notReported"));
    // The battery runs through formatPercent; `null` is `Not reported`.
    expect(sensorBatteryText(85)).toBe("85 %");
    expect(sensorBatteryText(0)).toBe("0 %");
    expect(sensorBatteryText(null)).toBe(t("screens.devices.panel.sensor.notReported"));

    // A sensor row whose DTO carries no facts: measurement plus two `Not reported`.
    const strap = row({ role: "heartRate", heartRate: true, power: false }, "heartRate");
    expect(sensorFacts(strap)).toEqual([
      {
        key: "measurement",
        labelKey: "screens.devices.panel.sensor.measurement.label",
        value: "Heart Rate Measurement · 0x2A37"
      },
      {
        key: "bodyLocation",
        labelKey: "screens.devices.panel.sensor.bodyLocation",
        value: "Not reported"
      },
      {
        key: "battery",
        labelKey: "screens.devices.panel.sensor.battery",
        value: "Not reported"
      }
    ]);
    // With sensor facts: the values come straight from the DTO.
    const facts: SensorFactsDto = { batteryPercent: 85, bodyLocation: "chest" };
    expect(sensorFacts({ ...strap, sensor: facts }).map((entry) => entry.value)).toEqual([
      "Heart Rate Measurement · 0x2A37",
      "Chest",
      "85 %"
    ]);
    // `sensor: null` (or a missing object) leaves only the measurement row.
    expect(sensorFacts({ ...strap, sensor: null }).map((entry) => entry.key)).toEqual([
      "measurement"
    ]);
    expect(
      sensorFacts({ ...strap, sensor: undefined as unknown as null }).map((entry) => entry.key)
    ).toEqual(["measurement"]);
    // An unknown kind never invents a measurement row; its facts still show.
    const mystery = { ...strap, kind: "mystery" };
    expect(sensorFacts({ ...mystery, sensor: null })).toEqual([]);
    expect(sensorFacts(mystery).map((entry) => entry.key)).toEqual(["bodyLocation", "battery"]);
  });

  it("offers every role a device can hold in the fixed order with the one-holder rule", () => {
    const control = row(
      {
        id: "ble:kickr",
        name: "Wahoo Kickr",
        role: "control",
        control: true,
        power: true,
        cadence: true
      },
      "trainer"
    );
    const second = row(
      {
        id: "ble:core",
        name: "KICKR CORE 87A9",
        role: "power",
        control: true,
        power: true,
        cadence: true
      },
      "trainer"
    );
    // The control trainer lists its current role only (no hand-over).
    expect(roleOptions(control.line, [control, second])).toEqual([
      { role: "control", disabled: false }
    ]);
    // No control holder: the second trainer may take Control (promotion).
    expect(roleOptions(second.line, [second])).toEqual([
      { role: "control", disabled: false },
      { role: "power", disabled: false },
      { role: "cadence", disabled: false }
    ]);
    // Another device holds Control: the option stays visible and disabled.
    expect(roleOptions(second.line, [control, second])).toEqual([
      { role: "control", disabled: true },
      { role: "power", disabled: false },
      { role: "cadence", disabled: false }
    ]);
    // A metric the line does not report is hidden, never disabled; the current
    // role stays at its canonical position.
    expect(roleOptions(line({ role: "cadence", power: false, cadence: true, speed: true }), []))
      .toEqual([
        { role: "cadence", disabled: false },
        { role: "speed", disabled: false }
      ]);
    expect(roleOptions(line({ role: "heartRate", power: true, heartRate: false }), [])).toEqual([
      { role: "power", disabled: false },
      { role: "heartRate", disabled: false }
    ]);
    // A metric-only meter or a read-only trainer never lists Control.
    expect(roleOptions(line({ control: false, power: true }), [control])).toEqual([
      { role: "power", disabled: false }
    ]);
    // An unknown current role still appears (canonical positions for the five
    // known words, the leftover at the end).
    expect(
      roleOptions(
        line({ role: "resistance", control: false, power: false, cadence: false, heartRate: false, speed: false }),
        []
      )
    ).toEqual([{ role: "resistance", disabled: false }]);
  });

  it("captions the sheet per device shape and maps the role-refusal vocabulary", () => {
    const control = row(
      { id: "ble:kickr", name: "Wahoo Kickr", role: "control", control: true, power: true },
      "trainer"
    );
    const second = row(
      { id: "ble:core", name: "KICKR CORE 87A9", role: "power", control: true, power: true },
      "trainer"
    );
    const strap = row(
      { id: "ble:strap", name: "HRM-Pro Plus", role: "heartRate", heartRate: true, power: false },
      "heartRate"
    );
    const meter = row({ id: "ble:meter", name: "Assioma Duo", role: "power", power: true, cadence: true });
    expect(roleCaption(control.line, [control, second])).toBe(
      "The control trainer keeps Control while it is connected."
    );
    expect(roleCaption(second.line, [control, second])).toBe("Control is held by Wahoo Kickr.");
    expect(roleCaption(second.line, [second])).toBe("");
    expect(roleCaption(strap.line, [control, strap])).toBe("This device measures one metric only.");
    expect(roleCaption(meter.line, [control, meter])).toBe("");
    expect(
      roleRefusalKey({
        message: "wire",
        retryable: false,
        copyKey: "screens.devices.roleSheet.refused.controlHeld"
      })
    ).toBe("screens.devices.roleSheet.refused.controlHeld");
    expect(roleRefusalKey({ message: "wire", retryable: false, reason: "metricMissing" })).toBe(
      "screens.devices.roleSheet.refused.metricMissing"
    );
    expect(
      roleRefusalKey({
        message: "wire",
        retryable: false,
        reason: "elsewhere",
        copyKey: "other.key"
      })
    ).toBe("screens.devices.roleSheet.refused.unknown");
    expect(roleRefusalKey(null)).toBe("screens.devices.roleSheet.refused.unknown");
    expect(roleRefusalKey({ message: "wire", retryable: false })).toBe(
      "screens.devices.roleSheet.refused.unknown"
    );
    expect(roleRefusalText({ message: "wire", retryable: false, reason: "notControllable" })).toBe(
      "This device cannot take Control — it has no Control Point."
    );
  });

  it("lists the editable metrics from capabilities and the priority lists", () => {
    const dto = devicesDto();
    const assioma = dto.devices[1] as DeviceRowDto;
    expect(deviceMetrics(assioma.line, dto.priorities)).toEqual(["power"]);
    const kickr = dto.devices[0] as DeviceRowDto;
    expect(deviceMetrics(kickr.line, dto.priorities)).toEqual(["power", "cadence"]);
    // A device whose flags are all false is listed only where a priority names it.
    const ghost = line({ id: "ble:ghost", power: false });
    const listed = [
      { metric: "power", deviceIds: [] },
      { metric: "heartRate", deviceIds: ["ble:ghost"] }
    ];
    expect(deviceMetrics(ghost, listed)).toEqual(["heartRate"]);
    expect(deviceMetrics(ghost, [])).toEqual([]);
  });

  it("renders the priority cell word from role, read-only and rank", () => {
    const dto = devicesDto();
    const kickr = dto.devices[0] as DeviceRowDto;
    const assioma = dto.devices[1] as DeviceRowDto;
    expect(priorityCellText(kickr, dto)).toBe("CONTROL");
    expect(priorityCellText(assioma, dto)).toBe("PRIORITY 1");
    const readOnly = row({ role: "control", readOnlyReason: "FTMS Control Point missing" });
    expect(priorityCellText(readOnly, dto)).toBe("READ-ONLY");
    // Not named in the role's priority list -> no rank.
    expect(priorityCellText(row({ id: "ble:x", role: "power" }), dto)).toBe("—");
    // A role that is not a metric (unknown role word) has no priority row.
    expect(priorityCellText(row({ id: "ble:y", role: "bogus", power: false }), dto)).toBe("—");
    // A malformed DTO (priorities not an array) reads as no preference.
    const broken = dtoWith([], dto);
    (broken as { priorities: unknown }).priorities = null;
    expect(priorityCellText(assioma, broken)).toBe("—");
  });

  it("assembles the ERG regulation line and hides it for half-filled states", () => {
    expect(regulationText(devicesDto())).toBe(
      "ERG regulates on Wahoo Kickr · Assioma Duo records only"
    );
    const noControl = devicesDto();
    noControl.devices = noControl.devices.filter((entry) => entry.line.role !== "control");
    expect(regulationText(noControl)).toBe("");
    const unnamed = devicesDto();
    const control = unnamed.devices[0];
    if (control !== undefined) control.line.name = "";
    expect(regulationText(unnamed)).toBe("");
    const noPower = devicesDto();
    const power = noPower.resolved.find((entry) => entry.metric === "power");
    if (power !== undefined) power.deviceName = null;
    expect(regulationText(noPower)).toBe("");
    const noPowerRow = devicesDto();
    noPowerRow.resolved = noPowerRow.resolved.filter((entry) => entry.metric !== "power");
    expect(regulationText(noPowerRow)).toBe("");
    const broken = devicesDto();
    (broken as { devices: unknown }).devices = null;
    (broken as { resolved: unknown }).resolved = null;
    expect(regulationText(broken)).toBe("");
  });

  it("composes the RECORDING line and the priority order text", () => {
    expect(recordingText(line({ power: true, cadence: true }))).toBe(
      "Power + Cadence · still recorded"
    );
    expect(recordingText(line({ power: false, heartRate: true }))).toBe(
      "Heart rate · still recorded"
    );
    expect(recordingText(line({ power: false }))).toBe("N.A.");
    const dto = devicesDto();
    expect(priorityOrderText(["ble:11:22:33:44:55:66", "ble:aa:bb:cc:dd:ee:ff"], dto.devices)).toBe(
      "Assioma Duo · Wahoo Kickr"
    );
    expect(priorityOrderText(["ble:ghost", "ble:aa:bb:cc:dd:ee:ff"], dto.devices)).toBe(
      "ble:ghost · Wahoo Kickr"
    );
    expect(priorityOrderText([], dto.devices)).toBe("—");
  });
});

describe("Devices module lifecycle and truthful state (UI-34, ISSUE-234)", () => {
  it("adds no meta line when the role word repeats the kind and names a lost device Not connected in warning", async () => {
    const dto = devicesDto();
    const assioma = dto.devices[1] as DeviceRowDto;
    expect(deviceMetaText(assioma)).toBe("");
    expect(devicePanelMetaText(assioma)).toBe("Power");
    const kickr = dto.devices[0] as DeviceRowDto;
    expect(deviceMetaText(kickr)).toBe("Control");
    expect(devicePanelMetaText(kickr)).toBe("Trainer · Control");
    expect(
      deviceMetaText(row({ role: "control", readOnlyReason: "FTMS Control Point missing" }))
    ).toBe(t("screens.devices.readOnly"));

    // The remembered-but-not-connected device (state lost) reads
    // `Not connected` with the warning tone, not the danger red.
    const lost = row({ id: "ble:hr", name: "Garmin HRM", role: "heartRate", state: "lost", ready: false }, "heartRate", "unknown");
    expect(deviceStateLabel("lost")).toBe("Not connected");
    expect(deviceTone(lost.line)).toBe("warning");
    const world = deviceWorld(dtoWith([kickr, assioma, lost]));
    const mounted = await mountScreen({ world });
    const rows = [...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    expect(rows).toHaveLength(3);
    const strap = rows[2] as HTMLElement;
    expect(strap.getAttribute("data-state")).toBe("lost");
    expect(strap.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe(
      "Not connected"
    );
    expect(
      strap.querySelector(".sb-screen-devices__connection-cell")?.getAttribute("data-tone")
    ).toBe("warning");
    // Its Device cell has no meta line (Heart rate says it once).
    expect(strap.querySelector(".sb-screen-devices__device-meta")).toBeNull();
  });

  it("shows the state word plus the shared busy ring on a connecting row and none on a ready row (device report F2)", async () => {
    const dto = devicesDto();
    const kickr = dto.devices[0] as DeviceRowDto;
    const connecting = row(
      { id: "ble:hr2", name: "Polar H10", role: "heartRate", state: "connecting", heartRate: true, ready: false },
      "heartRate",
      "unknown"
    );
    const world = deviceWorld(dtoWith([kickr, connecting]));
    const mounted = await mountScreen({ world });
    const rows = [...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    expect(rows).toHaveLength(2);

    const connectingRow = rows[1] as HTMLElement;
    expect(connectingRow.getAttribute("data-state")).toBe("connecting");
    expect(connectingRow.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe(
      "Connecting"
    );
    const ring = connectingRow.querySelector(".sb-screen-devices__connection-line .sb-spinner");
    expect(ring?.className).toBe("sb-spinner sb-device-status__ring");
    expect(ring?.getAttribute("aria-hidden")).toBe("true");
    expect(
      connectingRow.querySelector(".sb-screen-devices__connection-cell")?.getAttribute("data-tone")
    ).toBe("warning");

    // A ready row keeps its word and draws no ring.
    expect(rows[0]?.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe(
      "Ready"
    );
    expect(rows[0]?.querySelector(".sb-spinner")).toBeNull();
  });

  it("mounts the wide surface, tolerates a missing header writer and unmounts idempotently", async () => {
    setTransport(createFixtureTransport("default"));
    const root = document.createElement("div");
    document.body.append(root);
    const context: ScreenContext = { route: "devices", navigate: vi.fn(), wide: true };
    Devices.mount(root, context);
    await flush();
    const screen = root.querySelector("sb-screen-devices");
    expect(screen?.getAttribute("data-layout")).toBe("wide");
    expect(screen?.querySelector("sb-screen-header-phone")).toBeNull();
    // ISSUE-249: `Add device` is the shell footer's primary, not a body row.
    expect(screen?.querySelector(".sb-screen-devices__toolbar")).toBeNull();
    expect(screen?.querySelector(".sb-screen-devices__add")).toBeNull();
    expect(() => Devices.update({ devices: [] })).not.toThrow();
    Devices.unmount();
    expect(root.querySelector("sb-screen-devices")).toBeNull();
    expect(() => Devices.unmount()).not.toThrow();
  });

  it("emits one devicesChanged action after each successful device command (ISSUE-234)", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const changed: unknown[] = [];
    document.body.addEventListener("sb-action", (event) => {
      const detail = (event as CustomEvent<unknown>).detail;
      if (
        typeof detail === "object" &&
        detail !== null &&
        (detail as { name?: unknown }).name === DEVICES_CHANGED_ACTION
      ) {
        changed.push(detail);
      }
    });

    // set_source_priority (first row = Wahoo Kickr; move it in front of power).
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    click(
      screen.querySelector(
        '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
      )
    );
    await flush();
    expect(changed).toHaveLength(1);

    // set_device_role (Wahoo cadence -> Speed).
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector('.sb-screen-devices__role-option[data-role="speed"]'));
    await flush();
    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    expect(changed).toHaveLength(2);

    // Forget device (confirm the dialog).
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    click(screen.querySelector(".sb-dialog-danger sb-button-primary"));
    await flush();
    expect(changed).toHaveLength(3);
  });
});

describe("Devices wide table and regulation line (UI-34)", () => {
  it("renders the wide L08 table from devices_state: six columns, three rows, tones, bars, priority", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;

    expect(world.calls.filter((call) => call.command === "devices_state")).toHaveLength(1);
    expect(mounted.headers.at(-1)).toEqual({ title: "Devices", subtitle: "" });
    expect(screen.querySelector("sb-screen-header-phone")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__layout")?.hidden).toBe(false);
    // The role="table" element is the shared rounded surface itself.
    const tableSurface = screen.querySelector(".sb-screen-devices__table");
    expect(tableSurface?.getAttribute("role")).toBe("table");
    expect(tableSurface?.classList.contains("sb-table-surface")).toBe(true);

    // ISSUE-249: `Add device` is written to the wide shell footer, not drawn
    // in a body row of the screen.
    expect(mounted.footers.at(-1)).toEqual({
      label: "Add device",
      action: DEVICES_ACTIONS.add,
      disabled: false
    });
    expect(screen.querySelector(".sb-screen-devices__toolbar")).toBeNull();
    expect(screen.querySelector(".sb-screen-devices__add")).toBeNull();

    const headers = [...screen.querySelectorAll(".sb-screen-devices__header-cell")].map(
      (cell) => `${cell.getAttribute("data-column")}:${cell.textContent}`
    );
    expect(headers).toEqual([
      "category:Category",
      "device:Device",
      "live:Live",
      "connection:Connection",
      "signal:Signal",
      "priority:Priority"
    ]);

    const rows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    expect(rows).toHaveLength(3);
    const kickr = rows[0] as HTMLElement;
    const assioma = rows[1] as HTMLElement;
    const strap = rows[2] as HTMLElement;
    expect(kickr.getAttribute("data-device-id")).toBe("ble:aa:bb:cc:dd:ee:ff");
    expect(kickr.getAttribute("data-kind")).toBe("trainer");
    expect(kickr.getAttribute("data-role")).toBe("control");
    expect(kickr.getAttribute("data-state")).toBe("ready");
    expect(kickr.getAttribute("data-readonly")).toBe("false");
    expect(kickr.getAttribute("data-selected")).toBe("false");
    expect(kickr.getAttribute("aria-selected")).toBe("false");
    expect(kickr.getAttribute("role")).toBe("row");
    expect(kickr.getAttribute("tabindex")).toBe("0");
    expect(kickr.querySelector('[data-column="category"]')?.textContent).toBe("Trainer");
    expect(kickr.querySelector(".sb-screen-devices__device-name")?.textContent).toBe("Wahoo Kickr");
    const kickrName = kickr.querySelector<HTMLElement>(".sb-screen-devices__device-name");
    expect(kickrName?.classList.contains("sb-name-cell")).toBe(true);
    expect(kickrName?.getAttribute("title")).toBe("Wahoo Kickr");
    expect(kickr.querySelector(".sb-screen-devices__device-meta")?.textContent).toBe("Control");
    const connector = kickr.querySelector('.sb-screen-devices__connection-cell');
    expect(connector?.getAttribute("data-tone")).toBe("success");
    expect(connector?.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe(
      "Ready"
    );
    expect(connector?.querySelector(".sb-screen-devices__connection-meta")).toBeNull();
    const signal = kickr.querySelector(".sb-screen-devices__signal");
    expect(signal?.getAttribute("data-signal")).toBe("good");
    expect(signal?.querySelector(".sb-screen-devices__signal-word")?.textContent).toBe("Good");
    expect(
      [...(signal?.querySelectorAll(".sb-screen-devices__signal-bar") ?? [])].map((bar) =>
        bar.getAttribute("data-lit")
      )
    ).toEqual(["true", "true", "true"]);
    expect(kickr.querySelector('[data-column="priority"]')?.textContent).toBe("CONTROL");

    expect(assioma.querySelector('[data-column="category"]')?.textContent).toBe("Power");
    // ISSUE-234: the meta line is dropped when the role word repeats the kind
    // word (`Power / Assioma Duo`, not `Power / Assioma Duo / Power`).
    expect(assioma.querySelector(".sb-screen-devices__device-meta")).toBeNull();
    const assiomaSignal = assioma.querySelector(".sb-screen-devices__signal");
    expect(assiomaSignal?.getAttribute("data-signal")).toBe("fair");
    expect(assiomaSignal?.querySelector(".sb-screen-devices__signal-word")?.textContent).toBe("Fair");
    expect(
      [...(assiomaSignal?.querySelectorAll(".sb-screen-devices__signal-bar") ?? [])].map((bar) =>
        bar.getAttribute("data-lit")
      )
    ).toEqual(["true", "true", "false"]);
    expect(assioma.querySelector('[data-column="priority"]')?.textContent).toBe("PRIORITY 1");

    // The Garmin strap row (HR-Tracker, ISSUE-236): category Heart rate, no
    // repeated role meta line, connected in success, heart-rate priority 1.
    expect(strap.getAttribute("data-kind")).toBe("heartRate");
    expect(strap.querySelector('[data-column="category"]')?.textContent).toBe("Heart rate");
    expect(strap.querySelector(".sb-screen-devices__device-name")?.textContent).toBe(
      "HRM-Pro Plus:123456"
    );
    expect(strap.querySelector(".sb-screen-devices__device-meta")).toBeNull();
    expect(
      strap.querySelector(".sb-screen-devices__connection-cell")?.getAttribute("data-tone")
    ).toBe("success");
    expect(strap.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe("Ready");
    expect(strap.querySelector('[data-column="priority"]')?.textContent).toBe("PRIORITY 1");

    const regulation = screen.querySelector<HTMLElement>(".sb-screen-devices__regulation");
    expect(regulation?.hidden).toBe(false);
    expect(regulation?.textContent).toBe(
      "ERG regulates on Wahoo Kickr · Assioma Duo records only"
    );
    // No detail panel, no dialog until a row or action asks for one.
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__panel")?.hidden).toBe(true);
    expect(screen.querySelector(".sb-screen-devices__layout")?.getAttribute("data-detail")).toBe(
      "false"
    );
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__action-error")?.hidden).toBe(
      true
    );
  });

  it("renders the read-only row, the signal words and the tone variants (devices-fault fixture)", async () => {
    const mounted = await mountScreen({ fixture: "devices-fault" });
    const rows = [...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    expect(rows).toHaveLength(4);

    const kickr = rows[0] as HTMLElement;
    expect(kickr.getAttribute("data-readonly")).toBe("true");
    expect(kickr.querySelector(".sb-screen-devices__device-meta")?.textContent).toBe(
      "Read-only · FTMS without Control Point"
    );
    expect(
      kickr.querySelector(".sb-screen-devices__connection-cell")?.getAttribute("data-tone")
    ).toBe("success");
    expect(
      kickr.querySelector(".sb-screen-devices__connection-meta")?.textContent
    ).toBe("ERG disabled");
    expect(kickr.querySelector('[data-column="priority"]')?.textContent).toBe("READ-ONLY");

    // Heart rate strap: a remembered, switched-off device reads `Not
    // connected` in warning (ISSUE-234), no signal reading (unknown, 0 bars).
    const strap = rows[2] as HTMLElement;
    expect(strap.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe(
      "Not connected"
    );
    expect(
      strap.querySelector(".sb-screen-devices__connection-cell")?.getAttribute("data-tone")
    ).toBe("warning");
    const strapSignal = strap.querySelector(".sb-screen-devices__signal");
    expect(strapSignal?.getAttribute("data-signal")).toBe("unknown");
    expect(strapSignal?.querySelector(".sb-screen-devices__signal-word")?.textContent).toBe(
      "Unknown"
    );
    expect(
      [...(strapSignal?.querySelectorAll(".sb-screen-devices__signal-bar") ?? [])].map((bar) =>
        bar.getAttribute("data-lit")
      )
    ).toEqual(["false", "false", "false"]);

    // Speed-and-cadence sensor: degraded (warning tone), poor signal (1 bar).
    const csc = rows[3] as HTMLElement;
    expect(csc.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe("Degraded");
    const cscSignal = csc.querySelector(".sb-screen-devices__signal");
    expect(cscSignal?.getAttribute("data-signal")).toBe("poor");
    expect(cscSignal?.querySelector(".sb-screen-devices__signal-word")?.textContent).toBe("Poor");
    expect(
      [...(cscSignal?.querySelectorAll(".sb-screen-devices__signal-bar") ?? [])].map((bar) =>
        bar.getAttribute("data-lit")
      )
    ).toEqual(["true", "false", "false"]);
    expect(mounted.screen.querySelector(".sb-screen-devices__regulation")?.textContent).toBe(
      "ERG regulates on Wahoo Kickr · Assioma Duo records only"
    );
  });

  it("maps a lost device to Not connected in warning and hides the regulation line without a control device", async () => {
    const dto = devicesDto();
    const kickr = dto.devices[0] as DeviceRowDto;
    kickr.line.state = "lost";
    kickr.line.ready = false;
    kickr.line.role = "power";
    const world = deviceWorld(dto);
    const mounted = await mountScreen({ world });
    const rowEl = mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__row");
    expect(rowEl?.querySelector(".sb-screen-devices__connection-word")?.textContent).toBe(
      "Not connected"
    );
    expect(
      rowEl?.querySelector(".sb-screen-devices__connection-cell")?.getAttribute("data-tone")
    ).toBe("warning");
    expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__regulation")?.hidden).toBe(
      true
    );
  });

  it("selects a row by click and keyboard and opens the DSN-01 detail panel", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const panel = screen.querySelector<HTMLElement>(".sb-screen-devices__panel");

    // A click on the header cell selects nothing.
    click(screen.querySelector(".sb-screen-devices__header-cell"));
    expect(screen.selectedId).toBeNull();

    const rows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    click(rows[0]?.querySelector(".sb-screen-devices__device-name") ?? null);
    await flush();
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");
    const selectedRow = screen.querySelector<HTMLElement>(".sb-screen-devices__row");
    expect(selectedRow?.getAttribute("data-selected")).toBe("true");
    expect(selectedRow?.getAttribute("aria-selected")).toBe("true");
    expect(panel?.hidden).toBe(false);
    expect(screen.querySelector(".sb-screen-devices__layout")?.getAttribute("data-detail")).toBe(
      "true"
    );
    expect(panel?.querySelector(".sb-screen-devices__panel-title")?.textContent).toBe("Wahoo Kickr");
    const panelTitle = panel?.querySelector<HTMLElement>(".sb-screen-devices__panel-title");
    expect(panelTitle?.classList.contains("sb-name-cell")).toBe(true);
    expect(panelTitle?.getAttribute("title")).toBe("Wahoo Kickr");
    const priorityName = panel?.querySelector<HTMLElement>(".sb-screen-devices__priority-name");
    expect(priorityName).not.toBeNull();
    expect(priorityName?.classList.contains("sb-name-cell")).toBe(true);
    expect(priorityName?.getAttribute("title")).toBe(priorityName?.textContent);
    expect(panel?.querySelector(".sb-screen-devices__panel-meta")?.textContent).toBe(
      "Trainer · Control"
    );
    expect(panel?.querySelector(".sb-screen-devices__characteristics sb-section-label")?.textContent).toBe(
      t("screens.devices.panel.characteristics")
    );
    expect(panel?.querySelector(".sb-screen-devices__erg sb-section-label")?.textContent).toBe(
      t("screens.devices.panel.erg")
    );

    // The six FTMS characteristics all read present on the healthy trainer.
    const characteristics = [...(panel?.querySelectorAll<HTMLElement>(".sb-screen-devices__characteristic") ?? [])];
    expect(characteristics).toHaveLength(6);
    expect(characteristics.map((entry) => entry.getAttribute("data-verdict"))).toEqual([
      "present",
      "present",
      "present",
      "present",
      "present",
      "present"
    ]);
    expect(characteristics[0]?.querySelector(".sb-screen-devices__characteristic-name")?.textContent).toBe(
      "Feature · 0x2ACC"
    );
    expect(
      characteristics[0]?.querySelector(".sb-screen-devices__characteristic-verdict")?.textContent
    ).toBe("present");

    // ERG stays enabled on a controllable trainer, recording stays listed.
    const erg = panel?.querySelector<HTMLElement>(".sb-screen-devices__erg");
    expect(erg?.getAttribute("data-state")).toBe("enabled");
    expect(erg?.querySelector(".sb-screen-devices__erg-state")?.textContent).toBe("Enabled");
    expect(erg?.querySelector<HTMLElement>(".sb-screen-devices__erg-reason")?.hidden).toBe(true);
    expect(erg?.querySelector(".sb-screen-devices__recording")?.textContent).toBe(
      "Power + Cadence · still recorded"
    );

    // The source priority rows for the metrics the trainer measures.
    const items = [...(panel?.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item") ?? [])];
    expect(items.map((entry) => entry.getAttribute("data-metric"))).toEqual(["power", "cadence"]);
    expect(items[0]?.querySelector(".sb-screen-devices__priority-order")?.textContent).toBe(
      "Assioma Duo · Wahoo Kickr"
    );
    expect(items[0]?.querySelector("sb-button-secondary")?.hasAttribute("disabled")).toBe(false);
    expect(items[1]?.querySelector(".sb-screen-devices__priority-order")?.textContent).toBe(
      "Wahoo Kickr"
    );
    expect(items[1]?.querySelector("sb-button-secondary")?.hasAttribute("disabled")).toBe(true);

    // The footer actions are the two secondary buttons of the master.
    expect(panel?.querySelectorAll(".sb-screen-devices__panel-footer > sb-button-secondary")).toHaveLength(2);
    expect(screen.querySelector(".sb-screen-devices__change-role")?.textContent).toBe("Change role");
    expect(screen.querySelector(".sb-screen-devices__forget")?.textContent).toBe("Forget");
    expect(screen.forgetDeviceId).toBeNull();

    // Clicking the same row again is a no-op; a keyboard Enter on the other
    // row switches the panel.
    click(selectedRow);
    await flush();
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");

    const second = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[1] as HTMLElement;
    press(second, "x");
    await flush();
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");
    press(second, "Enter");
    await flush();
    expect(screen.selectedId).toBe("ble:11:22:33:44:55:66");
    const assiomaPanel = screen.querySelector<HTMLElement>(".sb-screen-devices__panel");
    expect(assiomaPanel?.querySelector(".sb-screen-devices__panel-title")?.textContent).toBe(
      "Assioma Duo"
    );
    // The panel meta follows the same rule: role == kind prints the kind once.
    expect(assiomaPanel?.querySelector(".sb-screen-devices__panel-meta")?.textContent).toBe(
      "Power"
    );
    // A power meter is a sensor: its panel is the SENSOR block, never the
    // trainer's FTMS characteristics, ERG state or recording line (ISSUE-236).
    expect(assiomaPanel?.querySelector(".sb-screen-devices__characteristics")).toBeNull();
    expect(assiomaPanel?.querySelector(".sb-screen-devices__erg")).toBeNull();
    expect(assiomaPanel?.querySelector(".sb-screen-devices__recording")).toBeNull();
    const assiomaFacts = sensorRowsOf(assiomaPanel);
    expect(assiomaFacts.map((entry) => entry.getAttribute("data-fact"))).toEqual([
      "measurement",
      "bodyLocation",
      "battery"
    ]);
    expect(assiomaFacts[0]?.querySelector(".sb-screen-devices__sensor-label")?.textContent).toBe(
      "Measurement"
    );
    expect(assiomaFacts[0]?.querySelector(".sb-screen-devices__sensor-value")?.textContent).toBe(
      "Cycling Power Measurement · 0x2A63"
    );
    // A sensor that reports neither fact reads `Not reported`, never `N.A.`.
    expect(assiomaFacts[1]?.querySelector(".sb-screen-devices__sensor-value")?.textContent).toBe(
      "Not reported"
    );
    expect(assiomaFacts[2]?.querySelector(".sb-screen-devices__sensor-value")?.textContent).toBe(
      "Not reported"
    );
    expect(assiomaPanel?.querySelector(".sb-screen-devices__sensor sb-section-label")?.textContent).toBe(
      "Sensor"
    );
    const assiomaItems = [...(assiomaPanel?.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item") ?? [])];
    expect(assiomaItems.map((entry) => entry.getAttribute("data-metric"))).toEqual(["power"]);
    expect(assiomaItems[0]?.querySelector("sb-button-secondary")?.hasAttribute("disabled")).toBe(
      true
    );

    // The Garmin strap's panel (HR-Tracker, ISSUE-236): measurement, the body
    // sensor location and the battery from the DTO, no trainer vocabulary.
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[2] as HTMLElement, "Enter");
    await flush();
    const strapPanel = screen.querySelector<HTMLElement>(".sb-screen-devices__panel");
    expect(strapPanel?.querySelector(".sb-screen-devices__panel-title")?.textContent).toBe(
      "HRM-Pro Plus:123456"
    );
    expect(strapPanel?.querySelector(".sb-screen-devices__panel-meta")?.textContent).toBe(
      "Heart rate"
    );
    expect(strapPanel?.textContent).not.toContain("FTMS");
    expect(strapPanel?.textContent).not.toContain("ERG");
    expect(strapPanel?.textContent).not.toContain("still recorded");
    const strapFacts = sensorRowsOf(strapPanel);
    expect(strapFacts.map((entry) => entry.getAttribute("data-fact"))).toEqual([
      "measurement",
      "bodyLocation",
      "battery"
    ]);
    expect(
      strapFacts.map((entry) => entry.querySelector(".sb-screen-devices__sensor-label")?.textContent)
    ).toEqual(["Measurement", "Body sensor location", "Battery"]);
    expect(
      strapFacts.map((entry) => entry.querySelector(".sb-screen-devices__sensor-value")?.textContent)
    ).toEqual(["Heart Rate Measurement · 0x2A37", "Chest", "85 %"]);
    // Its one metric is already the heart-rate source: the button is disabled.
    const strapItems = [...(strapPanel?.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item") ?? [])];
    expect(strapItems.map((entry) => entry.getAttribute("data-metric"))).toEqual(["heartRate"]);
    expect(strapItems[0]?.querySelector(".sb-screen-devices__priority-order")?.textContent).toBe(
      "HRM-Pro Plus:123456"
    );
    expect(strapItems[0]?.querySelector("sb-button-secondary")?.hasAttribute("disabled")).toBe(
      true
    );
    // Both branches keep the two footer actions.
    expect(strapPanel?.querySelectorAll(".sb-screen-devices__panel-footer > sb-button-secondary")).toHaveLength(2);

    // Space selects too; a keydown without a row is ignored.
    const first = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[0] as HTMLElement;
    press(first, " ");
    await flush();
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");
    press(screen.querySelector(".sb-screen-devices__table"), "Enter");
    await flush();
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");

    // A ghost row id outside the DTO is ignored.
    const ghost = document.createElement("div");
    ghost.setAttribute("data-device-id", "ble:ghost");
    screen.querySelector(".sb-screen-devices__table")?.append(ghost);
    click(ghost);
    await flush();
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");
  });

  it("shows the read-only verdicts and the disabled ERG state with its reason", async () => {
    const mounted = await mountScreen({ fixture: "devices-fault" });
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    const panel = screen.querySelector<HTMLElement>(".sb-screen-devices__panel");
    expect(panel?.querySelector(".sb-screen-devices__panel-title")?.textContent).toBe("Wahoo Kickr");
    const verdicts = [...(panel?.querySelectorAll<HTMLElement>(".sb-screen-devices__characteristic") ?? [])];
    expect(verdicts.map((entry) => entry.getAttribute("data-characteristic"))).toEqual([
      "feature",
      "indoorBikeData",
      "controlPoint",
      "targetPower",
      "targetResistance",
      "simulation"
    ]);
    expect(verdicts.map((entry) => entry.getAttribute("data-verdict"))).toEqual([
      "present",
      "present",
      "missing",
      "present",
      "present",
      "present"
    ]);
    const controlPoint = verdicts[2] as HTMLElement;
    expect(
      controlPoint.querySelector(".sb-screen-devices__characteristic-verdict")?.textContent
    ).toBe("missing");
    const erg = panel?.querySelector<HTMLElement>(".sb-screen-devices__erg");
    expect(erg?.getAttribute("data-state")).toBe("disabled");
    expect(erg?.querySelector(".sb-screen-devices__erg-state")?.textContent).toBe("Disabled");
    const reason = erg?.querySelector<HTMLElement>(".sb-screen-devices__erg-reason");
    expect(reason?.hidden).toBe(false);
    expect(reason?.textContent).toBe("FTMS Control Point missing");
    const body = erg?.querySelector<HTMLElement>(".sb-screen-devices__erg-body");
    expect(body?.hidden).toBe(false);
    expect(body?.textContent).toBe(
      "Target writes cannot be accepted on this trainer. Recording is unaffected."
    );
    expect(erg?.querySelector(".sb-screen-devices__recording")?.textContent).toBe(
      "Power + Cadence · still recorded"
    );
    // The heart-rate strap (a lost, remembered Garmin strap — ISSUE-236) uses
    // the sensor panel: its heart-rate priority names it, and its SENSOR block
    // carries the facts read at its last connect.
    const rows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    press(rows[2], "Enter");
    await flush();
    const strapPanel = screen.querySelector<HTMLElement>(".sb-screen-devices__panel");
    expect(strapPanel?.querySelector(".sb-screen-devices__panel-title")?.textContent).toBe(
      "HRM-Pro Plus:123456"
    );
    expect(
      strapPanel?.querySelector(".sb-screen-devices__priority-order")?.textContent
    ).toBe("HRM-Pro Plus:123456");
    expect(strapPanel?.querySelector(".sb-screen-devices__characteristics")).toBeNull();
    expect(strapPanel?.querySelector(".sb-screen-devices__erg")).toBeNull();
    expect(
      sensorRowsOf(strapPanel).map(
        (entry) => entry.querySelector(".sb-screen-devices__sensor-value")?.textContent
      )
    ).toEqual(["Heart Rate Measurement · 0x2A37", "Chest", "85 %"]);
    // The speed-and-cadence sensor offers both metrics with its orders.
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    const cscPanel = screen.querySelector<HTMLElement>(".sb-screen-devices__panel");
    expect(
      [...(cscPanel?.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item") ?? [])].map(
        (entry) => entry.getAttribute("data-metric")
      )
    ).toEqual(["cadence", "speed"]);
    expect(cscPanel?.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item")[0]
      ?.querySelector<HTMLElement>("sb-button-secondary")
      ?.hasAttribute("disabled")).toBe(true);
  });

  it("shows an empty priority order and an empty priority section (edge DTO)", async () => {
    const dto = devicesDto();
    dto.devices = [
      row({ id: "ble:bare", name: "Bare sensor", role: "speed", power: false, speed: true })
    ];
    dto.priorities = [{ metric: "speed", deviceIds: [] }];
    dto.resolved = [];
    const world = deviceWorld(dto);
    const mounted = await mountScreen({ world });
    click(mounted.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    const panel = mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__panel");
    const items = [...(panel?.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item") ?? [])];
    expect(items.map((entry) => entry.getAttribute("data-metric"))).toEqual(["speed"]);
    expect(items[0]?.querySelector(".sb-screen-devices__priority-order")?.textContent).toBe("—");
    expect(items[0]?.querySelector("sb-button-secondary")?.hasAttribute("disabled")).toBe(false);
    expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__regulation")?.hidden).toBe(
      true
    );

    // A trainer with no metric flags and no priority entry has no priority
    // rows; its ERG section is unavailable and the recording line reads N.A.
    const bare = devicesDto();
    bare.devices = [row({ id: "ble:none", name: "Enigma", role: "power", power: false }, "trainer")];
    bare.priorities = [];
    bare.resolved = [];
    const bareWorld = deviceWorld(bare);
    const second = await mountScreen({ world: bareWorld });
    click(second.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    expect(
      second.screen.querySelectorAll(".sb-screen-devices__priority-item")
    ).toHaveLength(0);
    expect(second.screen.querySelector(".sb-screen-devices__erg")?.getAttribute("data-state")).toBe(
      "unavailable"
    );
    expect(second.screen.querySelector(".sb-screen-devices__erg-state")?.textContent).toBe("N.A.");
    expect(second.screen.querySelector(".sb-screen-devices__recording")?.textContent).toBe("N.A.");

    // A sensor without metric flags has no priority rows either and carries
    // the SENSOR block (its measurement row only: `sensor: null`).
    const sensorOnly = devicesDto();
    sensorOnly.devices = [
      { ...row({ id: "ble:none", name: "Bare strap", role: "heartRate", power: false }, "heartRate"), sensor: null }
    ];
    sensorOnly.priorities = [];
    sensorOnly.resolved = [];
    const sensorMount = await mountScreen({ world: deviceWorld(sensorOnly) });
    click(sensorMount.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    expect(sensorMount.screen.querySelectorAll(".sb-screen-devices__priority-item")).toHaveLength(0);
    expect(
      sensorRowsOf(sensorMount.screen.querySelector<HTMLElement>(".sb-screen-devices__panel")).map(
        (entry) => entry.getAttribute("data-fact")
      )
    ).toEqual(["measurement"]);
  });

  it("emits one routed Add device action when the wide footer primary answers", async () => {
    const mounted = await mountScreen();
    // The shell forwards its footer button's sb-action (`{ name: "addDevice" }`,
    // no route) to the mounted screen element (ISSUE-249).
    emitFrom(mounted.screen, { name: DEVICES_ACTIONS.add });
    await flush();
    expect(mounted.routed).toEqual([{ name: "addDevice", route: "pair" }]);
    // Unmounting clears the shell footer.
    Devices.unmount();
    expect(mounted.footers.at(-1)).toEqual({ label: "", action: "", disabled: false });
  });
});

describe("Devices source priority selection (UI-34)", () => {
  it("moves the selected device to the front, calls set_source_priority and re-reads", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    click(mounted.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    const powerButton = mounted.screen.querySelector<HTMLElement>(
      '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
    );
    click(powerButton);
    await flush();

    const priorityCall = world.calls.find((call) => call.command === "set_source_priority");
    expect(priorityCall?.args).toEqual({
      metric: "power",
      order: ["ble:aa:bb:cc:dd:ee:ff", "ble:11:22:33:44:55:66"]
    });
    expect(world.calls.filter((call) => call.command === "devices_state")).toHaveLength(2);
    // The re-read resolves the power source to the trainer -> the sentence follows.
    expect(mounted.screen.querySelector(".sb-screen-devices__regulation")?.textContent).toBe(
      "ERG regulates on Wahoo Kickr · Wahoo Kickr records only"
    );
    expect(
      mounted.screen.querySelector(
        '.sb-screen-devices__priority-item[data-metric="power"] .sb-screen-devices__priority-order'
      )?.textContent
    ).toBe("Wahoo Kickr · Assioma Duo");

    // A metric without a stored priority row sends just this device.
    const bare = devicesDto();
    bare.priorities = bare.priorities.filter((entry) => entry.metric !== "cadence");
    const bareWorld = deviceWorld(bare);
    const second = await mountScreen({ world: bareWorld });
    click(second.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    click(
      second.screen.querySelector(
        '.sb-screen-devices__priority-item[data-metric="cadence"] sb-button-secondary'
      )
    );
    await flush();
    expect(bareWorld.calls.find((call) => call.command === "set_source_priority")?.args).toEqual({
      metric: "cadence",
      order: ["ble:aa:bb:cc:dd:ee:ff"]
    });
  });

  it("guards a double press, reports a rejected priority and ignores stray actions", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const table = screen.querySelector(".sb-screen-devices__table");

    // Stray setSourcePriority before any selection / answer are ignored.
    emitFrom(table, { name: DEVICES_ACTIONS.setSource, metric: "power" });
    emitFrom(table, { name: DEVICES_ACTIONS.setSource });
    emitFrom(table, { name: DEVICES_ACTIONS.setSource });
    await flush();

    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    const held = deferred<unknown>();
    world.deferred.set_source_priority = held;
    const powerButton = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
    );
    click(powerButton);
    await flush();
    // While the command is in flight the control is disabled and a second
    // press sends nothing.
    expect(
      screen
        .querySelector<HTMLElement>(
          '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
        )
        ?.hasAttribute("disabled")
    ).toBe(true);
    click(
      screen.querySelector(
        '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
      )
    );
    await flush();
    expect(world.calls.filter((call) => call.command === "set_source_priority")).toHaveLength(1);

    // The rejection lands in the action error line and re-enables the control.
    held.reject({ message: "priority refused", retryable: false });
    await flush();
    const actionError = screen.querySelector<HTMLElement>(".sb-screen-devices__action-error");
    expect(actionError?.hidden).toBe(false);
    expect(actionError?.textContent).toBe("priority refused");
    expect(
      screen
        .querySelector<HTMLElement>(
          '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
        )
        ?.hasAttribute("disabled")
    ).toBe(false);
  });

  it("drops a late priority answer after the screen unmounted", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    click(mounted.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    const held = deferred<unknown>();
    world.deferred.set_source_priority = held;
    click(
      mounted.screen.querySelector(
        '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
      )
    );
    await flush();
    Devices.unmount();
    held.resolve({});
    await flush();
    // No unhandled rejection and no further devices_state read.
    expect(world.calls.filter((call) => call.command === "devices_state")).toHaveLength(1);
  });
});

describe("Devices Change role sheet (UI-34)", () => {
  it("opens the 406 px sheet with the device's role options and saves set_device_role", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();

    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    const shell = screen.querySelector<HTMLElement>("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const form = shell?.querySelector("sb-dialog-form");
    expect(form?.querySelector(".sb-dialog-form__title")?.textContent).toBe("Change role");
    expect(form?.querySelector(".sb-dialog-form__body")?.textContent).toBe(
      "Wahoo cadence · currently Cadence"
    );
    const group = shell?.querySelector(".sb-screen-devices__role-group");
    expect(group?.getAttribute("role")).toBe("radiogroup");
    expect(group?.getAttribute("aria-label")).toBe("Role");
    const options = [...(shell?.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option") ?? [])];
    expect(options.map((option) => option.getAttribute("data-role"))).toEqual(["cadence", "speed"]);
    expect(options[0]?.getAttribute("aria-checked")).toBe("true");
    expect(options[1]?.getAttribute("aria-checked")).toBe("false");
    // Save stays disabled while the draft equals the current role.
    const save = shell?.querySelector<HTMLElement>("sb-dialog-form sb-button-primary");
    expect(save?.hasAttribute("disabled")).toBe(true);
    const stateCallsBeforeSave = world.calls.filter(
      (call) => call.command === "devices_state"
    ).length;
    click(save);
    await flush();
    expect(world.calls.some((call) => call.command === "set_device_role")).toBe(false);

    // Pick the other role; the same option again is a no-op; a click on the
    // group itself is ignored; then save.
    click(options[1]);
    await flush();
    const refreshed = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option")];
    expect(refreshed.map((option) => option.getAttribute("aria-checked"))).toEqual([
      "false",
      "true"
    ]);
    click(refreshed[1]);
    await flush();
    click(screen.querySelector(".sb-screen-devices__role-group"));
    await flush();
    expect(
      screen
        .querySelector<HTMLElement>("sb-dialog-form sb-button-primary")
        ?.hasAttribute("disabled")
    ).toBe(false);

    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    expect(world.calls.find((call) => call.command === "set_device_role")?.args).toEqual({
      deviceId: "ble:csc",
      role: "speed"
    });
    const stateCalls = (): number =>
      world.calls.filter((call) => call.command === "devices_state").length;
    expect(stateCalls()).toBe(stateCallsBeforeSave + 1);
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    const cscRow = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3] as HTMLElement;
    expect(cscRow.getAttribute("data-role")).toBe("speed");
    expect(cscRow.querySelector(".sb-screen-devices__device-meta")?.textContent).toBe("Speed");
  });

  it("guards a double save, keeps the sheet open on a refusal and shows the reason", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector('.sb-screen-devices__role-option[data-role="speed"]'));
    await flush();

    const held = deferred<unknown>();
    world.deferred.set_device_role = held;
    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    expect(
      screen
        .querySelector<HTMLElement>("sb-dialog-form sb-button-primary")
        ?.hasAttribute("disabled")
    ).toBe(true);
    // Stray save while busy sends nothing; the guard drops it.
    emitFrom(screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.saveRole
    });
    await flush();
    expect(world.calls.filter((call) => call.command === "set_device_role")).toHaveLength(1);

    // A refused save answers the named reason word and its copy key; the
    // sheet prints the catalogue sentence, never the wire message.
    held.reject({
      message: "role assignment refused for ble:csc: another device already holds the control role",
      retryable: false,
      reason: "controlHeld",
      copyKey: "screens.devices.roleSheet.refused.controlHeld"
    });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
    const error = screen.querySelector<HTMLElement>(".sb-screen-devices__sheet-error");
    expect(error?.hidden).toBe(false);
    expect(error?.textContent).toBe("Another device now holds Control. Choose another role.");
    expect(error?.textContent).not.toContain("role assignment refused");
    expect(
      screen
        .querySelector<HTMLElement>("sb-dialog-form sb-button-primary")
        ?.hasAttribute("disabled")
    ).toBe(false);
  });

  it("closes the sheet on Cancel, the close glyph, the scrim and Escape without a command", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();

    // Escape with no dialog is ignored.
    press(screen, "Escape");
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector(".sb-dialog-form__close"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector("sb-dialog-shell"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    press(screen, "Escape");
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    // Stray cancelRole / saveRole once closed and a role option click on the
    // detached group are ignored.
    const table = screen.querySelector(".sb-screen-devices__table");
    emitFrom(table, { name: DEVICES_ACTIONS.cancelRole });
    emitFrom(table, { name: DEVICES_ACTIONS.saveRole });
    await flush();
    expect(world.calls.some((call) => call.command === "set_device_role")).toBe(false);
  });

  it("ignores a role option click on the closed group and the stale guard drops a late save", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    // changeRole with no selection is ignored.
    emitFrom(screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.changeRole
    });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();

    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    const option = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__role-option[data-role="speed"]'
    );
    click(screen.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();
    // The detached group still carries its options; clicking one is a no-op.
    click(option);
    await flush();
    expect(screen.roleSheetId).toBeNull();

    // begin() during an in-flight save makes the late answer stale.
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector('.sb-screen-devices__role-option[data-role="speed"]'));
    await flush();
    const held = deferred<unknown>();
    world.deferred.set_device_role = held;
    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    screen.begin();
    await flush();
    held.resolve([]);
    await flush();
    expect(screen.querySelector(".sb-screen-devices__row")).not.toBeNull();
  });

  it("rejects saveRole with no open sheet and closes a vanished device's sheet on reload", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    emitFrom(screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.saveRole
    });
    await flush();
    expect(world.calls.some((call) => call.command === "set_device_role")).toBe(false);

    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).not.toBeNull();
    // The device disappears from the next devices_state answer.
    world.state.devices = world.state.devices.filter((entry) => entry.line.id !== "ble:csc");
    click(screen.querySelector(".sb-screen-devices__table"));
    await flush();
    emitFrom(screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.retry
    });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.selectedId).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-devices__row")).toHaveLength(3);
  });
});

describe("Devices Change role sheet options and copy (issue 554, DEV-04)", () => {
  const kickr = (): DeviceRowDto =>
    row(
      {
        id: "ble:kickr",
        name: "Wahoo Kickr",
        role: "control",
        control: true,
        power: true,
        cadence: true
      },
      "trainer"
    );
  const core = (): DeviceRowDto =>
    row(
      {
        id: "ble:core",
        name: "KICKR CORE 87A9",
        role: "power",
        control: true,
        power: true,
        cadence: true
      },
      "trainer"
    );
  const strap = (): DeviceRowDto =>
    row(
      {
        id: "ble:strap",
        name: "HRM-Pro Plus",
        role: "heartRate",
        heartRate: true,
        power: false,
        cadence: false
      },
      "heartRate"
    );

  async function openSheet(
    devices: DeviceRowDto[],
    index: number
  ): Promise<{ world: World; screen: ScreenDevices; root: HTMLElement }> {
    const world = deviceWorld(dtoWith(devices));
    const mounted = await mountScreen({ world });
    press(mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[index], "Enter");
    await flush();
    click(mounted.screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    return { world, screen: mounted.screen, root: mounted.root };
  }

  it("lists the control trainer's role only with the controlKept caption", async () => {
    const { screen } = await openSheet([kickr(), core()], 0);
    const options = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option")];
    expect(options.map((option) => option.getAttribute("data-role"))).toEqual(["control"]);
    expect(options[0]?.hasAttribute("disabled")).toBe(false);
    expect(options[0]?.getAttribute("aria-checked")).toBe("true");
    expect(options[0]?.querySelector(".sb-screen-devices__role-radio")?.getAttribute("aria-hidden")).toBe(
      "true"
    );
    const caption = screen.querySelector<HTMLElement>(".sb-screen-devices__role-caption");
    expect(caption?.hidden).toBe(false);
    expect(caption?.textContent).toBe("The control trainer keeps Control while it is connected.");
    expect(caption?.id).toBe("sb-screen-devices-role-caption");
    const group = screen.querySelector<HTMLElement>(".sb-screen-devices__role-group");
    expect(group?.getAttribute("aria-describedby")).toBe("sb-screen-devices-role-caption");
    expect(
      screen
        .querySelector<HTMLElement>("sb-dialog-form sb-button-primary")
        ?.hasAttribute("disabled")
    ).toBe(true);
  });

  it("shows Control disabled with the holder caption beside a holder; a click on it changes nothing", async () => {
    const { world, screen } = await openSheet([kickr(), core()], 1);
    const options = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option")];
    expect(options.map((option) => option.getAttribute("data-role"))).toEqual([
      "control",
      "power",
      "cadence"
    ]);
    expect(options[0]?.hasAttribute("disabled")).toBe(true);
    expect(options[0]?.getAttribute("aria-disabled")).toBe("true");
    const caption = screen.querySelector<HTMLElement>(".sb-screen-devices__role-caption");
    expect(caption?.hidden).toBe(false);
    expect(caption?.textContent).toBe("Control is held by Wahoo Kickr.");
    expect(
      screen
        .querySelector<HTMLElement>(".sb-screen-devices__role-group")
        ?.getAttribute("aria-describedby")
    ).toBe("sb-screen-devices-role-caption");
    // A press on the refused Control option leaves the draft on Power.
    const refused = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__role-option[data-role="control"]'
    );
    refused?.removeAttribute("disabled");
    click(refused);
    await flush();
    expect(
      screen
        .querySelector('.sb-screen-devices__role-option[data-role="power"]')
        ?.getAttribute("aria-checked")
    ).toBe("true");
    expect(world.calls.some((call) => call.command === "set_device_role")).toBe(false);
  });

  it("offers Control enabled when no other device holds it and saves the promotion", async () => {
    const { world, screen, root } = await openSheet([core(), strap()], 0);
    const changed: Array<Record<string, unknown>> = [];
    root.addEventListener("sb-action", (event) => {
      changed.push((event as CustomEvent<Record<string, unknown>>).detail);
    });
    const options = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option")];
    expect(options.map((option) => option.getAttribute("data-role"))).toEqual([
      "control",
      "power",
      "cadence"
    ]);
    expect(options.every((option) => !option.hasAttribute("disabled"))).toBe(true);
    const caption = screen.querySelector<HTMLElement>(".sb-screen-devices__role-caption");
    expect(caption?.hidden).toBe(true);
    expect(caption?.textContent).toBe("");
    expect(
      screen.querySelector<HTMLElement>(".sb-screen-devices__role-group")?.hasAttribute("aria-describedby")
    ).toBe(false);

    click(options[0]);
    await flush();
    const save = screen.querySelector<HTMLElement>("sb-dialog-form sb-button-primary");
    expect(save?.hasAttribute("disabled")).toBe(false);
    click(save);
    await flush();
    expect(world.calls.find((call) => call.command === "set_device_role")?.args).toEqual({
      deviceId: "ble:core",
      role: "control"
    });
    expect(changed.some((detail) => detail.name === DEVICES_CHANGED_ACTION)).toBe(true);
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    const promoted = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[0] as HTMLElement;
    expect(promoted.getAttribute("data-role")).toBe("control");
    expect(promoted.textContent).toContain("CONTROL");
  });

  it("hides metrics the line does not report and captions a single-role device", async () => {
    const shapeOf = async (
      entry: DeviceRowDto
    ): Promise<{ roles: string[]; caption: string | null; described: boolean }> => {
      const { screen } = await openSheet([entry], 0);
      const options = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option")];
      const caption = screen.querySelector<HTMLElement>(".sb-screen-devices__role-caption");
      const shape = {
        roles: options.map((option) => option.getAttribute("data-role") ?? ""),
        caption: caption?.hidden === true ? null : (caption?.textContent ?? null),
        described:
          screen
            .querySelector<HTMLElement>(".sb-screen-devices__role-group")
            ?.hasAttribute("aria-describedby") ?? false
      };
      Devices.unmount();
      document.body.replaceChildren();
      return shape;
    };
    expect(await shapeOf(strap())).toEqual({
      roles: ["heartRate"],
      caption: "This device measures one metric only.",
      described: true
    });
    const meter = row({
      id: "ble:meter",
      name: "Assioma Duo",
      role: "power",
      power: true,
      cadence: true
    });
    expect(await shapeOf(meter)).toEqual({
      roles: ["power", "cadence"],
      caption: null,
      described: false
    });
    const sensor = row(
      {
        id: "ble:sensor",
        name: "Wahoo cadence",
        role: "cadence",
        power: false,
        cadence: true,
        speed: true
      },
      "speedCadence"
    );
    expect(await shapeOf(sensor)).toEqual({
      roles: ["cadence", "speed"],
      caption: null,
      described: false
    });
    // A read-only trainer never lists Control (no Control Point capability).
    const readOnly = row(
      { id: "ble:ro", name: "Read-only Kickr", role: "power", control: false, power: true, cadence: true },
      "trainer"
    );
    expect(await shapeOf(readOnly)).toEqual({
      roles: ["power", "cadence"],
      caption: null,
      described: false
    });
  });

  it("promotes the second trainer after the holder is forgotten in the devices-roles fixture set", async () => {
    const mounted = await mountScreen({ fixture: "devices-roles" });
    const screen = mounted.screen;
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[1], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    expect(
      [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__role-option")].map((option) => [
        option.getAttribute("data-role"),
        option.hasAttribute("disabled")
      ])
    ).toEqual([
      ["control", true],
      ["power", false],
      ["cadence", false]
    ]);
    expect(screen.querySelector(".sb-screen-devices__role-caption")?.textContent).toBe(
      "Control is held by Wahoo Kickr."
    );
    click(screen.querySelector("sb-dialog-form sb-button-secondary"));
    await flush();

    // Forget the holder; the re-read frees the second trainer's Control.
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[0], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(screen.querySelectorAll(".sb-screen-devices__row")).toHaveLength(4);
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[0], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    const control = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__role-option[data-role="control"]'
    );
    expect(control?.hasAttribute("disabled")).toBe(false);
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__role-caption")?.hidden).toBe(true);
    click(control);
    await flush();
    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    const promoted = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[0] as HTMLElement;
    expect(promoted.getAttribute("data-role")).toBe("control");
    expect(promoted.textContent).toContain("CONTROL");
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("answers the role refusals with the core's reason word and copy key in the devices-roles set", async () => {
    const transport = createFixtureTransport("devices-roles");
    const ask = (deviceId: string, role: string): Promise<unknown> =>
      transport("set_device_role", { deviceId, role });
    await expect(ask("ble:cc:dd:ee:ff:00:11", "control")).rejects.toMatchObject({
      reason: "controlHeld",
      copyKey: "screens.devices.roleSheet.refused.controlHeld",
      message: "Another device now holds Control. Choose another role."
    });
    await expect(ask("ble:aa:bb:cc:dd:ee:ff", "power")).rejects.toMatchObject({
      reason: "controlKept",
      copyKey: "screens.devices.roleSheet.refused.controlKept"
    });
    await expect(ask("ble:44:55:66:77:88:99", "power")).rejects.toMatchObject({
      reason: "metricMissing",
      copyKey: "screens.devices.roleSheet.refused.metricMissing"
    });
    await expect(ask("ble:44:55:66:77:88:99", "weird")).rejects.toMatchObject({
      reason: "metricMissing"
    });
    await expect(ask("ble:44:55:66:77:88:99", "cadence")).rejects.toMatchObject({
      reason: "metricMissing"
    });
    await expect(ask("ble:22:33:44:55:66:77", "heartRate")).rejects.toMatchObject({
      reason: "metricMissing"
    });
    await expect(ask("ble:nobody", "power")).rejects.toMatchObject({
      reason: "unknown",
      copyKey: "screens.devices.roleSheet.refused.unknown"
    });
    await expect(ask("", "power")).rejects.toMatchObject({ reason: "unknown" });
    await expect(transport("set_device_role", { deviceId: "ble:cc:dd:ee:ff:00:11", role: 7 })).rejects.toMatchObject(
      { reason: "metricMissing" }
    );
    await expect(
      transport("set_device_role", { deviceId: "ble:44:55:66:77:88:99" })
    ).rejects.toMatchObject({ reason: "metricMissing" });
    await expect(transport("forget_device", {})).resolves.toBeDefined();
    // A metric the line does supply moves the role (the cadence sensor can
    // take Speed); forgetting the power meter clears its resolved row.
    expect((await ask("ble:22:33:44:55:66:77", "speed")) as Array<{ role: string }>).toBeDefined();
    await transport("forget_device", { deviceId: "ble:11:22:33:44:55:66" });
    // Forgetting the holder frees Control for the second trainer; a strap
    // has no Control Point, so it answers `notControllable`.
    await transport("forget_device", { deviceId: "ble:aa:bb:cc:dd:ee:ff" });
    await expect(ask("ble:44:55:66:77:88:99", "control")).rejects.toMatchObject({
      reason: "notControllable",
      copyKey: "screens.devices.roleSheet.refused.notControllable"
    });
    const promoted = (await ask("ble:cc:dd:ee:ff:00:11", "control")) as Array<{
      id: string;
      role: string;
    }>;
    expect(promoted[0]?.id).toBe("ble:cc:dd:ee:ff:00:11");
    expect(promoted[0]?.role).toBe("control");
    // The same role again is a no-op; a control holder keeps Control.
    await expect(ask("ble:cc:dd:ee:ff:00:11", "control")).resolves.toBeDefined();
    await expect(ask("ble:cc:dd:ee:ff:00:11", "cadence")).rejects.toMatchObject({
      reason: "controlKept"
    });
  });
});

describe("Devices Forget device confirmation (UI-34)", () => {
  it("opens the DialogDanger, cancels without a command and forgets only on confirm", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();

    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    const shell = screen.querySelector("sb-dialog-shell");
    expect(shell).not.toBeNull();
    const dialog = shell?.querySelector("sb-dialog-danger");
    expect(dialog?.querySelector(".sb-dialog-danger__title")?.textContent).toBe("Forget device?");
    expect(dialog?.querySelector(".sb-dialog-danger__body")?.textContent).toBe(
      "Wahoo Kickr is removed from this device and reconnects only after pairing again."
    );
    expect(
      dialog?.querySelector("sb-button-secondary")?.textContent
    ).toBe("Cancel");
    expect(dialog?.querySelector("sb-button-primary")?.textContent).toBe("Forget device");

    // Cancel closes the dialog and sends nothing.
    click(dialog?.querySelector("sb-button-secondary"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(world.calls.some((call) => call.command === "forget_device")).toBe(false);

    // Reopen; the scrim and Escape also cancel without sending.
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    click(screen.querySelector("sb-dialog-shell"));
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    press(screen, "Escape");
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(world.calls.some((call) => call.command === "forget_device")).toBe(false);

    // Confirm removes the device, clears the selection and re-reads.
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(world.calls.find((call) => call.command === "forget_device")?.args).toEqual({
      deviceId: "ble:aa:bb:cc:dd:ee:ff"
    });
    expect(world.calls.filter((call) => call.command === "devices_state")).toHaveLength(2);
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.selectedId).toBeNull();
    expect(screen.querySelectorAll(".sb-screen-devices__row")).toHaveLength(2);
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__panel")?.hidden).toBe(true);
    // With the control trainer gone the regulation sentence is hidden.
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__regulation")?.hidden).toBe(true);
  });

  it("guards a double confirm, reports a refusal and keeps another selected device", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();

    const held = deferred<unknown>();
    world.deferred.forget_device = held;
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    // A second confirm while it is in flight sends nothing.
    emitFrom(screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.confirmForget
    });
    await flush();
    expect(world.calls.filter((call) => call.command === "forget_device")).toHaveLength(1);
    held.reject({ message: "forget refused", retryable: false });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    const actionError = screen.querySelector<HTMLElement>(".sb-screen-devices__action-error");
    expect(actionError?.hidden).toBe(false);
    expect(actionError?.textContent).toBe("forget refused");
    expect(screen.selectedId).toBe("ble:aa:bb:cc:dd:ee:ff");

    // Stray confirm/cancel/forget actions with nothing open are ignored.
    const table = screen.querySelector(".sb-screen-devices__table");
    emitFrom(table, { name: DEVICES_ACTIONS.confirmForget });
    emitFrom(table, { name: DEVICES_ACTIONS.cancelForget });
    emitFrom(table, { name: DEVICES_ACTIONS.forget });
    await flush();
    expect(world.calls.filter((call) => call.command === "forget_device")).toHaveLength(1);
  });

  it("keeps the selection when another row was picked behind the open dialog, and names an id for a vanished device", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    // The other row is selected while the dialog is still open.
    click(screen.querySelectorAll(".sb-screen-devices__row")[1]);
    await flush();
    expect(screen.selectedId).toBe("ble:11:22:33:44:55:66");
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    expect(screen.selectedId).toBe("ble:11:22:33:44:55:66");
    expect(screen.querySelectorAll(".sb-screen-devices__row")).toHaveLength(2);

    // A device that vanishes from the reload keeps the dialog's id as name.
    const secondWorld = deviceWorld(devicesDto());
    const second = await mountScreen({ world: secondWorld });
    click(second.screen.querySelector(".sb-screen-devices__row"));
    await flush();
    click(second.screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    secondWorld.state.devices = [];
    emitFrom(second.screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.retry
    });
    await flush();
    expect(second.screen.querySelector(".sb-screen-devices__empty")?.hasAttribute("hidden")).toBe(
      false
    );
    const body = second.screen.querySelector(".sb-dialog-danger__body");
    expect(body?.textContent).toBe(
      "ble:aa:bb:cc:dd:ee:ff is removed from this device and reconnects only after pairing again."
    );
    // Unmounting with the dialog open then confirming late drops the answer.
    const held = deferred<unknown>();
    secondWorld.deferred.forget_device = held;
    click(second.screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    Devices.unmount();
    held.resolve({});
    await flush();
    expect(secondWorld.calls.filter((call) => call.command === "devices_state")).toHaveLength(2);
  });
});

describe("Devices empty, error and stale states (UI-34)", () => {
  it("renders the empty state when no device is paired", async () => {
    const world = deviceWorld(emptyDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const empty = screen.querySelector<HTMLElement>(".sb-screen-devices__empty");
    expect(empty?.hidden).toBe(false);
    expect(empty?.querySelector(".sb-empty-state__title")?.textContent).toBe("No devices yet");
    expect(empty?.querySelector(".sb-empty-state__body")?.textContent).toBe(
      "Paired devices appear here."
    );
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__layout")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__regulation")?.hidden).toBe(true);
    // The footer primary stays offered on the empty state.
    expect(mounted.footers.at(-1)).toEqual({
      label: "Add device",
      action: DEVICES_ACTIONS.add,
      disabled: false
    });
    expect(screen.dto?.devices).toEqual([]);
    // Forget with no selected device opens nothing.
    emitFrom(screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.forget
    });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
  });

  it("shows the error state with Retry and recovers on the next read", async () => {
    const world = deviceWorld(devicesDto());
    world.reject.devices_state = "bridge down";
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const errorView = screen.querySelector<HTMLElement>(".sb-screen-devices__error");
    expect(errorView?.hidden).toBe(false);
    expect(errorView?.querySelector(".sb-empty-state__title")?.textContent).toBe(
      "Could not load the devices"
    );
    expect(errorView?.querySelector(".sb-empty-state__body")?.textContent).toBe("bridge down");
    expect(errorView?.querySelector(".sb-empty-state__action")?.textContent).toBe("Retry");
    expect(screen.errorMessage).toBe("bridge down");
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__layout")?.hidden).toBe(true);

    click(errorView?.querySelector(".sb-empty-state__action"));
    await flush();
    expect(world.calls.filter((call) => call.command === "devices_state")).toHaveLength(2);
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__error")?.hidden).toBe(true);
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__layout")?.hidden).toBe(false);
    expect(screen.querySelectorAll(".sb-screen-devices__row")).toHaveLength(3);
  });

  it("shows the empty state for a malformed DTO whose devices field is not an array", async () => {
    const dto = devicesDto();
    (dto as { devices: unknown }).devices = null;
    const world = deviceWorld(dto);
    const mounted = await mountScreen({ world });
    expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__empty")?.hidden).toBe(
      false
    );
  });

  it("drops a stale load answer and a late rejected read after unmount", async () => {
    const world = deviceWorld(devicesDto());
    const first = deferred<unknown>();
    world.deferred.devices_state = first;
    const mounted = await mountScreen({ world, settle: 10 });
    expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__layout")?.hidden).toBe(
      true
    );
    // A setSourcePriority press before the first answer has no DTO and is ignored.
    const stray = document.createElement("span");
    stray.setAttribute("data-metric", "power");
    mounted.screen.querySelector(".sb-screen-devices__table")?.append(stray);
    emitFrom(stray, { name: DEVICES_ACTIONS.setSource });
    emitFrom(stray, "nope");
    await flush();
    expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__action-error")?.hidden).toBe(
      true
    );
    // A second read supersedes the first; the first answer is dropped.
    emitFrom(mounted.screen.querySelector(".sb-screen-devices__table"), {
      name: DEVICES_ACTIONS.retry
    });
    await flush();
    expect(world.calls.filter((call) => call.command === "devices_state")).toHaveLength(2);
    first.resolve(devicesDto());
    await flush();
    expect(mounted.screen.dto).not.toBeNull();

    // A pending read that rejects after the unmount is dropped.
    Devices.unmount();
    world.reject.devices_state = "late failure";
    const root = document.createElement("div");
    document.body.append(root);
    Devices.mount(root, { route: "devices", navigate: vi.fn(), wide: true });
    void flush(5);
    Devices.unmount();
    await flush();
    expect(() => Devices.update({})).not.toThrow();
  });

  it("closes the role sheet when a reload drops it and ignores unknown actions", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const table = screen.querySelector(".sb-screen-devices__table");
    emitFrom(table, null);
    emitFrom(table, { name: "somethingElse" });
    await flush();
    expect(screen.errorMessage).toBe("");

    // The role sheet and the forget dialog can both be open (edge): the
    // composition carries both dialogs.
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    emitFrom(screen.querySelector(".sb-screen-devices__change-role"), {
      name: DEVICES_ACTIONS.forget
    });
    await flush();
    expect(screen.querySelectorAll("sb-dialog-shell")).toHaveLength(2);
  });

  it("drops stale command rejections after begin() restarted the screen", async () => {
    const world = deviceWorld(cscDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;

    // Change role: begin() while set_device_role is in flight, then reject.
    press(screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3], "Enter");
    await flush();
    click(screen.querySelector(".sb-screen-devices__change-role"));
    await flush();
    click(screen.querySelector('.sb-screen-devices__role-option[data-role="speed"]'));
    await flush();
    const roleHeld = deferred<unknown>();
    world.deferred.set_device_role = roleHeld;
    click(screen.querySelector("sb-dialog-form sb-button-primary"));
    await flush();
    screen.begin();
    await flush();
    roleHeld.reject({ message: "late role refusal", retryable: false });
    await flush();
    expect(screen.querySelector("sb-dialog-shell")).toBeNull();
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__action-error")?.hidden).toBe(
      true
    );

    // Priority: begin() while set_source_priority is in flight, then reject.
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    const priorityHeld = deferred<unknown>();
    world.deferred.set_source_priority = priorityHeld;
    click(
      screen.querySelector(
        '.sb-screen-devices__priority-item[data-metric="power"] sb-button-secondary'
      )
    );
    await flush();
    screen.begin();
    await flush();
    priorityHeld.reject({ message: "late priority refusal", retryable: false });
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__action-error")?.hidden).toBe(
      true
    );

    // Forget: begin() while forget_device is in flight, then reject.
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    click(screen.querySelector(".sb-screen-devices__forget"));
    await flush();
    const forgetHeld = deferred<unknown>();
    world.deferred.forget_device = forgetHeld;
    click(screen.querySelector("sb-dialog-danger sb-button-primary"));
    await flush();
    screen.begin();
    await flush();
    forgetHeld.reject({ message: "late forget refusal", retryable: false });
    await flush();
    expect(screen.querySelector<HTMLElement>(".sb-screen-devices__action-error")?.hidden).toBe(
      true
    );
    expect(screen.querySelectorAll(".sb-screen-devices__row").length).toBeGreaterThan(0);
  });

  it("handles a DTO whose priorities field is not an array in the panel and in setSource", async () => {
    const dto = cscDto();
    (dto as { priorities: unknown }).priorities = null;
    const calls: Call[] = [];
    const inner = createFixtureTransport("default");
    const transport: Transport = (command, args) => {
      calls.push({ command, args });
      if (command === "devices_state") return Promise.resolve(structuredClone(dto));
      if (command === "set_source_priority") return Promise.resolve({});
      return inner(command, args);
    };
    setTransport(transport);
    const root = document.createElement("div");
    document.body.append(root);
    Devices.mount(root, { route: "devices", navigate: vi.fn(), wide: true });
    await flush();
    const screen = root.querySelector("sb-screen-devices") as ScreenDevices;
    click(screen.querySelector(".sb-screen-devices__row"));
    await flush();
    // The panel still lists the metrics from the capability flags.
    const items = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__priority-item")];
    expect(items.map((entry) => entry.getAttribute("data-metric"))).toEqual(["power", "cadence"]);
    expect(items[0]?.querySelector(".sb-screen-devices__priority-order")?.textContent).toBe("—");
    // A stray setSourcePriority with a non-array priorities field sends the
    // device alone for the metric.
    const stray = document.createElement("span");
    stray.setAttribute("data-metric", "power");
    screen.querySelector(".sb-screen-devices__table")?.append(stray);
    emitFrom(stray, { name: DEVICES_ACTIONS.setSource });
    await flush();
    expect(calls.find((call) => call.command === "set_source_priority")?.args).toEqual({
      metric: "power",
      order: ["ble:aa:bb:cc:dd:ee:ff"]
    });
  });
});

/** The default live-readings answer as a mutable clone (ISSUE-238). */
function readingsDto(): DeviceReadingsDto {
  return structuredClone(deviceReadingsFixture) as unknown as DeviceReadingsDto;
}

describe("Devices live-value helpers (ISSUE-238)", () => {
  it("formats live values with units, the absent sign and the target unit by mode", () => {
    expect(liveValueText("power", 205)).toBe("205 W");
    expect(liveValueText("cadence", 88)).toBe("88 rpm");
    expect(liveValueText("heartRate", 142)).toBe("142 bpm");
    expect(liveValueText("speed", 22)).toBe("22 km/h");
    expect(liveValueText("power", null)).toBe("—");
    expect(liveValueText("unknown", 5)).toBe("5");
    expect(targetUnitText("erg")).toBe("W");
    expect(targetUnitText("sim")).toBe("/ 9");
    expect(targetUnitText(null)).toBe("");
    expect(staleMarkerText(18000)).toBe("STALE 18 s");
    expect(staleMarkerText(null)).toBe("STALE 0 s");
    expect(deviceIsLive("ready")).toBe(true);
    expect(deviceIsLive("degraded")).toBe(true);
    expect(deviceIsLive("lost")).toBe(false);
    expect(deviceIsLive("idle")).toBe(false);
  });

  it("derives the cell and tile states and the secondary power line", () => {
    const dto = readingsDto();
    expect(liveCellState(dto, "ble:aa:bb:cc:dd:ee:ff", "ready")).toBe("ok");
    expect(liveCellState(dto, "ble:44:55:66:77:88:99", "ready")).toBe("stale");
    expect(liveCellState(dto, "ble:33:44:55:66:77:88", "ready")).toBe("absent");
    expect(liveCellState(dto, "ble:aa:bb:cc:dd:ee:ff", "lost")).toBe("offline");
    expect(liveCellState(null, "ble:aa:bb:cc:dd:ee:ff", "ready")).toBe("absent");
    const valueless = readingsDto();
    valueless.devices[0]!.readings = [{ metric: "power", value: null, ageMs: null, stale: false }];
    expect(liveCellState(valueless, "ble:aa:bb:cc:dd:ee:ff", "ready")).toBe("absent");
    expect(valueTileState(dto.values[0] ?? null)).toBe("live");
    expect(valueTileState(dto.values[2] ?? null)).toBe("stale");
    expect(valueTileState(dto.values[3] ?? null)).toBe("absent");
    expect(valueTileState(null)).toBe("absent");
    expect(ergRegulatesOnDeviceId(dto)).toBe("ble:aa:bb:cc:dd:ee:ff");
    expect(ergRegulatesOnDeviceId(null)).toBeNull();
    expect(ergRegulatesOnDeviceId({ ...dto, ergRegulatesOn: "ble:aa:bb:cc:dd:ee:ff:cadence" })).toBeNull();
    expect(ergRegulatesOnDeviceId({ ...dto, ergRegulatesOn: ":power" })).toBeNull();

    const devices = devicesDto();
    expect(secondaryPowerText(dto, devices.devices)).toBe("Wahoo Kickr · 205 W");
    // Without a second source (the resolved power is the control device) the
    // secondary line disappears; so does it without fresh power.
    const same = readingsDto();
    same.ergRegulatesOn = "ble:11:22:33:44:55:66:power";
    expect(secondaryPowerText(same, devices.devices)).toBe("");
    const staleControl = readingsDto();
    staleControl.devices[0]!.readings[0]!.stale = true;
    expect(secondaryPowerText(staleControl, devices.devices)).toBe("");
    const noControlName = readingsDto();
    noControlName.ergRegulatesOn = "ble:ff:ff:ff:ff:ff:ff:power";
    expect(secondaryPowerText(noControlName, devices.devices)).toBe("");

    expect(targetSourceText(dto.values[4] ?? null)).toBe("Wahoo Kickr · ERG");
    expect(targetSourceText(null)).toBe("—");
    const sim = readingsDto();
    sim.values[4]!.mode = "sim";
    expect(targetSourceText(sim.values[4] ?? null)).toBe("Wahoo Kickr · SIM");
    const modeLess = readingsDto();
    modeLess.values[4]!.mode = null;
    expect(targetSourceText(modeLess.values[4] ?? null)).toBe("—");
  });
});

describe("Devices live values and value types (ISSUE-238)", () => {
  it("shows the five value-type tiles in fixed order with values, sources and the secondary power line", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const strip = screen.querySelector<HTMLElement>(".sb-screen-devices__values");
    expect(strip?.hidden).toBe(false);
    expect(strip?.querySelector("sb-section-label")?.textContent).toBe("Value types");
    const tiles = [...(strip?.querySelectorAll<HTMLElement>(".sb-screen-devices__value-cell") ?? [])];
    expect(tiles.map((tile) => tile.getAttribute("data-value-type"))).toEqual([...VALUE_TYPES]);
    expect(
      tiles.map((tile) => tile.querySelector(".sb-screen-devices__value-label")?.textContent)
    ).toEqual(["Power", "Cadence", "Heart rate", "Speed", "Target"]);
    expect(tiles.map((tile) => tile.getAttribute("data-state"))).toEqual([
      "live",
      "live",
      "stale",
      "absent",
      "live"
    ]);

    const power = tiles[0] as HTMLElement;
    expect(power.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("218");
    expect(power.querySelector(".sb-screen-devices__value-unit")?.textContent).toBe("W");
    expect(power.querySelector(".sb-screen-devices__value-source")?.textContent).toBe("Assioma Duo");
    expect(power.querySelector(".sb-screen-devices__value-secondary")?.textContent).toBe(
      "Wahoo Kickr · 205 W"
    );

    const cadence = tiles[1] as HTMLElement;
    expect(cadence.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("88");
    expect(cadence.querySelector(".sb-screen-devices__value-unit")?.textContent).toBe("rpm");
    expect(cadence.querySelector(".sb-screen-devices__value-source")?.textContent).toBe(
      "Wahoo Kickr"
    );
    expect(cadence.querySelector(".sb-screen-devices__value-secondary")).toBeNull();

    const speed = tiles[3] as HTMLElement;
    expect(speed.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("—");
    expect(speed.querySelector(".sb-screen-devices__value-unit")).toBeNull();
    expect(speed.querySelector(".sb-screen-devices__value-source")?.textContent).toBe("—");
    expect(speed.querySelector(".sb-screen-devices__stale")).toBeNull();

    const target = tiles[4] as HTMLElement;
    expect(target.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("148");
    expect(target.querySelector(".sb-screen-devices__value-unit")?.textContent).toBe("W");
    expect(target.querySelector(".sb-screen-devices__value-source")?.textContent).toBe(
      "Wahoo Kickr · ERG"
    );
    expect(target.querySelector(".sb-screen-devices__value-secondary")).toBeNull();
    expect(screen.querySelector(".sb-screen-devices__error")?.hasAttribute("hidden")).toBe(true);
  });

  it("drops the secondary power line when the control device is the resolved power source", async () => {
    const world = deviceWorld(devicesDto());
    world.readings.ergRegulatesOn = "ble:11:22:33:44:55:66:power";
    const mounted = await mountScreen({ world });
    const power = mounted.screen.querySelector<HTMLElement>(
      '.sb-screen-devices__value-cell[data-value-type="power"]'
    );
    expect(power?.querySelector(".sb-screen-devices__value-secondary")).toBeNull();
    expect(power?.querySelector(".sb-screen-devices__value-source")?.textContent).toBe("Assioma Duo");
  });

  it("shows a stale value as — with the point + STALE word and no frozen number", async () => {
    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const screen = mounted.screen;
    const hrTile = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__value-cell[data-value-type="heartRate"]'
    );
    expect(hrTile?.getAttribute("data-state")).toBe("stale");
    expect(hrTile?.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("—");
    expect(hrTile?.querySelector(".sb-screen-devices__value-unit")).toBeNull();
    expect(hrTile?.querySelector(".sb-screen-devices__value-source")?.textContent).toBe(
      "HRM-Pro Plus:123456"
    );
    expect(hrTile?.querySelector(".sb-screen-devices__stale-dot")).not.toBeNull();
    expect(hrTile?.querySelector(".sb-screen-devices__stale-word")?.textContent).toBe("STALE 18 s");
    expect(hrTile?.textContent).not.toContain("142");
    // No green for nothing: the strip carries no success tone at all.
    expect(screen.querySelector('.sb-screen-devices__values [data-tone="success"]')).toBeNull();

    // The table's Live cell of the same strap is a single `—`, flagged stale.
    const strap = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[2] as HTMLElement;
    const cell = strap.querySelector<HTMLElement>('[data-column="live"]');
    expect(cell?.getAttribute("data-live")).toBe("stale");
    expect(cell?.textContent).toBe("—");
    expect(cell?.querySelector(".sb-screen-devices__live-value")?.getAttribute("data-stale")).toBe(
      "true"
    );
    expect(cell?.querySelector(".sb-screen-devices__live-value")?.getAttribute("data-metric")).toBe(
      "heartRate"
    );

    // The panel of the strap: the LIVE block reads `Heart rate`, `—` + STALE.
    click(strap);
    await flush();
    const live = screen.querySelector<HTMLElement>(".sb-screen-devices__live");
    expect(live?.querySelector("sb-section-label")?.textContent).toBe("Live");
    const liveRow = live?.querySelector<HTMLElement>('.sb-screen-devices__live-row[data-metric="heartRate"]');
    expect(liveRow?.querySelector(".sb-screen-devices__live-label")?.textContent).toBe("Heart rate");
    expect(liveRow?.querySelector(".sb-screen-devices__live-reading")?.textContent).toBe("—");
    expect(liveRow?.querySelector(".sb-screen-devices__stale-word")?.textContent).toBe("STALE 18 s");
    expect(live?.textContent).not.toContain("142");
  });

  it("keeps absent and offline devices honest: — without a word, no LIVE block for a lost device", async () => {
    const mounted = await mountScreen({ fixture: "devices-fault" });
    const screen = mounted.screen;
    const strip = screen.querySelector<HTMLElement>(".sb-screen-devices__values");
    expect(strip?.hidden).toBe(false);
    // No resolved heart rate or speed in this fixture: absent, no stale word.
    const hrTile = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__value-cell[data-value-type="heartRate"]'
    );
    expect(hrTile?.getAttribute("data-state")).toBe("absent");
    expect(hrTile?.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("—");
    expect(hrTile?.querySelector(".sb-screen-devices__value-source")?.textContent).toBe("—");
    expect(hrTile?.querySelector(".sb-screen-devices__stale")).toBeNull();
    const speedTile = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__value-cell[data-value-type="speed"]'
    );
    expect(speedTile?.getAttribute("data-state")).toBe("absent");
    expect(speedTile?.querySelector(".sb-screen-devices__stale")).toBeNull();

    const rows = [...screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    // The lost strap: one `—` for the whole Live cell, no metric span,
    // and no LIVE block in its detail panel.
    const lost = rows[2] as HTMLElement;
    const lostCell = lost.querySelector<HTMLElement>('[data-column="live"]');
    expect(lostCell?.getAttribute("data-live")).toBe("offline");
    expect(lostCell?.querySelectorAll(".sb-screen-devices__live-value")).toHaveLength(1);
    expect(lostCell?.textContent).toBe("—");
    expect(lostCell?.querySelector(".sb-screen-devices__live-value")?.hasAttribute("data-metric")).toBe(
      false
    );
    click(lost);
    await flush();
    expect(screen.querySelector(".sb-screen-devices__panel .sb-screen-devices__live")).toBeNull();

    // A degraded speed-and-cadence pod (still connected): cadence fresh,
    // speed stale — both visible in the Live cell and the panel block. The
    // table re-rendered on selection, so query the rows again.
    const csc = screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[3] as HTMLElement;
    const cscCell = csc.querySelector<HTMLElement>('[data-column="live"]');
    expect(cscCell?.getAttribute("data-live")).toBe("ok");
    expect(cscCell?.textContent).toBe("84 rpm · —");
    expect(
      [...(cscCell?.querySelectorAll(".sb-screen-devices__live-value") ?? [])].map((span) => [
        span.getAttribute("data-metric"),
        span.getAttribute("data-stale"),
        span.textContent
      ])
    ).toEqual([
      ["cadence", "false", "84 rpm"],
      ["speed", "true", "—"]
    ]);
    click(csc);
    await flush();
    const cscLive = screen.querySelector<HTMLElement>(".sb-screen-devices__panel .sb-screen-devices__live");
    expect(cscLive?.querySelectorAll(".sb-screen-devices__live-row")).toHaveLength(2);
    const speedRow = cscLive?.querySelector<HTMLElement>(
      '.sb-screen-devices__live-row[data-metric="speed"]'
    );
    expect(speedRow?.querySelector(".sb-screen-devices__live-reading")?.textContent).toBe("—");
    expect(speedRow?.querySelector(".sb-screen-devices__stale-word")?.textContent).toBe("STALE 6 s");
    expect(cscLive?.textContent).not.toContain("22");

    // The target without a ride reads `—` and names no device.
    const targetTile = screen.querySelector<HTMLElement>(
      '.sb-screen-devices__value-cell[data-value-type="target"]'
    );
    expect(targetTile?.getAttribute("data-state")).toBe("absent");
    expect(targetTile?.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("—");
    expect(targetTile?.querySelector(".sb-screen-devices__value-source")?.textContent).toBe("—");
  });

  it("keeps the strip hidden on the empty surface and shows the per-row Live cells", async () => {
    const empty = await mountScreen({ fixture: "devices-empty" });
    expect(empty.screen.querySelector<HTMLElement>(".sb-screen-devices__values")?.hidden).toBe(true);
    expect(empty.screen.polling).toBe(false);
    Devices.unmount();
    document.body.replaceChildren();

    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    const rows = [...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")];
    const liveTexts = rows.map((row) =>
      row.querySelector<HTMLElement>('[data-column="live"]')?.textContent
    );
    expect(liveTexts).toEqual(["205 W · 88 rpm", "218 W", "—"]);
    expect(
      rows.map((row) => row.querySelector<HTMLElement>('[data-column="live"]')?.getAttribute("data-live"))
    ).toEqual(["ok", "ok", "stale"]);
    expect(
      [
        ...(rows[0]?.querySelectorAll<HTMLElement>('[data-column="live"] .sb-screen-devices__live-value') ??
          [])
      ].map((span) => [span.getAttribute("data-metric"), span.textContent])
    ).toEqual([
      ["power", "205 W"],
      ["cadence", "88 rpm"]
    ]);

    // The trainer's panel LIVE block carries the same values with words.
    click(rows[0]);
    await flush();
    const live = mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__panel .sb-screen-devices__live");
    expect(
      [...(live?.querySelectorAll<HTMLElement>(".sb-screen-devices__live-row") ?? [])].map((row) => [
        row.getAttribute("data-metric"),
        row.querySelector(".sb-screen-devices__live-label")?.textContent,
        row.querySelector(".sb-screen-devices__live-reading")?.textContent
      ])
    ).toEqual([
      ["power", "Power", "205 W"],
      ["cadence", "Cadence", "88 rpm"]
    ]);
  });

  it("polls device_readings at 1 Hz while the route is open and stops on unmount", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const reads = (): number =>
        world.calls.filter((call) => call.command === "device_readings").length;
      expect(reads()).toBe(1);
      expect(mounted.screen.polling).toBe(true);
      expect(mounted.screen.querySelector(".sb-screen-devices__values")?.hasAttribute("hidden")).toBe(
        false
      );
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      expect(reads()).toBe(2);
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      expect(reads()).toBe(3);
      Devices.unmount();
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS * 3);
      expect(reads()).toBe(3);
      expect(mounted.screen.polling).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it("skips a tick while a readings call is still in flight", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const held = deferred<DeviceReadingsDto>();
      world.deferred.device_readings = held as Deferred<unknown>;
      await mountScreen({ world });
      const reads = (): number =>
        world.calls.filter((call) => call.command === "device_readings").length;
      expect(reads()).toBe(1);
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS * 2);
      expect(reads()).toBe(1);
      held.resolve(readingsDto());
      await flush();
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      expect(reads()).toBe(2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("does not poll without devices and stops when the table empties", async () => {
    const emptyWorld = deviceWorld(emptyDto());
    const emptyMounted = await mountScreen({ world: emptyWorld });
    expect(emptyMounted.screen.polling).toBe(false);
    expect(emptyWorld.calls.filter((call) => call.command === "device_readings")).toHaveLength(0);
    Devices.unmount();
    document.body.replaceChildren();

    const world = deviceWorld(devicesDto());
    const mounted = await mountScreen({ world });
    expect(mounted.screen.polling).toBe(true);
    world.state = emptyDto();
    mounted.screen.begin();
    await flush();
    expect(mounted.screen.polling).toBe(false);
  });

  it("re-reads devices_state when a readings answer disagrees on the state", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const stateCalls = (): number =>
        world.calls.filter((call) => call.command === "devices_state").length;
      expect(stateCalls()).toBe(1);
      // The strap drops out: the readings answer says lost while the rendered
      // table still says ready — the state poll repaints the row as lost.
      world.readings.devices[2]!.state = "lost";
      const strapRow = world.state.devices[2]!;
      strapRow.line.state = "lost";
      strapRow.line.ready = false;
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      // One state poll per tick; the contradiction re-read is coalesced while
      // that poll is in flight (no second read in the same cycle).
      expect(stateCalls()).toBe(2);
      const rendered = mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")[2];
      expect(rendered?.getAttribute("data-state")).toBe("lost");
      // Later ticks keep the 1 Hz state cadence (one read per tick).
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS * 2);
      await flush();
      expect(stateCalls()).toBe(4);
    } finally {
      vi.useRealTimers();
    }
  });

  it("polls devices_state and updates signal, priority, role and resolved without a contradiction (issue 334)", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const assioma = (): HTMLElement | null =>
        mounted.screen.querySelector<HTMLElement>(
          '.sb-screen-devices__row[data-device-id="ble:11:22:33:44:55:66"]'
        );
      expect(assioma()?.querySelector(".sb-screen-devices__signal")?.getAttribute("data-signal")).toBe("fair");
      expect(
        assioma()?.querySelector<HTMLElement>('[data-column="priority"]')?.textContent
      ).toBe("PRIORITY 1");

      // The registry changes state-only fields: signal, the power priority
      // order and the resolved power source — no state disagreement at all.
      world.state.devices[1]!.signal = "poor";
      const power = world.state.priorities.find((entry) => entry.metric === "power")!;
      power.deviceIds = ["ble:aa:bb:cc:dd:ee:ff", "ble:11:22:33:44:55:66"];
      const resolved = world.state.resolved.find((entry) => entry.metric === "power")!;
      resolved.deviceId = "ble:aa:bb:cc:dd:ee:ff";
      resolved.deviceName = "Wahoo Kickr";

      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(
        assioma()?.querySelector(".sb-screen-devices__signal")?.getAttribute("data-signal")
      ).toBe("poor");
      expect(
        assioma()?.querySelector<HTMLElement>('[data-column="priority"]')?.textContent
      ).toBe("PRIORITY 2");
      expect(
        mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__regulation")?.textContent
      ).toContain("Wahoo Kickr · Wahoo Kickr");

      // A role change from the registry repaints the role cell and its meta.
      const assiomaRow = world.state.devices[1]!;
      assiomaRow.line.role = "speed";
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(assioma()?.getAttribute("data-role")).toBe("speed");
      expect(assioma()?.querySelector(".sb-screen-devices__device-meta")?.textContent).toBe(
        "Speed"
      );
    } finally {
      vi.useRealTimers();
    }
  });

  it("adds and removes rows when the device set changes while the route is open (issue 334)", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const rows = (): HTMLElement[] => [
        ...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__row")
      ];
      expect(rows()).toHaveLength(3);

      // A new meter appears in the registry and supplies a live reading.
      const added = structuredClone(world.state.devices[1]!);
      added.line.id = "ble:new";
      added.line.name = "New Meter";
      world.state.devices.push(added);
      world.readings.devices.push({
        deviceId: "ble:new",
        state: "ready",
        readings: [{ metric: "power", value: 199, ageMs: 100, stale: false }]
      });
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(rows()).toHaveLength(4);
      expect(rows().some((row) => row.getAttribute("data-device-id") === "ble:new")).toBe(true);

      // It vanishes again: the row goes with the next state poll.
      world.state.devices = world.state.devices.filter((row) => row.line.id !== "ble:new");
      world.readings.devices = world.readings.devices.filter(
        (row) => row.deviceId !== "ble:new"
      );
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(rows()).toHaveLength(3);
      expect(rows().some((row) => row.getAttribute("data-device-id") === "ble:new")).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it("does not rebuild the table when the state poll repeats the same registry state (issue 334)", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const stateCalls = (): number =>
        world.calls.filter((call) => call.command === "devices_state").length;
      expect(stateCalls()).toBe(1);
      const rowBefore = mounted.screen.querySelector(".sb-screen-devices__row");
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      // The poll happened, the signature matched, the DOM stayed put.
      expect(stateCalls()).toBe(2);
      expect(mounted.screen.querySelector(".sb-screen-devices__row")).toBe(rowBefore);
    } finally {
      vi.useRealTimers();
    }
  });

  it("stops the state and readings polls on unmount (issue 334)", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const calls = (command: string): number =>
        world.calls.filter((call) => call.command === command).length;
      expect(calls("device_readings")).toBe(1);
      expect(calls("devices_state")).toBe(1);
      expect(mounted.screen.readingsDto).not.toBeNull();
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(calls("device_readings")).toBe(2);
      expect(calls("devices_state")).toBe(2);
      Devices.unmount();
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS * 3);
      await flush();
      expect(calls("device_readings")).toBe(2);
      expect(calls("devices_state")).toBe(2);
      expect(mounted.screen.polling).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });

  it("pauses the state and readings polls while the document is hidden (issue 334)", async () => {
    vi.useFakeTimers();
    let hidden = false;
    const originalHidden = Object.getOwnPropertyDescriptor(document, "hidden");
    Object.defineProperty(document, "hidden", {
      configurable: true,
      get: () => hidden
    });
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const calls = (command: string): number =>
        world.calls.filter((call) => call.command === command).length;
      expect(calls("device_readings")).toBe(1);
      expect(calls("devices_state")).toBe(1);

      hidden = true;
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS * 2);
      await flush();
      expect(calls("device_readings")).toBe(1);
      expect(calls("devices_state")).toBe(1);

      hidden = false;
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(calls("device_readings")).toBe(2);
      expect(calls("devices_state")).toBe(2);
      expect(mounted.screen.polling).toBe(true);
    } finally {
      if (originalHidden !== undefined) Object.defineProperty(document, "hidden", originalHidden);
      else delete (document as unknown as { hidden?: boolean }).hidden;
    }
  });

  it("keeps one devices_state poll read in flight across ticks (issue 334)", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const stateCalls = (): number =>
        world.calls.filter((call) => call.command === "devices_state").length;
      expect(stateCalls()).toBe(1);

      const held = deferred<unknown>();
      world.deferred.devices_state = held;
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(stateCalls()).toBe(2);

      // The held state read blocks further state polls; readings still tick.
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS * 3);
      await flush();
      expect(stateCalls()).toBe(2);
      expect(world.calls.filter((call) => call.command === "device_readings")).toHaveLength(5);

      held.resolve(structuredClone(world.state));
      await flush();
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(stateCalls()).toBe(3);
      expect(mounted.screen.polling).toBe(true);
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps polling when a devices_state poll rejects and recovers on the next tick (issue 334)", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const stateCalls = (): number =>
        world.calls.filter((call) => call.command === "devices_state").length;
      expect(stateCalls()).toBe(1);

      // A failed state poll is not the screen error state: the next tick retries.
      world.reject.devices_state = "state unavailable";
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(stateCalls()).toBe(2);
      expect(mounted.screen.errorMessage).toBe("");
      expect(mounted.screen.polling).toBe(true);

      world.state.devices[1]!.signal = "poor";
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(stateCalls()).toBe(3);
      expect(
        mounted.screen
          .querySelector(
            '.sb-screen-devices__row[data-device-id="ble:11:22:33:44:55:66"] .sb-screen-devices__signal'
          )
          ?.getAttribute("data-signal")
      ).toBe("poor");
    } finally {
      vi.useRealTimers();
    }
  });

  it("shows fresh live values even when the row snapshot still says connecting (issue 334)", async () => {
    const world = deviceWorld(devicesDto());
    const assioma = world.state.devices[1]!;
    assioma.line.state = "connecting";
    assioma.line.ready = false;
    const mounted = await mountScreen({ world });
    const cell = mounted.screen.querySelector<HTMLElement>(
      '.sb-screen-devices__row[data-device-id="ble:11:22:33:44:55:66"] .sb-screen-devices__live-cell'
    );
    expect(cell?.getAttribute("data-live")).toBe("ok");
    expect(cell?.textContent).toContain("218 W");
  });

  it("renders a live target without a mode as its number and no unit", async () => {
    const world = deviceWorld(devicesDto());
    const target = world.readings.values.find((entry) => entry.valueType === "target")!;
    target.mode = null;
    const mounted = await mountScreen({ world });
    const cell = mounted.screen.querySelector<HTMLElement>(
      '.sb-screen-devices__value-cell[data-value-type="target"]'
    );
    expect(cell?.getAttribute("data-state")).toBe("live");
    expect(cell?.querySelector(".sb-screen-devices__value-number")?.textContent).toBe("148");
    expect(cell?.querySelector(".sb-screen-devices__value-unit")).toBeNull();
  });

  it("does not rebuild the table while a poll repeats the same values", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const rowBefore = mounted.screen.querySelector(".sb-screen-devices__row");
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(mounted.screen.querySelector(".sb-screen-devices__row")).toBe(rowBefore);
      // A changed value repaints: the row is rebuilt with the new figure.
      world.readings.values[0]!.value = 231;
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(mounted.screen.querySelector(".sb-screen-devices__row")).not.toBe(rowBefore);
      expect(
        mounted.screen.querySelector<HTMLElement>(
          '.sb-screen-devices__value-cell[data-value-type="power"] .sb-screen-devices__value-number'
        )?.textContent
      ).toBe("231");
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps the last rendered values when a poll rejects", async () => {
    vi.useFakeTimers();
    try {
      const world = deviceWorld(devicesDto());
      const mounted = await mountScreen({ world });
      const power = (): string | undefined =>
        mounted.screen.querySelector<HTMLElement>(
          '.sb-screen-devices__value-cell[data-value-type="power"] .sb-screen-devices__value-number'
        )?.textContent ?? undefined;
      expect(power()).toBe("218");
      world.reject.device_readings = "readings unavailable";
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(power()).toBe("218");
      expect(mounted.screen.errorMessage).toBe("");
      expect(mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__error")?.hidden).toBe(
        true
      );
      // The next successful answer decides again.
      world.readings.values[0]!.value = 231;
      await vi.advanceTimersByTimeAsync(DEVICES_POLL_MS);
      await flush();
      expect(power()).toBe("231");
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("Devices Bluetooth contention note (issue 553)", () => {
  it("prints no contention hint at all for two devices that stopped answering", async () => {
    const stuckA = row(
      {
        id: "ble:kickr",
        name: "Wahoo Kickr",
        role: "control",
        state: "reconnecting",
        ready: false,
        contention: "noAnswer"
      },
      "trainer",
      "good"
    );
    const stuckB = row(
      {
        id: "ble:hrm",
        name: "Garmin HRM",
        role: "heartRate",
        state: "reconnecting",
        ready: false,
        heartRate: true,
        contention: "noAnswer"
      },
      "heartRate",
      "fair"
    );
    const world = deviceWorld(dtoWith([stuckA, stuckB]));
    const mounted = await mountScreen({ world });
    const notes = [
      ...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__contention-note")
    ];
    expect(notes).toHaveLength(1);
    // The device overview keeps only the `busy` sentence: `noAnswer` leaves the
    // hint hidden and empty, no other wording replaces it.
    expect(notes[0]?.hidden).toBe(true);
    expect(notes[0]?.textContent).toBe("");
    expect(notes[0]?.getAttribute("data-contention")).toBe("");
    expect(mounted.screen.querySelectorAll(".sb-screen-devices__connection-note")).toHaveLength(0);
  });

  it("prints the busy contention hint once above the table, never in the rows", async () => {
    const stuck = row(
      {
        id: "ble:hrm",
        name: "Garmin HRM",
        role: "heartRate",
        state: "reconnecting",
        ready: false,
        heartRate: true,
        contention: "noAnswer"
      },
      "heartRate",
      "fair"
    );
    const busy = row(
      {
        id: "ble:kickr",
        name: "Wahoo Kickr",
        role: "control",
        state: "reconnecting",
        ready: false,
        contention: "busy"
      },
      "trainer",
      "good"
    );
    const world = deviceWorld(dtoWith([stuck, busy]));
    const mounted = await mountScreen({ world });
    const notes = [
      ...mounted.screen.querySelectorAll<HTMLElement>(".sb-screen-devices__contention-note")
    ];
    expect(notes).toHaveLength(1);
    expect(notes[0]?.hidden).toBe(false);
    expect(notes[0]?.textContent).toBe(t("common.bluetoothContention.busy"));
    expect(notes[0]?.getAttribute("data-contention")).toBe("busy");
    const table = mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__table");
    expect(table).not.toBeNull();
    expect(
      notes[0]!.compareDocumentPosition(table!) & Node.DOCUMENT_POSITION_FOLLOWING
    ).toBeTruthy();
    expect(mounted.screen.querySelectorAll(".sb-screen-devices__connection-note")).toHaveLength(0);
  });

  it("hides the page hint when no device carries a contention word", async () => {
    const world = deviceWorld(dtoWith([row({ id: "ble:kickr", name: "Wahoo Kickr", contention: null })]));
    const mounted = await mountScreen({ world });
    const note = mounted.screen.querySelector<HTMLElement>(".sb-screen-devices__contention-note");
    expect(note?.hidden).toBe(true);
    expect(note?.textContent).toBe("");
  });
});

describe("Devices adapter connection limit note (DEV-14 / F4)", () => {
  it("prints the core's limit sentence on the refused device's line, not the contention hint", async () => {
    const limit =
      "2 devices are connected and this Bluetooth adapter cannot hold another connection. Disconnect a device and try again.";
    const refused = row(
      {
        id: "ble:mps",
        name: "Fake MPS",
        role: "power",
        state: "lost",
        ready: false,
        contention: null,
        connectionLimit: limit
      },
      "cyclingPower",
      "good"
    );
    const stuck = row(
      {
        id: "ble:kickr",
        name: "Wahoo Kickr",
        role: "control",
        state: "reconnecting",
        ready: false,
        contention: "noAnswer"
      },
      "trainer",
      "good"
    );
    const world = deviceWorld(dtoWith([refused, stuck]));
    const mounted = await mountScreen({ world });
    const cells = [...mounted.screen.querySelectorAll(".sb-screen-devices__connection-cell")];
    const refusedNote = cells[0]?.querySelector(".sb-screen-devices__connection-note");
    expect(refusedNote?.textContent).toBe(limit);
    expect(refusedNote?.textContent).not.toContain("another program");
    expect(cells[1]?.querySelector(".sb-screen-devices__connection-note")).toBeNull();
    const pageNote = mounted.screen.querySelector<HTMLElement>(
      ".sb-screen-devices__contention-note"
    );
    // The stuck `noAnswer` device adds no page hint: the core's limit sentence
    // stays the only note on the page.
    expect(pageNote?.hidden).toBe(true);
    expect(pageNote?.textContent).toBe("");
  });
});
