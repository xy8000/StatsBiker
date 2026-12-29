// <sb-screen-devices> — the wide L08 Devices surface (UI-34, BLE plan order 12;
// DEV-01, DEV-02, DEV-04, DEV-05, DEV-11, PLT-12, PLT-19; the route scaffolding
// landed with UI-32).
//
// Built from the frozen record with Penpot out of the infrastructure
// (2026-12-20), so the written docs are the design input: `laptop-screens.md`
// §L08 (`L08 Devices`), `responsive.md` §`L08 Devices` (the measured column
// plan 260/300/300/220/72 at 1152 and the capped-fill flex rule),
// `dsn-01-cap01-cap02-states.md` and the checked-in export
// `docs/penpot/exports/light/l08-devices.png`; the detail panel follows
// `DSN-01 · Devices — roles and states`.
//
// The wide composition (inside the LaptopShell; the header `Devices` and the
// rail `devices` active belong to the shell):
//   - `Add device` is the one primary of the view and sits in the wide shell
//     footer bar (ISSUE-249, operator decision 2026-12-21: the screen has a
//     real footer, the button is not in a top row); it opens the Pair device
//     route (`pair`, UI-33);
//   - the DEV-04 sentence `ERG regulates on <control> · <power> records only`
//     is assembled from `devices` and `resolved`;
//   - the `Value types` strip (ISSUE-238) sits between that sentence and the
//     table: five tiles (power, cadence, heart rate, speed, target) with the
//     current value + unit, the resolving device, the secondary power line on
//     the POWER tile (`<control> · <W>`, only when the ERG loop regulates on
//     a device other than the resolved power source) and `● STALE n s` when a
//     value aged out; a stale or absent value is `—`, never a frozen number;
//   - the `Live` readings poll (ISSUE-238): `device_readings` at 1 Hz only
//     while this route is open and the table has rows, one request at a time;
//     an answer whose device state disagrees with the table re-reads
//     `devices_state()` once; a failed poll keeps the last rendered values;
//   - the six-column table `Category · Device · Live · Connection · Signal ·
//     Priority` renders one row per `DevicesDto.devices` (ISSUE-238 adds the
//     `Live` column): the category from `kind`, name + a meta line only when
//     it adds information (the read-only label on a read-only trainer, else
//     the role word only when it
//     differs from the kind word — ISSUE-234), the DEV-05 state word with its
//     tone dot (`ready` success, `closed` danger, else warning — a
//     remembered, switched-off device reads `Not connected` in warning) and
//     `ERG disabled` on a read-only row, the signal word with three bars
//     (good 3, fair 2, poor 1, unknown 0 — never a number) and the priority
//     cell (`CONTROL`, `READ-ONLY`, `PRIORITY n`, `—`);
//   - a row selects the device shown in the detail panel beside the table
//     (the DSN-01 composition: table | 320 px panel); the table flexes with
//     the capped-fill column rule. The panel is the trainer panel (unchanged
//     byte for byte) or the sensor panel (HR-Tracker, ISSUE-236), decided by
//     `row.kind`:
//     * trainer — `FTMS CHARACTERISTICS` with the six items and their
//       `present`/`missing` verdict from `missingCharacteristics` (S4: two
//       words only), `ERG · resistance` (Disabled with `readOnlyReason` on a
//       read-only trainer, Enabled on a controllable trainer), the `RECORDING`
//       line;
//     * sensor (`kind !== "trainer"`) — a `SENSOR` block with the facts a
//       strap or meter actually offers: the measurement characteristic of its
//       kind (`Heart Rate Measurement · 0x2A37` …), the body sensor location
//       (`0x2A38`) and the battery level (`0x2A19`) from `DeviceRowDto.sensor`
//       — `Not reported` where the sensor does not carry the fact, and only
//       the measurement row when the DTO has no `sensor` object at all. No
//       FTMS wording, no ERG state and no recording line for a sensor;
//     both branches share the per-metric `Set as measurement source` selection
//     and the two footer actions `Change role` / `Forget`;
//   - `Change role` opens the `sheet / Change role — laptop` (DialogShell +
//     DialogForm with the role radiogroup); `Save role` calls
//     `set_device_role(deviceId, role)` and the screen re-reads
//     `devices_state()`;
//   - `Set as measurement source` calls `set_source_priority(metric, order)`
//     with the device moved to the front of the metric's ordered ids and the
//     screen re-reads `devices_state()`;
//   - `Forget` opens the `dialog / Forget device — laptop` (DialogDanger in a
//     DialogShell, attached only while open); `forget_device(deviceId)` runs
//     on confirm only and the screen re-reads `devices_state()`;
//   - no devices is the contract EmptyState; a failed read is the EmptyState
//     with the reason and `Retry`.
//
// Every successful device command (`set_device_role`, `set_source_priority`,
// `forget_device`) re-reads `devices_state()` for this surface and emits one
// bubbling `sb-action { name: "devicesChanged" }` so the shell refreshes the
// rail foot in place (ISSUE-234).
//
// Compact/medium: `devices` is a wide-only route (no compact design exists;
// the compact entry is `pair`). The shell mounts the compact Pair surface for
// the `devices` route below 1200 px instead of this screen (ISSUE-234), so
// this module renders the wide L08 composition only — the placeholder branch
// and its phone header are gone. The wide screen calls `setHeader` (the
// LaptopShell owns the header and the rail).
//
// Every colour, type step, radius and spacing resolves from the token layer;
// no colour literal, no new token, no component added under components/.

import "./Devices.css";
import "../lib/tableBand.css";
import { ButtonSecondary } from "../components/ButtonSecondary";
import { DialogDanger } from "../components/DialogDanger";
import { DialogForm } from "../components/DialogForm";
import { DialogShell } from "../components/DialogShell";
import { EmptyState } from "../components/EmptyState";
import { SectionLabel } from "../components/SectionLabel";
import { t, type StringKey } from "../copy/strings";
import {
  deviceReadings,
  devicesState,
  forgetDevice,
  setDeviceRole,
  setSourcePriority,
  toErrorDto,
  type DeviceLineDto,
  type ErrorDto,
  type DeviceMetricReadingDto,
  type DeviceReadingRowDto,
  type DeviceReadingsDto,
  type DeviceRowDto,
  type DevicesDto,
  type MetricPriorityDto,
  type SensorFactsDto,
  type ValueReadingDto
} from "../ipc";
import { SbElement } from "../lib/element";
import { contentionNote, deviceLimitNote } from "../lib/contention";
import { formatAge, formatMetricValue, formatPercent } from "../lib/format";
import { DEVICES_CHANGED_ACTION, deviceKindLabel } from "./Pair";
import { createDeviceStatus, deviceTone } from "../lib/deviceStatus";
import type { ScreenContext } from "./screen";

/** The sb-action names the Devices screen handles (and the shell observes). */
export const DEVICES_ACTIONS = {
  /** `Add device` — opens the Pair device route (`pair`). */
  add: "addDevice",
  /** `Change role` of the detail panel footer — opens the role sheet. */
  changeRole: "changeRole",
  /** `Save role` of the role sheet — `set_device_role`. */
  saveRole: "saveRole",
  /** Cancel / close / scrim of the role sheet. */
  cancelRole: "cancelRole",
  /** `Forget` of the detail panel footer — opens the danger dialog. */
  forget: "forgetDevice",
  /** The danger dialog's confirm — `forget_device` only here. */
  confirmForget: "confirmForget",
  /** Cancel / scrim of the danger dialog. */
  cancelForget: "cancelForget",
  /** `Set as measurement source` — `set_source_priority` for the metric. */
  setSource: "setSourcePriority",
  /** The error state's `Retry`. */
  retry: "retryDevices"
} as const;

/** The four DEV-04 metrics in the fixed order (same order as the DTO rows). */
type MetricWord = "power" | "cadence" | "heartRate" | "speed";
const METRICS: readonly MetricWord[] = ["power", "cadence", "heartRate", "speed"];

/** The five value types in the DTO's fixed order (ISSUE-238; target last). */
export type ValueTypeWord = "power" | "cadence" | "heartRate" | "speed" | "target";
export const VALUE_TYPES: readonly ValueTypeWord[] = [
  "power",
  "cadence",
  "heartRate",
  "speed",
  "target"
];

/** The live readings poll cadence while the route is open (1 Hz, E3). */
export const DEVICES_POLL_MS = 1000;

/** The catalogue label of each value type. */
const VALUE_TYPE_KEYS: Readonly<Record<string, StringKey>> = {
  power: "screens.devices.values.type.power",
  cadence: "screens.devices.values.type.cadence",
  heartRate: "screens.devices.values.type.heartRate",
  speed: "screens.devices.values.type.speed",
  target: "screens.devices.values.type.target"
};

/** The measured unit of each metric; the target unit depends on its mode. */
const LIVE_UNIT_KEYS: Readonly<Record<string, StringKey>> = {
  power: "screens.devices.values.unit.power",
  cadence: "screens.devices.values.unit.cadence",
  heartRate: "screens.devices.values.unit.heartRate",
  speed: "screens.devices.values.unit.speed"
};

/** The DEV-05 states in which a device supplies live values (E4). */
export function deviceIsLive(state: string): boolean {
  return state === "ready" || state === "degraded";
}

/** The catalogue label of a value type; an unknown word prints as-is. */
export function valueTypeLabel(word: string): string {
  const key = VALUE_TYPE_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The unit word of a measured metric (empty for an unknown metric). */
export function liveUnitText(metric: string): string {
  const key = LIVE_UNIT_KEYS[metric];
  return key === undefined ? "" : t(key);
}

/** The unit word of the target: `W` for ERG, `%` for SIM, empty without a mode. */
export function targetUnitText(mode: string | null): string {
  if (mode === "erg") return t("screens.devices.values.unit.targetErg");
  if (mode === "sim") return t("screens.devices.values.unit.targetSim");
  return "";
}

/** The mode word of the target (`ERG` / `SIM`), empty without a mode. */
export function targetModeText(mode: string | null): string {
  if (mode === "erg") return t("screens.devices.values.mode.erg");
  if (mode === "sim") return t("screens.devices.values.mode.sim");
  return "";
}

/**
 * One live value with its unit (`205 W`, `88 rpm`, `218 W`), or the single
 * absent sign `—` when there is no value — never `N.A.` on this surface.
 */
export function liveValueText(metric: string, value: number | null): string {
  if (value === null) return t("screens.devices.live.absent");
  const unit = liveUnitText(metric);
  return unit === "" ? formatMetricValue(value) : `${formatMetricValue(value)} ${unit}`;
}

/** The readings row of one device in the live DTO, or null. */
export function readingRowOf(
  dto: DeviceReadingsDto | null,
  deviceId: string
): DeviceReadingRowDto | null {
  if (dto === null || !Array.isArray(dto.devices)) return null;
  return dto.devices.find((row) => row.deviceId === deviceId) ?? null;
}

/** The newest reading of one metric of one device, or null. */
export function metricReadingOf(
  dto: DeviceReadingsDto | null,
  deviceId: string,
  metric: string
): DeviceMetricReadingDto | null {
  const row = readingRowOf(dto, deviceId);
  if (row === null) return null;
  return row.readings.find((reading) => reading.metric === metric) ?? null;
}

/**
 * The table Live cell's state: `ok` when at least one metric is fresh,
 * `stale` when none is fresh but one has aged out, `absent` without a sample
 * and `offline` for a device that is not connected (`—` once, E4).
 */
export function liveCellState(
  dto: DeviceReadingsDto | null,
  deviceId: string,
  state: string
): "ok" | "stale" | "absent" | "offline" {
  if (!deviceIsLive(state)) return "offline";
  const row = readingRowOf(dto, deviceId);
  if (row === null) return "absent";
  if (row.readings.some((reading) => reading.value !== null && !reading.stale)) return "ok";
  if (row.readings.some((reading) => reading.stale)) return "stale";
  return "absent";
}

/** One value-type row of the live DTO, or null when the DTO lacks it. */
export function valueEntryOf(
  dto: DeviceReadingsDto | null,
  valueType: string
): ValueReadingDto | null {
  if (dto === null || !Array.isArray(dto.values)) return null;
  return dto.values.find((entry) => entry.valueType === valueType) ?? null;
}

/** The tile state of one value type: live value, stale value or absent. */
export function valueTileState(entry: ValueReadingDto | null): "live" | "stale" | "absent" {
  if (entry === null || entry.value === null) return "absent";
  return entry.stale ? "stale" : "live";
}

/** The device id encoded in `ergRegulatesOn` (`<device>:power`), or null. */
export function ergRegulatesOnDeviceId(dto: DeviceReadingsDto | null): string | null {
  const key = dto?.ergRegulatesOn ?? null;
  if (key === null || !key.endsWith(":power")) return null;
  const deviceId = key.slice(0, -":power".length);
  return deviceId === "" ? null : deviceId;
}

/**
 * The POWER tile's third line — the control device's own power beside the
 * resolved measurement source (DEV-04, E6): `Wahoo Kickr · 205 W`. Shown only
 * when the ERG loop regulates on a device other than the resolved power
 * source and both carry a fresh value; empty otherwise.
 */
export function secondaryPowerText(
  dto: DeviceReadingsDto | null,
  devices: readonly DeviceRowDto[]
): string {
  const controlId = ergRegulatesOnDeviceId(dto);
  if (dto === null || controlId === null) return "";
  const power = valueEntryOf(dto, "power");
  if (power === null || power.value === null || power.stale) return "";
  if (power.deviceId === null || power.deviceId === controlId) return "";
  const control = metricReadingOf(dto, controlId, "power");
  if (control === null || control.value === null || control.stale) return "";
  const controlName = devices.find((row) => row.line.id === controlId)?.line.name ?? "";
  if (controlName === "") return "";
  return `${controlName}${t("screens.devices.live.separator")}${liveValueText("power", control.value)}`;
}

/** The target tile's source line: `<device> · ERG` / `<device> · SIM`, or `—`. */
export function targetSourceText(entry: ValueReadingDto | null): string {
  if (entry === null || entry.value === null) return t("screens.devices.live.absent");
  const mode = targetModeText(entry.mode);
  if (entry.deviceName === null || mode === "") return t("screens.devices.live.absent");
  return `${entry.deviceName}${t("screens.devices.live.separator")}${mode}`;
}

/** The measured tile's source line: the resolving device name, or `—`. */
export function measuredSourceText(entry: ValueReadingDto | null): string {
  if (entry === null || entry.deviceName === null) return t("screens.devices.live.absent");
  return entry.deviceName;
}

/** The point + word marker of a stale value: `● STALE 18 s` (LIVE-06, E4). */
export function staleMarkerText(ageMs: number | null): string {
  return `${t("common.stale")} ${formatAge(ageMs)}`;
}

/**
 * The displayed form of a readings answer: a value's age only matters while
 * it is stale (a fresh value never shows its age), so a poll that returns the
 * same values produces the same signature and the screen skips the re-render
 * — the table keeps the keyboard focus and hover of the row it is rebuilding
 * nothing of (ISSUE-238, E3/E4).
 */
export function readingsSignature(dto: DeviceReadingsDto): string {
  const devices = (Array.isArray(dto.devices) ? dto.devices : []).map(
    (row) =>
      `${row.deviceId}:${row.state}:` +
      (Array.isArray(row.readings) ? row.readings : [])
        .map((reading) =>
          reading.stale
            ? `${reading.metric}=stale@${Math.floor((reading.ageMs ?? 0) / 1000)}`
            : `${reading.metric}=${reading.value}`
        )
        .join(",")
  );
  const values = (Array.isArray(dto.values) ? dto.values : []).map(
    (entry) =>
      `${entry.valueType}=${entry.value}:${entry.stale}:${Math.floor((entry.ageMs ?? 0) / 1000)}:` +
      `${entry.deviceName ?? ""}:${entry.mode ?? ""}`
  );
  return `${dto.ergRegulatesOn ?? ""}|${devices.join(";")}|${values.join(";")}`;
}

/**
 * The displayed form of a `devices_state` answer (issue 334): the rows' identity,
 * kind, role, state, signal, capabilities, read-only/contention facts and
 * sensor facts, plus the priorities, resolved sources and host capabilities.
 * A state poll that repeats the same registry state produces the same
 * signature, so the table is not rebuilt (focus, hover and row identity stay).
 */
export function stateSignature(dto: DevicesDto): string {
  const caps = dto.capabilities;
  const devices = (Array.isArray(dto.devices) ? dto.devices : []).map((row) => {
    const line = row.line;
    const sensor =
      row.sensor === null
        ? "-"
        : `${row.sensor.batteryPercent ?? ""}:${row.sensor.bodyLocation ?? ""}`;
    return [
      line.id,
      line.name,
      line.role,
      line.state,
      line.ready ? 1 : 0,
      line.control ? 1 : 0,
      line.simulation ? 1 : 0,
      line.resistance ? 1 : 0,
      line.power ? 1 : 0,
      line.cadence ? 1 : 0,
      line.heartRate ? 1 : 0,
      line.speed ? 1 : 0,
      (Array.isArray(line.missingCharacteristics) ? line.missingCharacteristics : []).join(","),
      line.readOnlyReason ?? "",
      line.contention ?? "",
      line.connectionLimit ?? "",
      row.kind,
      row.signal,
      sensor
    ].join(":");
  });
  const priorities = (Array.isArray(dto.priorities) ? dto.priorities : []).map(
    (entry) => `${entry.metric}=${(Array.isArray(entry.deviceIds) ? entry.deviceIds : []).join(",")}`
  );
  const resolved = (Array.isArray(dto.resolved) ? dto.resolved : []).map(
    (entry) => `${entry.metric}=${entry.deviceId ?? ""}:${entry.deviceName ?? ""}`
  );
  return `${caps.ble}:${caps.ant}:${caps.platform ?? ""}|${devices.join(";")}|${priorities.join(";")}|${resolved.join(";")}`;
}

/** The five table columns, left to right (order of the header and the row). */
type ColumnKey = "category" | "device" | "live" | "connection" | "signal" | "priority";
const COLUMNS: readonly { readonly key: ColumnKey; readonly labelKey: StringKey }[] = [
  { key: "category", labelKey: "screens.devices.columns.category" },
  { key: "device", labelKey: "screens.devices.columns.device" },
  { key: "live", labelKey: "screens.devices.columns.live" },
  { key: "connection", labelKey: "screens.devices.columns.connection" },
  { key: "signal", labelKey: "screens.devices.columns.signal" },
  { key: "priority", labelKey: "screens.devices.columns.priority" }
];

/**
 * The six FTMS characteristics / features of the DEV-01 report, in the fixed
 * order of `MissingCharacteristic::items()` in the domain: the wire words of
 * `DeviceLineDto.missingCharacteristics` and their catalogue labels.
 */
export const CHARACTERISTICS: readonly { readonly word: string; readonly labelKey: StringKey }[] = [
  { word: "feature", labelKey: "screens.devices.panel.characteristic.feature" },
  { word: "indoorBikeData", labelKey: "screens.devices.panel.characteristic.indoorBikeData" },
  { word: "controlPoint", labelKey: "screens.devices.panel.characteristic.controlPoint" },
  { word: "targetPower", labelKey: "screens.devices.panel.characteristic.targetPower" },
  { word: "targetResistance", labelKey: "screens.devices.panel.characteristic.targetResistance" },
  { word: "simulation", labelKey: "screens.devices.panel.characteristic.simulation" }
];

const SIGNAL_KEYS: Readonly<Record<string, StringKey>> = {
  good: "screens.devices.signal.good",
  fair: "screens.devices.signal.fair",
  poor: "screens.devices.signal.poor",
  unknown: "screens.devices.signal.unknown"
};

/** How many of the three signal bars a word lights (A-BLE-3 words). */
const SIGNAL_LIT: Readonly<Record<string, number>> = { good: 3, fair: 2, poor: 1 };

const ROLE_KEYS: Readonly<Record<string, StringKey>> = {
  control: "screens.devices.role.control",
  power: "screens.devices.role.power",
  cadence: "screens.devices.role.cadence",
  heartRate: "screens.devices.role.heartRate",
  speed: "screens.devices.role.speed"
};

/** The catalogue label of a role / metric word; an unknown word prints as-is. */
export function roleLabel(role: string): string {
  const key = ROLE_KEYS[role];
  return key === undefined ? role : t(key);
}

/** The catalogue label of a signal word; an unknown word prints as-is. */
export function signalWordLabel(word: string): string {
  const key = SIGNAL_KEYS[word];
  return key === undefined ? word : t(key);
}

/** The number of lit bars (0 … 3) of a signal word; unknown lights none. */
export function signalBarsLit(word: string): number {
  const lit = SIGNAL_LIT[word];
  return lit === undefined ? 0 : lit;
}

/** True when the line carries the DEV-01 labelled read-only reason. */
export function isReadOnly(line: DeviceLineDto): boolean {
  return line.readOnlyReason !== null;
}

/**
 * The second line of a table row's Device cell (ISSUE-234): the read-only
 * label on a read-only trainer; otherwise the role word only when it differs
 * from the category's kind word — a row must not say `Power` twice
 * (`Power / Assioma Duo`, not `Power / Assioma Duo / Power`). Empty means no
 * meta line at all.
 */
export function deviceMetaText(row: DeviceRowDto): string {
  if (isReadOnly(row.line)) return t("screens.devices.readOnly");
  const role = roleLabel(row.line.role);
  return role === deviceKindLabel(row.kind) ? "" : role;
}

/**
 * The detail panel's meta line: `kind · role`, or just the kind word when the
 * role word already says the same thing (the same rule as the table row).
 */
export function devicePanelMetaText(row: DeviceRowDto): string {
  const kind = deviceKindLabel(row.kind);
  const role = roleLabel(row.line.role);
  if (role === kind) return kind;
  return `${kind}${t("screens.devices.panel.joinDot")}${role}`;
}

/** Six characteristic verdicts (`present` / `missing`) from the DTO words. */
export function characteristicVerdicts(
  line: DeviceLineDto
): { readonly word: string; readonly labelKey: StringKey; readonly verdict: "present" | "missing" }[] {
  const missing = new Set(
    Array.isArray(line.missingCharacteristics) ? line.missingCharacteristics : []
  );
  return CHARACTERISTICS.map(({ word, labelKey }) => ({
    word,
    labelKey,
    verdict: missing.has(word) ? "missing" : "present"
  }));
}

/** The measurement characteristic of each sensor kind (HR-Tracker, ISSUE-236). */
const SENSOR_MEASUREMENT_KEYS: Readonly<Record<string, StringKey>> = {
  heartRate: "screens.devices.panel.sensor.measurement.heartRate",
  cyclingPower: "screens.devices.panel.sensor.measurement.cyclingPower",
  speedCadence: "screens.devices.panel.sensor.measurement.speedCadence"
};

/** The Bluetooth SIG body sensor location words (`0x2A38`, values 0…6). */
const SENSOR_LOCATION_KEYS: Readonly<Record<string, StringKey>> = {
  other: "screens.devices.panel.sensor.location.other",
  chest: "screens.devices.panel.sensor.location.chest",
  wrist: "screens.devices.panel.sensor.location.wrist",
  finger: "screens.devices.panel.sensor.location.finger",
  hand: "screens.devices.panel.sensor.location.hand",
  earLobe: "screens.devices.panel.sensor.location.earLobe",
  foot: "screens.devices.panel.sensor.location.foot"
};

/** One row of the sensor block: the row hook, its catalogue label and its value. */
export type SensorFact = {
  readonly key: "measurement" | "bodyLocation" | "battery";
  readonly labelKey: StringKey;
  readonly value: string;
};

/**
 * The measurement row's value of a sensor kind, or "" for a kind that has no
 * catalogue word (`deviceKindLabel` naming is `KIND_KEYS`' job; the panel must
 * not invent a measurement characteristic).
 */
export function sensorMeasurementText(kind: string): string {
  const key = SENSOR_MEASUREMENT_KEYS[kind];
  return key === undefined ? "" : t(key);
}

/**
 * The body sensor location word; `null` reads `Not reported` (the sensor does
 * not carry the fact — never `N.A.`, which means "no measurement").
 */
export function sensorLocationText(location: string | null): string {
  if (location === null) return t("screens.devices.panel.sensor.notReported");
  const key = SENSOR_LOCATION_KEYS[location];
  return key === undefined ? location : t(key);
}

/** The battery word: the level through `formatPercent`, else `Not reported`. */
export function sensorBatteryText(percent: number | null): string {
  return percent === null
    ? t("screens.devices.panel.sensor.notReported")
    : formatPercent(percent);
}

/**
 * The sensor block's rows: the measurement row of the kind, then — when the
 * DTO carries a `sensor` object — the body sensor location and the battery
 * level. Without a `sensor` object only the measurement row remains.
 */
export function sensorFacts(row: DeviceRowDto): SensorFact[] {
  const facts: SensorFact[] = [];
  const measurement = sensorMeasurementText(row.kind);
  if (measurement !== "") {
    facts.push({
      key: "measurement",
      labelKey: "screens.devices.panel.sensor.measurement.label",
      value: measurement
    });
  }
  const sensor: SensorFactsDto | null | undefined = row.sensor;
  if (sensor === null || sensor === undefined) return facts;
  facts.push(
    {
      key: "bodyLocation",
      labelKey: "screens.devices.panel.sensor.bodyLocation",
      value: sensorLocationText(sensor.bodyLocation)
    },
    {
      key: "battery",
      labelKey: "screens.devices.panel.sensor.battery",
      value: sensorBatteryText(sensor.batteryPercent)
    }
  );
  return facts;
}

/** One metric's stored priority row, or undefined when the DTO lacks it. */
function priorityRow(
  priorities: readonly MetricPriorityDto[],
  metric: string
): MetricPriorityDto | undefined {
  return priorities.find((row) => row.metric === metric);
}

/** One role option of the Change role sheet: the word and whether it is refused. */
export type RoleOption = {
  readonly role: string;
  readonly disabled: boolean;
};

/** The other row of `devices` that holds the control role, when one does. */
function controlHolder(
  line: DeviceLineDto,
  devices: readonly DeviceRowDto[]
): DeviceRowDto | undefined {
  return devices.find((row) => row.line.id !== line.id && row.line.role === "control");
}

/**
 * The roles the Change role sheet offers for a device (DEV-04, issue 554), in the
 * fixed core order control, power, cadence, heart rate, speed:
 *  - the control trainer lists its current role only (no hand-over between
 *    two connected trainers);
 *  - every other device lists `control` first when it is a control-capable
 *    trainer (`control` capability), disabled while another device of
 *    `devices` holds the control role; then every metric role its capability
 *    flags report; then its current role at its canonical position. A metric
 *    the device does not report is hidden, never disabled.
 */
export function roleOptions(
  line: DeviceLineDto,
  devices: readonly DeviceRowDto[]
): RoleOption[] {
  if (line.role === "control") return [{ role: "control", disabled: false }];
  const held = controlHolder(line, devices) !== undefined;
  const roles: string[] = [];
  if (line.control) roles.push("control");
  for (const metric of METRICS) {
    if (line[metric] || line.role === metric) roles.push(metric);
  }
  if (!roles.includes(line.role)) roles.push(line.role);
  return roles.map((role) => ({ role, disabled: role === "control" && held }));
}

/**
 * The one caption sentence under the role list, empty (hidden) when there is
 * none: the control trainer keeps Control; a control-capable trainer beside
 * a control holder names that holder; a single-role device says it measures
 * one metric only.
 */
export function roleCaption(line: DeviceLineDto, devices: readonly DeviceRowDto[]): string {
  if (line.role === "control") return t("screens.devices.roleSheet.caption.controlKept");
  const holder = controlHolder(line, devices);
  if (holder !== undefined && line.control) {
    return `${t("screens.devices.roleSheet.caption.controlHeldPrefix")} ${holder.line.name}.`;
  }
  if (roleOptions(line, devices).length === 1) {
    return t("screens.devices.roleSheet.caption.singleMetric");
  }
  return "";
}

const ROLE_REFUSAL_KEYS: Readonly<Record<string, StringKey>> = {
  "screens.devices.roleSheet.refused.controlHeld": "screens.devices.roleSheet.refused.controlHeld",
  "screens.devices.roleSheet.refused.controlKept": "screens.devices.roleSheet.refused.controlKept",
  "screens.devices.roleSheet.refused.metricMissing":
    "screens.devices.roleSheet.refused.metricMissing",
  "screens.devices.roleSheet.refused.notControllable":
    "screens.devices.roleSheet.refused.notControllable"
};

const ROLE_REFUSAL_WORDS: Readonly<Record<string, StringKey>> = {
  controlHeld: "screens.devices.roleSheet.refused.controlHeld",
  controlKept: "screens.devices.roleSheet.refused.controlKept",
  metricMissing: "screens.devices.roleSheet.refused.metricMissing",
  notControllable: "screens.devices.roleSheet.refused.notControllable"
};

/**
 * The copy key of a refused `set_device_role`: the DTO's `copyKey` when it is
 * one of the refusal vocabulary's keys, else the key of its `reason` word,
 * else `unknown` — the raw `ErrorDto.message` never reaches the sheet.
 */
export function roleRefusalKey(error: ErrorDto | null): StringKey {
  if (error !== null) {
    const copyKey = typeof error.copyKey === "string" ? error.copyKey : "";
    const byCopyKey = ROLE_REFUSAL_KEYS[copyKey];
    if (byCopyKey !== undefined) return byCopyKey;
    const word = typeof error.reason === "string" ? error.reason : "";
    const byWord = ROLE_REFUSAL_WORDS[word];
    if (byWord !== undefined) return byWord;
  }
  return "screens.devices.roleSheet.refused.unknown";
}

/** The catalogue sentence of a refused role change (issue 554). */
export function roleRefusalText(error: ErrorDto | null): string {
  return t(roleRefusalKey(error));
}

/**
 * The metrics the detail panel lets the operator set this device as the
 * source for: the metrics it can measure plus the metrics whose stored
 * priority list already names it.
 */
export function deviceMetrics(
  line: DeviceLineDto,
  priorities: readonly MetricPriorityDto[]
): MetricWord[] {
  return METRICS.filter((metric) => {
    if (line[metric]) return true;
    const row = priorityRow(priorities, metric);
    return row !== undefined && row.deviceIds.includes(line.id);
  });
}

/** The priority cell word of one device row. */
export function priorityCellText(row: DeviceRowDto, dto: DevicesDto): string {
  if (isReadOnly(row.line)) return t("screens.devices.priority.readOnly");
  if (row.line.role === "control") return t("screens.devices.priority.control");
  const priorities = Array.isArray(dto.priorities) ? dto.priorities : [];
  const list = priorityRow(priorities, row.line.role);
  const rank = list === undefined ? -1 : list.deviceIds.indexOf(row.line.id);
  if (rank < 0) return t("screens.devices.priority.none");
  return `${t("screens.devices.priority.prefix")} ${rank + 1}`;
}

/**
 * The DEV-04 sentence `ERG regulates on <control device> · <power source>
 * records only`, assembled from the control-role row of `devices` and the
 * `power` row of `resolved`; empty (hidden) when either is absent so the
 * screen invents no sentence for a half-filled state.
 */
export function regulationText(dto: DevicesDto): string {
  const devices = Array.isArray(dto.devices) ? dto.devices : [];
  const control = devices.find((row) => row.line.role === "control");
  const resolved = Array.isArray(dto.resolved) ? dto.resolved : [];
  const power = resolved.find((row) => row.metric === "power");
  const controlName = control === undefined ? "" : control.line.name;
  const powerName = power === undefined || power.deviceName === null ? "" : power.deviceName;
  if (controlName === "" || powerName === "") return "";
  return (
    `${t("screens.devices.regulation.prefix")} ${controlName}` +
    `${t("screens.devices.regulation.separator")}${powerName} ` +
    `${t("screens.devices.regulation.recordsOnly")}`
  );
}

/** The RECORDING line of the detail panel (`Power + Cadence · still recorded`). */
export function recordingText(line: DeviceLineDto): string {
  const parts = METRICS.filter((metric) => line[metric]).map((metric) => roleLabel(metric));
  if (parts.length === 0) return t("common.notAvailable");
  return (
    `${parts.join(t("screens.devices.panel.joinPlus"))}` +
    `${t("screens.devices.panel.joinDot")}${t("screens.devices.panel.stillRecorded")}`
  );
}

/** The current order of one metric's ids as device names (` · ` separated). */
export function priorityOrderText(ids: readonly string[], devices: readonly DeviceRowDto[]): string {
  if (ids.length === 0) return t("screens.devices.priority.none");
  return ids
    .map((id) => {
      const row = devices.find((candidate) => candidate.line.id === id);
      return row === undefined ? id : row.line.name;
    })
    .join(t("screens.devices.panel.joinDot"));
}

interface DevicesParts {
  readonly body: HTMLDivElement;
  readonly regulation: HTMLParagraphElement;
  readonly contention: HTMLParagraphElement;
  readonly values: HTMLElement;
  readonly valueGrid: HTMLDivElement;
  readonly actionError: HTMLParagraphElement;
  readonly layout: HTMLDivElement;
  readonly table: HTMLDivElement;
  readonly panel: HTMLElement;
  readonly empty: EmptyState;
  readonly errorView: EmptyState;
  readonly roleShell: DialogShell;
  readonly roleForm: DialogForm;
  readonly roleGroup: HTMLDivElement;
  readonly roleCaption: HTMLParagraphElement;
  readonly roleError: HTMLParagraphElement;
  readonly forgetShell: DialogShell;
  readonly forgetDialog: DialogDanger;
}

/** The table cell of one column, with its role and data-column hooks. */
function createCell(column: ColumnKey, text = ""): HTMLDivElement {
  const cell = document.createElement("div");
  cell.className = "sb-screen-devices__cell";
  cell.setAttribute("role", "cell");
  cell.setAttribute("data-column", column);
  cell.textContent = text;
  return cell;
}

export class ScreenDevices extends SbElement {
  #arrangement = "";
  #parts: DevicesParts | null = null;
  #dto: DevicesDto | null = null;
  #rows: DeviceRowDto[] = [];
  #errorMessage = "";
  #panelError: string | null = null;
  #selectedId: string | null = null;
  #roleSheetId: string | null = null;
  #roleDraft = "";
  #roleError: string | null = null;
  #roleBusy = false;
  #forgetId: string | null = null;
  #forgetBusy = false;
  #busy = false;
  #generation = 0;
  #loadToken = 0;
  #readings: DeviceReadingsDto | null = null;
  #readingsSignature = "";
  #readingsToken = 0;
  #stateSignature = "";
  #stateToken = 0;
  #pollTimer: ReturnType<typeof setInterval> | null = null;
  #pollInFlight = false;
  #stateReloadInFlight = false;

  /** The wide shell header writer (mount passes ScreenContext.setHeader). */
  public setHeader: ((title: string, subtitle: string) => void) | null = null;

  /**
   * The wide shell footer writer (mount passes ScreenContext.setFooterAction):
   * `Add device` is the one primary action of L08 and sits in the shell's
   * footer bar (ISSUE-249), never in a body row.
   */
  public setFooter: ((label: string, actionName: string, disabled: boolean) => void) | null = null;

  constructor() {
    super();
    this.addEventListener("sb-action", this.onAction);
  }

  /**
   * Escape closes the topmost open dialog wherever the focus sits: the
   * document-level listener (the ExportFlow pattern) catches presses on the
   * scrim, the focused control and the body alike — a dialog keeps focus on
   * its card, which is not inside this host's own keydown path.
   */
  override connectedCallback(): void {
    super.connectedCallback();
    document.addEventListener("keydown", this.onKeydown);
  }

  disconnectedCallback(): void {
    document.removeEventListener("keydown", this.onKeydown);
    // Leaving the route stops both polls and drops any late answer.
    this.stopPolling();
    this.#readingsToken += 1;
    this.#stateToken += 1;
    this.#stateReloadInFlight = false;
    this.#generation += 1;
  }

  /** The last `device_readings` answer, or null before it arrived. */
  get readingsDto(): DeviceReadingsDto | null {
    return this.#readings;
  }

  /** True while the 1 Hz readings poll is running. */
  get polling(): boolean {
    return this.#pollTimer !== null;
  }

  /** The last `devices_state` answer, or null before it arrived. */
  get dto(): DevicesDto | null {
    return this.#dto;
  }

  /** The device id whose detail panel is open, or null. */
  get selectedId(): string | null {
    return this.#selectedId;
  }

  /** The device id whose Change role sheet is open, or null. */
  get roleSheetId(): string | null {
    return this.#roleSheetId;
  }

  /** The device id whose Forget confirmation is open, or null. */
  get forgetDeviceId(): string | null {
    return this.#forgetId;
  }

  /** The screen error message (the failed `devices_state` read), or "". */
  get errorMessage(): string {
    return this.#errorMessage;
  }

  /**
   * Start the wide surface: reset the state (selection, sheets, errors) and
   * read `devices_state()`. Entering the route again starts clean.
   */
  begin(): void {
    this.#generation += 1;
    this.stopPolling();
    this.#readingsToken += 1;
    this.#stateToken += 1;
    this.#stateReloadInFlight = false;
    this.#dto = null;
    this.#rows = [];
    this.#readings = null;
    this.#readingsSignature = "";
    this.#stateSignature = "";
    this.#errorMessage = "";
    this.#panelError = null;
    this.#selectedId = null;
    this.#roleSheetId = null;
    this.#roleDraft = "";
    this.#roleError = null;
    this.#roleBusy = false;
    this.#forgetId = null;
    this.#forgetBusy = false;
    this.#busy = false;
    this.requestRender();
    this.load();
  }

  protected render(): void {
    this.classList.add("sb-screen-devices");
    this.setAttribute("data-layout", "wide");
    const parts = this.ensureParts();
    this.setHeader?.(t("screens.devices.title"), "");
    this.setFooter?.(t("screens.devices.addDevice"), DEVICES_ACTIONS.add, false);
    this.renderWide(parts);
    this.compose(parts);
  }

  // ---- reads / commands -----------------------------------------------------

  /** Read `devices_state()`; a late or disconnected answer is dropped. */
  private load(): void {
    const token = ++this.#loadToken;
    // A command re-read supersedes any state poll still on its way.
    this.#stateToken += 1;
    this.#stateReloadInFlight = false;
    devicesState().then(
      (dto) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.applyDto(dto);
      },
      (error: unknown) => {
        if (token !== this.#loadToken || !this.isConnected) return;
        this.#errorMessage = toErrorDto(error).message;
        this.#dto = null;
        this.#rows = [];
        this.requestRender();
      }
    );
  }

  /** Apply a `DevicesDto` answer: rows, poll lifecycle and re-render. */
  private applyDto(dto: DevicesDto): void {
    this.#errorMessage = "";
    const signature = stateSignature(dto);
    const unchanged = signature === this.#stateSignature;
    this.#stateSignature = signature;
    this.#dto = dto;
    this.#rows = Array.isArray(dto.devices) ? dto.devices : [];
    // No polling without devices (E3): the timer runs only while the table
    // has rows, starts with the first row list and stops when it empties.
    if (this.#rows.length === 0) {
      this.stopPolling();
      this.#readings = null;
    } else if (this.#pollTimer === null) {
      this.startPolling();
    }
    // A repeated state poll leaves the DOM alone (focus/hover/row identity).
    if (!unchanged) this.requestRender();
  }

  // ---- live readings poll (ISSUE-238, E3; state poll issue 334) -----------------

  /** Start the 1 Hz poll and read the readings once now (one request each). */
  private startPolling(): void {
    if (this.#pollTimer !== null) return;
    this.#pollTimer = setInterval(() => this.pollTick(), DEVICES_POLL_MS);
    // The state came with `load()`; the first tick polls both reads.
    this.pollReadings();
  }

  /** Stop both polls and invalidate any answer still on its way. */
  private stopPolling(): void {
    if (this.#pollTimer !== null) {
      clearInterval(this.#pollTimer);
      this.#pollTimer = null;
    }
    this.#pollInFlight = false;
    this.#stateToken += 1;
    this.#stateReloadInFlight = false;
  }

  /** One poll cycle: the live readings and the registry's device state. */
  private pollTick(): void {
    this.pollReadings();
    this.pollState();
  }

  /** One `device_readings` read; a busy poll skips the tick. */
  private pollReadings(): void {
    if (document.hidden || this.#pollInFlight || this.#rows.length === 0) return;
    const generation = this.#generation;
    const token = ++this.#readingsToken;
    this.#pollInFlight = true;
    deviceReadings().then(
      (dto) => {
        this.#pollInFlight = false;
        if (generation !== this.#generation || token !== this.#readingsToken) return;
        if (!this.isConnected) return;
        this.applyReadings(dto);
      },
      () => {
        // A failed poll is not an error state: the last rendered values
        // stay until the next answer decides (E4).
        this.#pollInFlight = false;
      }
    );
  }

  /**
   * One `devices_state` read per cycle (issue 334): signal, priority, role,
   * panel and the device set come from the registry and are not carried by
   * `device_readings`. Paused while hidden and without rows (E3), one read
   * at a time; an identical answer leaves the table unrendered.
   */
  private pollState(): void {
    if (document.hidden || this.#stateReloadInFlight || this.#rows.length === 0) return;
    this.requestStateReload();
  }

  /** Apply a readings answer; a changed device state re-reads once (E4). */
  private applyReadings(dto: DeviceReadingsDto): void {
    this.#readings = dto;
    const signature = readingsSignature(dto);
    const unchanged = signature === this.#readingsSignature;
    this.#readingsSignature = signature;
    const readingRows = Array.isArray(dto.devices) ? dto.devices : [];
    const readingIds = new Set(readingRows.map((reading) => reading.deviceId));
    const changed =
      readingRows.some((reading) => {
        const row = this.#rows.find((candidate) => candidate.line.id === reading.deviceId);
        return row === undefined || row.line.state !== reading.state;
      }) || this.#rows.some((row) => !readingIds.has(row.line.id));
    if (!unchanged) this.requestRender();
    if (changed) this.reloadStateOnce();
  }

  /** One `devices_state` re-read when a readings answer disagrees on state. */
  private reloadStateOnce(): void {
    this.requestStateReload();
  }

  /**
   * One `devices_state` read for the open route (issue 334): state poll and
   * contradiction re-read share the single-flight guard and the state token;
   * a superseded or disconnected answer is dropped.
   */
  private requestStateReload(): void {
    if (this.#stateReloadInFlight) return;
    this.#stateReloadInFlight = true;
    const generation = this.#generation;
    const token = ++this.#stateToken;
    devicesState().then(
      (dto) => {
        if (token === this.#stateToken) this.#stateReloadInFlight = false;
        if (token !== this.#stateToken || generation !== this.#generation) return;
        if (!this.isConnected) return;
        this.applyDto(dto);
      },
      () => {
        if (token === this.#stateToken) this.#stateReloadInFlight = false;
      }
    );
  }

  /** Select a device row for the detail panel; unknown ids and the current one are no-ops. */
  private selectDevice(id: string): void {
    if (!this.#rows.some((row) => row.line.id === id)) return;
    if (this.#selectedId === id) return;
    this.#selectedId = id;
    this.requestRender();
  }

  /** The row of the selected device, or undefined when none (or it vanished). */
  private selectedDevice(): DeviceRowDto | undefined {
    const id = this.#selectedId;
    return id === null ? undefined : this.#rows.find((row) => row.line.id === id);
  }

  /** The row of the device whose Change role sheet is open, or undefined. */
  private roleSheetDevice(): DeviceRowDto | undefined {
    const id = this.#roleSheetId;
    return id === null ? undefined : this.#rows.find((row) => row.line.id === id);
  }

  /** `Add device` — hand the routed action to the shell (opens `pair`). */
  private addDevice(): void {
    this.emit("sb-action", { name: DEVICES_ACTIONS.add, route: "pair" });
  }

  /** Open the Change role sheet for the selected device. */
  private openRoleSheet(): void {
    const device = this.selectedDevice();
    if (device === undefined) return;
    this.#roleSheetId = device.line.id;
    this.#roleDraft = device.line.role;
    this.#roleError = null;
    this.#roleBusy = false;
    this.requestRender();
  }

  /** Close the Change role sheet without saving (nothing is sent). */
  private closeRoleSheet(): void {
    if (this.#roleSheetId === null) return;
    this.#roleSheetId = null;
    this.#roleDraft = "";
    this.#roleError = null;
    this.#roleBusy = false;
    this.requestRender();
  }

  /** Pick a role in the sheet's radiogroup (the draft, not yet sent). */
  private setRoleDraft(role: string): void {
    const device = this.roleSheetDevice();
    if (device === undefined) return;
    const option = roleOptions(device.line, this.#rows).find((choice) => choice.role === role);
    // A refused option (shown disabled) never becomes the draft.
    if (option === undefined || option.disabled) return;
    if (this.#roleDraft === role) return;
    this.#roleDraft = role;
    this.#roleError = null;
    this.requestRender();
  }

  /** `Save role`: `set_device_role(deviceId, role)`, then re-read `devices_state()`. */
  private saveRole(): void {
    const device = this.roleSheetDevice();
    if (device === undefined) return;
    const role = this.#roleDraft;
    if (role === device.line.role || this.#roleBusy) return;
    const generation = this.#generation;
    this.#roleBusy = true;
    this.#roleError = null;
    this.requestRender();
    setDeviceRole(device.line.id, role).then(
      () => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#roleBusy = false;
        this.#roleSheetId = null;
        this.#roleDraft = "";
        this.requestRender();
        this.emit("sb-action", { name: DEVICES_CHANGED_ACTION });
        this.load();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#roleBusy = false;
        this.#roleError = roleRefusalText(toErrorDto(error));
        this.requestRender();
      }
    );
  }

  /** `Set as measurement source`: move the id to the front of the metric order. */
  private setSource(metric: string): void {
    const dto = this.#dto;
    const device = this.selectedDevice();
    if (dto === null || device === undefined || this.#busy) return;
    const priorities = Array.isArray(dto.priorities) ? dto.priorities : [];
    const row = priorityRow(priorities, metric);
    const current = row === undefined ? [] : row.deviceIds;
    const order = [device.line.id, ...current.filter((id) => id !== device.line.id)];
    const generation = this.#generation;
    this.#busy = true;
    this.#panelError = null;
    this.requestRender();
    setSourcePriority(metric, order).then(
      () => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.requestRender();
        this.emit("sb-action", { name: DEVICES_CHANGED_ACTION });
        this.load();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#busy = false;
        this.#panelError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  /** Open the Forget confirmation for the selected device. */
  private openForgetDialog(): void {
    const device = this.selectedDevice();
    if (device === undefined) return;
    this.#forgetId = device.line.id;
    this.#panelError = null;
    this.requestRender();
  }

  /** Close the Forget confirmation without sending anything. */
  private closeForgetDialog(): void {
    if (this.#forgetId === null) return;
    this.#forgetId = null;
    this.#forgetBusy = false;
    this.requestRender();
  }

  /** Confirm Forget: `forget_device(deviceId)` only here, then re-read. */
  private confirmForget(): void {
    const id = this.#forgetId;
    if (id === null || this.#forgetBusy) return;
    const generation = this.#generation;
    this.#forgetBusy = true;
    this.requestRender();
    forgetDevice(id).then(
      () => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#forgetBusy = false;
        this.#forgetId = null;
        if (this.#selectedId === id) this.#selectedId = null;
        this.requestRender();
        this.emit("sb-action", { name: DEVICES_CHANGED_ACTION });
        this.load();
      },
      (error: unknown) => {
        if (generation !== this.#generation || !this.isConnected) return;
        this.#forgetBusy = false;
        this.#forgetId = null;
        this.#panelError = toErrorDto(error).message;
        this.requestRender();
      }
    );
  }

  // ---- rendering ------------------------------------------------------------

  private renderWide(parts: DevicesParts): void {
    const ready = this.#dto !== null && this.#rows.length > 0;
    const empty = this.#dto !== null && this.#rows.length === 0;

    parts.layout.hidden = !ready;
    parts.empty.hidden = !empty;
    parts.errorView.hidden = this.#errorMessage === "";

    if (empty) {
      parts.empty.applyProps({
        title: t("screens.devices.empty.title"),
        body: t("screens.devices.empty.body"),
        actionLabel: ""
      });
    }
    if (this.#errorMessage !== "") {
      parts.errorView.applyProps({
        title: t("screens.devices.error.title"),
        body: this.#errorMessage,
        actionLabel: t("screens.devices.error.retry"),
        actionName: DEVICES_ACTIONS.retry
      });
    }

    let regulation = "";
    if (this.#dto !== null && this.#rows.length > 0) {
      regulation = regulationText(this.#dto);
      this.renderTable(parts, this.#dto);
    }
    parts.regulation.hidden = regulation === "";
    parts.regulation.textContent = regulation;

    // issue 553: the contention suspicion is one page-level hint above the
    // table, never repeated beside every device row (the DEV-14 connection
    // limit sentence stays on the refused device's own line).
    const contention = contentionNote(this.#rows.map((row) => row.line));
    parts.contention.hidden = contention === null;
    parts.contention.textContent = contention?.label ?? "";
    parts.contention.setAttribute("data-contention", contention?.word ?? "");

    this.renderValues(parts);

    parts.actionError.hidden = this.#panelError === null;
    parts.actionError.textContent = this.#panelError ?? "";

    this.renderPanel(parts);
    this.renderRoleSheet(parts);
    this.renderForgetDialog(parts);
  }

  private renderTable(parts: DevicesParts, dto: DevicesDto): void {
    parts.table.replaceChildren(this.createHeaderRow(), this.createRowGroup(dto));
  }

  private createHeaderRow(): HTMLDivElement {
    const row = document.createElement("div");
    // The header row is a flex div, not a table row: the shared
    // `.sb-table-band` (ui/src/lib/tableBand.css) carries the 40 px accent band.
    row.className = "sb-screen-devices__header-row sb-table-band";
    row.setAttribute("role", "row");
    for (const column of COLUMNS) {
      const cell = document.createElement("div");
      cell.className = "sb-screen-devices__header-cell";
      cell.setAttribute("role", "columnheader");
      cell.setAttribute("data-column", column.key);
      cell.textContent = t(column.labelKey);
      row.append(cell);
    }
    return row;
  }

  private createRowGroup(dto: DevicesDto): HTMLDivElement {
    const group = document.createElement("div");
    group.className = "sb-screen-devices__rows";
    group.setAttribute("role", "rowgroup");
    group.replaceChildren(...this.#rows.map((row) => this.createRow(row, dto)));
    return group;
  }

  private createRow(row: DeviceRowDto, dto: DevicesDto): HTMLDivElement {
    const line = row.line;
    const readOnly = isReadOnly(line);
    const item = document.createElement("div");
    item.className = "sb-screen-devices__row";
    item.setAttribute("role", "row");
    item.setAttribute("tabindex", "0");
    item.setAttribute("data-device-id", line.id);
    item.setAttribute("data-kind", row.kind);
    item.setAttribute("data-role", line.role);
    item.setAttribute("data-state", line.state);
    item.setAttribute("data-readonly", readOnly ? "true" : "false");
    const selected = this.#selectedId === line.id;
    item.setAttribute("data-selected", selected ? "true" : "false");
    item.setAttribute("aria-selected", selected ? "true" : "false");

    item.append(
      createCell("category", deviceKindLabel(row.kind)),
      this.createDeviceCell(row),
      this.createLiveCell(row),
      this.createConnectionCell(row, readOnly),
      this.createSignalCell(row),
      createCell("priority", priorityCellText(row, dto))
    );
    return item;
  }

  /**
   * The `Live` cell of one device row (ISSUE-238): the values this device
   * currently supplies, joined by ` · ` (`205 W · 88 rpm`, `218 W`, `142 bpm`).
   * A stale metric and a never-delivered metric both print `—` (the stale
   * span keeps `data-stale="true"`); a device that is not connected prints
   * exactly one `—` (E4). No names, no words, no target values here.
   */
  private createLiveCell(row: DeviceRowDto): HTMLDivElement {
    const cell = createCell("live");
    cell.classList.add("sb-screen-devices__live-cell");
    const readingRow = readingRowOf(this.#readings, row.line.id);
    // issue 334: the readings row carries the live DEV-05 state itself; the table
    // row may still hold the previous `devices_state` snapshot for a moment.
    const liveState = readingRow !== null ? readingRow.state : row.line.state;
    const state = liveCellState(this.#readings, row.line.id, liveState);
    cell.setAttribute("data-live", state);
    const absent = t("screens.devices.live.absent");
    const liveReadingRow = deviceIsLive(liveState) ? readingRow : null;
    if (liveReadingRow === null || liveReadingRow.readings.length === 0) {
      cell.append(this.createLiveValueSpan(null, absent));
      return cell;
    }
    liveReadingRow.readings.forEach((reading, index) => {
      if (index > 0) cell.append(document.createTextNode(t("screens.devices.live.separator")));
      const text = reading.stale
        ? absent
        : liveValueText(reading.metric, reading.value);
      cell.append(this.createLiveValueSpan(reading, text));
    });
    return cell;
  }

  private createLiveValueSpan(
    reading: DeviceMetricReadingDto | null,
    text: string
  ): HTMLSpanElement {
    const span = document.createElement("span");
    span.className = "sb-screen-devices__live-value";
    if (reading !== null) {
      span.setAttribute("data-metric", reading.metric);
      span.setAttribute("data-stale", reading.stale ? "true" : "false");
    }
    span.textContent = text;
    return span;
  }

  /** The `● STALE n s` point + word marker of one stale value (LIVE-06). */
  private createStaleMarker(ageMs: number | null, extraClass = ""): HTMLSpanElement {
    const marker = document.createElement("span");
    marker.className =
      extraClass === ""
        ? "sb-screen-devices__stale"
        : `sb-screen-devices__stale ${extraClass}`;
    const dot = document.createElement("span");
    dot.className = "sb-screen-devices__stale-dot";
    dot.setAttribute("aria-hidden", "true");
    const word = document.createElement("span");
    word.className = "sb-screen-devices__stale-word";
    word.textContent = staleMarkerText(ageMs);
    marker.append(dot, word);
    return marker;
  }

  /**
   * The `Value types` strip (ISSUE-238, E5): the five tiles in the DTO's
   * fixed order (power, cadence, heart rate, speed, target), each with its
   * value + unit, resolving device, the optional secondary power line on the
   * POWER tile (E6) and the `● STALE n s` marker when aged out (E4). The
   * strip exists only on the ready surface and only after the first readings
   * answer; the empty and error surfaces keep it hidden.
   */
  private renderValues(parts: DevicesParts): void {
    const ready = this.#dto !== null && this.#rows.length > 0;
    const readings = this.#readings;
    const visible = ready && readings !== null;
    parts.values.hidden = !visible;
    if (!visible || readings === null) {
      parts.valueGrid.replaceChildren();
      return;
    }
    parts.valueGrid.replaceChildren(
      ...VALUE_TYPES.map((valueType) => this.createValueCell(valueType, readings))
    );
  }

  private createValueCell(valueType: ValueTypeWord, readings: DeviceReadingsDto): HTMLElement {
    const entry = valueEntryOf(readings, valueType);
    const state = valueTileState(entry);
    const cell = document.createElement("div");
    cell.className = "sb-screen-devices__value-cell";
    cell.setAttribute("data-value-type", valueType);
    cell.setAttribute("data-state", state);

    const label = document.createElement("span");
    label.className = "sb-screen-devices__value-label";
    label.textContent = valueTypeLabel(valueType);

    const figure = document.createElement("span");
    figure.className = "sb-screen-devices__value-figure";
    const number = document.createElement("span");
    number.className = "sb-screen-devices__value-number";
    if (state === "live" && entry !== null) {
      number.textContent = formatMetricValue(entry.value);
      const unitText =
        valueType === "target" ? targetUnitText(entry.mode) : liveUnitText(valueType);
      if (unitText !== "") {
        const unit = document.createElement("span");
        unit.className = "sb-screen-devices__value-unit";
        unit.textContent = unitText;
        figure.append(number, unit);
      } else {
        figure.append(number);
      }
    } else {
      number.textContent = t("screens.devices.live.absent");
      figure.append(number);
    }

    const source = document.createElement("span");
    source.className = "sb-screen-devices__value-source";
    source.textContent =
      valueType === "target" ? targetSourceText(entry) : measuredSourceText(entry);

    cell.append(label, figure, source);

    if (valueType === "power" && state === "live") {
      const secondary = secondaryPowerText(readings, this.#rows);
      if (secondary !== "") {
        const line = document.createElement("span");
        line.className = "sb-screen-devices__value-secondary";
        line.textContent = secondary;
        cell.append(line);
      }
    }
    if (state === "stale" && entry !== null) {
      cell.append(this.createStaleMarker(entry.ageMs, "sb-screen-devices__value-stale"));
    }
    return cell;
  }

  private createDeviceCell(row: DeviceRowDto): HTMLDivElement {
    const cell = createCell("device");
    cell.classList.add("sb-screen-devices__device-cell");
    const name = document.createElement("span");
    name.className = "sb-screen-devices__device-name";
    name.textContent = row.line.name;
    cell.append(name);
    // The meta line is attached only when it adds information (ISSUE-234):
    // the read-only label, or the role word when it differs from the kind
    // word — never a second `Power` under a `Power` category.
    const metaText = deviceMetaText(row);
    if (metaText !== "") {
      const meta = document.createElement("span");
      meta.className = "sb-screen-devices__device-meta";
      meta.textContent = metaText;
      cell.append(meta);
    }
    return cell;
  }

  private createConnectionCell(row: DeviceRowDto, readOnly: boolean): HTMLDivElement {
    const cell = createCell("connection");
    cell.classList.add("sb-screen-devices__connection-cell");
    cell.setAttribute("data-tone", deviceTone(row.line));
    const top = document.createElement("span");
    top.className = "sb-screen-devices__connection-line";
    const dot = document.createElement("span");
    dot.className = "sb-screen-devices__connection-dot";
    dot.setAttribute("aria-hidden", "true");
    // The shared device status line: the state word plus, while the core is
    // establishing the link (`connecting`/`reconnecting`), the shared busy
    // ring (ui/src/lib/deviceStatus.ts; style-guide §20 rules 3 and 8).
    top.append(
      dot,
      createDeviceStatus({
        state: row.line.state,
        wordClass: "sb-screen-devices__connection-word"
      })
    );
    cell.append(top);
    if (readOnly) {
      const off = document.createElement("span");
      off.className = "sb-screen-devices__connection-meta";
      off.textContent = t("screens.devices.ergDisabled");
      cell.append(off);
    }
    const limit = deviceLimitNote(row.line);
    if (limit !== "") {
      const line = document.createElement("span");
      line.className = "sb-screen-devices__connection-note";
      line.textContent = limit;
      cell.append(line);
    }
    return cell;
  }

  private createSignalCell(row: DeviceRowDto): HTMLDivElement {
    const cell = createCell("signal");
    cell.classList.add("sb-screen-devices__signal-cell");
    const wrap = document.createElement("span");
    wrap.className = "sb-screen-devices__signal";
    wrap.setAttribute("data-signal", row.signal);
    const bars = document.createElement("span");
    bars.className = "sb-screen-devices__signal-bars";
    bars.setAttribute("aria-hidden", "true");
    const lit = signalBarsLit(row.signal);
    for (let index = 0; index < 3; index += 1) {
      const bar = document.createElement("span");
      bar.className = "sb-screen-devices__signal-bar";
      bar.setAttribute("data-lit", index < lit ? "true" : "false");
      bars.append(bar);
    }
    const word = document.createElement("span");
    word.className = "sb-screen-devices__signal-word";
    word.textContent = signalWordLabel(row.signal);
    wrap.append(bars, word);
    cell.append(wrap);
    return cell;
  }

  private renderPanel(parts: DevicesParts): void {
    const device = this.selectedDevice();
    if (device === undefined) {
      this.#selectedId = null;
      parts.layout.setAttribute("data-detail", "false");
      parts.panel.hidden = true;
      parts.panel.replaceChildren();
      return;
    }
    const dto = this.#dto as DevicesDto;
    parts.layout.setAttribute("data-detail", "true");
    parts.panel.hidden = false;
    parts.panel.setAttribute("aria-label", t("screens.devices.panel.label"));

    const head = document.createElement("header");
    head.className = "sb-screen-devices__panel-head";
    const title = document.createElement("h2");
    title.className = "sb-screen-devices__panel-title";
    title.textContent = device.line.name;
    const meta = document.createElement("p");
    meta.className = "sb-screen-devices__panel-meta";
    meta.textContent = devicePanelMetaText(device);
    head.append(title, meta);

    // Trainer panel byte-identical; a sensor (`kind !== "trainer"`) carries
    // its own `SENSOR` block instead of the FTMS characteristics, the ERG
    // state and the recording line (HR-Tracker, ISSUE-236).
    const sections: HTMLElement[] = [head];
    // The `LIVE` block (ISSUE-238) sits directly under the panel head: the
    // same values as the row's Live cell, with words, for a connected device
    // with at least one metric to report.
    const live = this.createLiveSection(device);
    if (live !== null) sections.push(live);
    if (device.kind === "trainer") {
      sections.push(this.createCharacteristicSection(device.line), this.createErgSection(device));
    } else {
      sections.push(this.createSensorSection(device));
    }
    sections.push(this.createPrioritySection(device, dto), this.createPanelFooter());
    parts.panel.replaceChildren(...sections);
  }

  /**
   * The `LIVE` block of the detail panel (ISSUE-238): one row per metric the
   * device supplies — label, value with unit or `—`, and the `● STALE n s`
   * marker when the value aged out. Only for a connected device (`ready` /
   * `degraded`) whose readings row carries at least one metric (E7).
   */
  private createLiveSection(row: DeviceRowDto): HTMLElement | null {
    const readingRow = readingRowOf(this.#readings, row.line.id);
    const liveState = readingRow !== null ? readingRow.state : row.line.state;
    if (!deviceIsLive(liveState)) return null;
    if (readingRow === null || readingRow.readings.length === 0) return null;
    const section = document.createElement("section");
    section.className = "sb-screen-devices__live";
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.applyProps({ label: t("screens.devices.panel.live") });
    const list = document.createElement("ul");
    list.className = "sb-screen-devices__live-list";
    const absent = t("screens.devices.live.absent");
    for (const reading of readingRow.readings) {
      const item = document.createElement("li");
      item.className = "sb-screen-devices__live-row";
      item.setAttribute("data-metric", reading.metric);
      const name = document.createElement("span");
      name.className = "sb-screen-devices__live-label";
      name.textContent = roleLabel(reading.metric);
      const figure = document.createElement("span");
      figure.className = "sb-screen-devices__live-figure";
      const value = document.createElement("span");
      value.className = "sb-screen-devices__live-reading";
      value.setAttribute(
        "data-absent",
        reading.stale || reading.value === null ? "true" : "false"
      );
      value.textContent = reading.stale
        ? absent
        : liveValueText(reading.metric, reading.value);
      figure.append(value);
      if (reading.stale) {
        figure.append(this.createStaleMarker(reading.ageMs, "sb-screen-devices__live-stale"));
      }
      item.append(name, figure);
      list.append(item);
    }
    section.append(label, list);
    return section;
  }

  /** The `SENSOR` block of a strap or meter: measurement, body location, battery. */
  private createSensorSection(row: DeviceRowDto): HTMLElement {
    const section = document.createElement("section");
    section.className = "sb-screen-devices__sensor";
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.applyProps({ label: t("screens.devices.panel.sensor.label") });
    const list = document.createElement("ul");
    list.className = "sb-screen-devices__sensor-list";
    for (const fact of sensorFacts(row)) {
      const item = document.createElement("li");
      item.className = "sb-screen-devices__sensor-row";
      item.setAttribute("data-fact", fact.key);
      const name = document.createElement("span");
      name.className = "sb-screen-devices__sensor-label";
      name.textContent = t(fact.labelKey);
      const value = document.createElement("span");
      value.className = "sb-screen-devices__sensor-value";
      value.textContent = fact.value;
      item.append(name, value);
      list.append(item);
    }
    section.append(label, list);
    return section;
  }

  private createCharacteristicSection(line: DeviceLineDto): HTMLElement {
    const section = document.createElement("section");
    section.className = "sb-screen-devices__characteristics";
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.applyProps({ label: t("screens.devices.panel.characteristics") });
    const list = document.createElement("ul");
    list.className = "sb-screen-devices__characteristic-list";
    for (const entry of characteristicVerdicts(line)) {
      const item = document.createElement("li");
      item.className = "sb-screen-devices__characteristic";
      item.setAttribute("data-characteristic", entry.word);
      item.setAttribute("data-verdict", entry.verdict);
      const name = document.createElement("span");
      name.className = "sb-screen-devices__characteristic-name";
      name.textContent = t(entry.labelKey);
      const verdict = document.createElement("span");
      verdict.className = "sb-screen-devices__characteristic-verdict";
      verdict.textContent = t(
        entry.verdict === "missing"
          ? "screens.devices.panel.verdict.missing"
          : "screens.devices.panel.verdict.present"
      );
      item.append(name, verdict);
      list.append(item);
    }
    section.append(label, list);
    return section;
  }

  private createErgSection(row: DeviceRowDto): HTMLElement {
    const line = row.line;
    const section = document.createElement("section");
    section.className = "sb-screen-devices__erg";
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.applyProps({ label: t("screens.devices.panel.erg") });

    const state = document.createElement("p");
    state.className = "sb-screen-devices__erg-state";
    const reason = document.createElement("p");
    reason.className = "sb-screen-devices__erg-reason";
    const body = document.createElement("p");
    body.className = "sb-screen-devices__erg-body";

    if (isReadOnly(line)) {
      section.setAttribute("data-state", "disabled");
      state.textContent = t("screens.devices.panel.ergState.disabled");
      reason.textContent = line.readOnlyReason as string;
      reason.hidden = false;
      body.textContent = t("screens.devices.panel.ergBody");
      body.hidden = false;
    } else if (line.control) {
      section.setAttribute("data-state", "enabled");
      state.textContent = t("screens.devices.panel.ergState.enabled");
      reason.hidden = true;
      body.hidden = true;
    } else {
      section.setAttribute("data-state", "unavailable");
      state.textContent = t("common.notAvailable");
      reason.hidden = true;
      body.hidden = true;
    }

    const recordingLabel = document.createElement("sb-section-label") as SectionLabel;
    recordingLabel.applyProps({ label: t("screens.devices.panel.recording") });
    const recording = document.createElement("p");
    recording.className = "sb-screen-devices__recording";
    recording.textContent = recordingText(line);

    section.append(label, state, reason, body, recordingLabel, recording);
    return section;
  }

  private createPrioritySection(row: DeviceRowDto, dto: DevicesDto): HTMLElement {
    const section = document.createElement("section");
    section.className = "sb-screen-devices__priority-section";
    const label = document.createElement("sb-section-label") as SectionLabel;
    label.applyProps({ label: t("screens.devices.panel.sourcePriority") });
    section.append(label);

    const priorities = Array.isArray(dto.priorities) ? dto.priorities : [];
    const devices = this.#rows;
    for (const metric of deviceMetrics(row.line, priorities)) {
      const item = document.createElement("div");
      item.className = "sb-screen-devices__priority-item";
      item.setAttribute("data-metric", metric);

      const name = document.createElement("span");
      name.className = "sb-screen-devices__priority-name";
      name.textContent = roleLabel(metric);

      const orderRow = priorityRow(priorities, metric);
      const ids = orderRow === undefined ? [] : orderRow.deviceIds;
      const order = document.createElement("span");
      order.className = "sb-screen-devices__priority-order";
      order.textContent = priorityOrderText(ids, devices);

      const button = document.createElement("sb-button-secondary") as ButtonSecondary;
      button.classList.add("sb-screen-devices__set-source");
      button.applyProps({
        label: t("screens.devices.panel.setAsSource"),
        action: DEVICES_ACTIONS.setSource,
        disabled: this.#busy || ids[0] === row.line.id
      });
      button.setAttribute("data-metric", metric);

      item.append(name, order, button);
      section.append(item);
    }
    return section;
  }

  private createPanelFooter(): HTMLElement {
    const footer = document.createElement("footer");
    footer.className = "sb-screen-devices__panel-footer";
    const change = document.createElement("sb-button-secondary") as ButtonSecondary;
    change.classList.add("sb-screen-devices__change-role");
    change.applyProps({
      label: t("screens.devices.panel.changeRole"),
      action: DEVICES_ACTIONS.changeRole
    });
    const forget = document.createElement("sb-button-secondary") as ButtonSecondary;
    forget.classList.add("sb-screen-devices__forget");
    forget.applyProps({
      label: t("screens.devices.panel.forget"),
      action: DEVICES_ACTIONS.forget
    });
    footer.append(change, forget);
    return footer;
  }

  private renderRoleSheet(parts: DevicesParts): void {
    const device = this.roleSheetDevice();
    if (device === undefined) {
      this.#roleSheetId = null;
      this.#roleDraft = "";
      this.#roleError = null;
      return;
    }
    parts.roleForm.applyProps({
      title: t("screens.devices.roleSheet.title"),
      body:
        `${device.line.name}${t("screens.devices.roleSheet.separator")}` +
        `${t("screens.devices.roleSheet.currently")} ${roleLabel(device.line.role)}`,
      closable: true,
      closeName: DEVICES_ACTIONS.cancelRole,
      primaryLabel: t("screens.devices.roleSheet.save"),
      primaryName: DEVICES_ACTIONS.saveRole,
      primaryDisabled: this.#roleBusy || this.#roleDraft === device.line.role,
      secondaryLabel: t("screens.devices.roleSheet.cancel"),
      secondaryName: DEVICES_ACTIONS.cancelRole
    });

    const options = roleOptions(device.line, this.#rows);
    const caption = roleCaption(device.line, this.#rows);
    // The signature carries the disabled set and the caption (the holder's
    // name) so a re-read with a changed holder rebuilds the rows.
    const signature = `${device.line.id}|${options
      .map((choice) => `${choice.role}:${choice.disabled ? "refused" : "open"}`)
      .join(",")}|${caption}`;
    if (parts.roleGroup.getAttribute("data-signature") !== signature) {
      parts.roleGroup.setAttribute("data-signature", signature);
      parts.roleGroup.replaceChildren(
        ...options.map((choice) => {
          const option = document.createElement("button");
          option.type = "button";
          option.className = "sb-screen-devices__role-option";
          option.setAttribute("role", "radio");
          option.setAttribute("data-role", choice.role);
          if (choice.disabled) {
            option.setAttribute("disabled", "");
            option.setAttribute("aria-disabled", "true");
          }
          const radio = document.createElement("span");
          radio.className = "sb-screen-devices__role-radio";
          radio.setAttribute("aria-hidden", "true");
          const label = document.createElement("span");
          label.className = "sb-screen-devices__role-label";
          label.textContent = roleLabel(choice.role);
          option.append(radio, label);
          return option;
        })
      );
    }
    // Paint the selection in place: replacing the pressed option under the
    // pointer would detach the click target mid-dispatch (the dialog shell
    // would read it as a scrim click).
    for (const option of [...parts.roleGroup.children]) {
      const selected = option.getAttribute("data-role") === this.#roleDraft;
      option.setAttribute("aria-checked", selected ? "true" : "false");
      option.setAttribute("data-selected", selected ? "true" : "false");
    }

    parts.roleCaption.hidden = caption === "";
    parts.roleCaption.textContent = caption;
    if (caption === "") parts.roleGroup.removeAttribute("aria-describedby");
    else parts.roleGroup.setAttribute("aria-describedby", parts.roleCaption.id);

    parts.roleError.hidden = this.#roleError === null;
    parts.roleError.textContent = this.#roleError ?? "";
  }

  private renderForgetDialog(parts: DevicesParts): void {
    const id = this.#forgetId;
    if (id === null) return;
    const device = this.#rows.find((row) => row.line.id === id);
    const name = device === undefined ? id : device.line.name;
    parts.forgetDialog.applyProps({
      title: t("screens.devices.forgetDialog.title"),
      body: `${name} ${t("screens.devices.forgetDialog.bodySuffix")}`,
      primaryLabel: t("screens.devices.forgetDialog.primary"),
      primaryName: DEVICES_ACTIONS.confirmForget,
      secondaryLabel: t("screens.devices.forgetDialog.cancel"),
      secondaryName: DEVICES_ACTIONS.cancelForget
    });
  }

  /** Attach the wide body, plus the open dialogs. */
  private compose(parts: DevicesParts): void {
    const role = this.#roleSheetId !== null;
    const forget = this.#forgetId !== null;
    const arrangement = `wide:${role ? "r" : ""}${forget ? "f" : ""}`;
    if (arrangement === this.#arrangement) return;
    this.#arrangement = arrangement;
    const children: HTMLElement[] = [parts.body];
    if (role) children.push(parts.roleShell);
    if (forget) children.push(parts.forgetShell);
    this.replaceChildren(...children);
  }

  private ensureParts(): DevicesParts {
    if (this.#parts !== null) return this.#parts;

    const body = document.createElement("div");
    body.className = "sb-screen-devices__body";

    const regulation = document.createElement("p");
    regulation.className = "sb-screen-devices__regulation";
    regulation.hidden = true;

    // issue 553: one page-level contention hint above the table (hidden until
    // a device line carries a contention word).
    const contention = document.createElement("p");
    contention.className = "sb-screen-devices__contention-note";
    contention.hidden = true;

    // The `Value types` strip (ISSUE-238): SectionLabel over the five-tile
    // grid, between the regulation sentence and the table/panel layout.
    const values = document.createElement("section");
    values.className = "sb-screen-devices__values";
    values.hidden = true;
    const valuesLabel = document.createElement("sb-section-label") as SectionLabel;
    valuesLabel.applyProps({ label: t("screens.devices.values.label") });
    const valueGrid = document.createElement("div");
    valueGrid.className = "sb-screen-devices__value-grid";
    values.append(valuesLabel, valueGrid);

    const actionError = document.createElement("p");
    actionError.className = "sb-screen-devices__action-error";
    actionError.setAttribute("role", "alert");
    actionError.hidden = true;

    const layout = document.createElement("div");
    layout.className = "sb-screen-devices__layout";
    layout.setAttribute("data-detail", "false");
    layout.hidden = true;

    const table = document.createElement("div");
    table.className = "sb-screen-devices__table";
    table.setAttribute("role", "table");
    table.setAttribute("aria-label", t("screens.devices.tableLabel"));
    table.addEventListener("click", this.onTableClick);
    table.addEventListener("keydown", this.onTableKeydown);

    const panel = document.createElement("aside");
    panel.className = "sb-screen-devices__panel";
    panel.hidden = true;

    layout.append(table, panel);

    const empty = document.createElement("sb-empty-state") as EmptyState;
    empty.classList.add("sb-screen-devices__empty");
    empty.hidden = true;

    const errorView = document.createElement("sb-empty-state") as EmptyState;
    errorView.classList.add("sb-screen-devices__error");
    errorView.hidden = true;

    body.append(regulation, contention, values, actionError, layout, empty, errorView);

    // The `sheet / Change role — laptop`: DialogShell + DialogForm, the role
    // radiogroup in the form's body slot.
    const roleShell = document.createElement("sb-dialog-shell") as DialogShell;
    roleShell.classList.add("sb-screen-devices__role-shell");
    roleShell.applyProps({ dismissName: DEVICES_ACTIONS.cancelRole });
    const roleForm = document.createElement("sb-dialog-form") as DialogForm;
    roleForm.classList.add("sb-screen-devices__role-sheet");
    roleShell.cardSlot.append(roleForm);

    const roleLabelNode = document.createElement("sb-section-label") as SectionLabel;
    roleLabelNode.applyProps({ label: t("screens.devices.roleSheet.roleLabel") });
    const roleGroup = document.createElement("div");
    roleGroup.className = "sb-screen-devices__role-group";
    roleGroup.setAttribute("role", "radiogroup");
    roleGroup.setAttribute("aria-label", t("screens.devices.roleSheet.roleLabel"));
    roleGroup.addEventListener("click", this.onRoleGroupClick);
    const roleCaption = document.createElement("p");
    roleCaption.id = "sb-screen-devices-role-caption";
    roleCaption.className = "sb-screen-devices__role-caption";
    roleCaption.hidden = true;
    const roleError = document.createElement("p");
    roleError.className = "sb-screen-devices__sheet-error";
    roleError.setAttribute("role", "alert");
    roleError.hidden = true;
    roleForm.bodySlot.append(roleLabelNode, roleGroup, roleCaption, roleError);

    // The `dialog / Forget device — laptop`: DialogShell + DialogDanger,
    // attached only while open.
    const forgetShell = document.createElement("sb-dialog-shell") as DialogShell;
    forgetShell.classList.add("sb-screen-devices__forget-shell");
    forgetShell.applyProps({ dismissName: DEVICES_ACTIONS.cancelForget });
    const forgetDialog = document.createElement("sb-dialog-danger") as DialogDanger;
    forgetDialog.classList.add("sb-screen-devices__forget-dialog");
    forgetShell.cardSlot.append(forgetDialog);

    this.#parts = {
      body,
      regulation,
      contention,
      values,
      valueGrid,
      actionError,
      layout,
      table,
      panel,
      empty,
      errorView,
      roleShell,
      roleForm,
      roleGroup,
      roleCaption,
      roleError,
      forgetShell,
      forgetDialog
    };
    return this.#parts;
  }

  // ---- events --------------------------------------------------------------

  private readonly onTableClick = (event: Event): void => {
    const row = (event.target as Element).closest("[data-device-id]");
    if (row === null) return;
    this.selectDevice(row.getAttribute("data-device-id") as string);
  };

  private readonly onTableKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Enter" && event.key !== " ") return;
    const row = (event.target as Element).closest("[data-device-id]");
    if (row === null) return;
    event.preventDefault();
    this.selectDevice(row.getAttribute("data-device-id") as string);
  };

  private readonly onRoleGroupClick = (event: Event): void => {
    // The options sit inside the dialog card; the shell's scrim listener must
    // never answer a press on one (stop before the click reaches it).
    event.stopPropagation();
    const option = (event.target as Element).closest("[data-role]");
    if (option === null) return;
    this.setRoleDraft(option.getAttribute("data-role") as string);
  };

  private readonly onAction = (event: Event): void => {
    const detail = (event as CustomEvent<unknown>).detail;
    if (typeof detail !== "object" || detail === null) return;
    // Our own routed re-emit (`addDevice` carries route pair) bubbles back to
    // the host; the shell-forwarded footer `addDevice` arrives on this element
    // without a route and is answered like a child component's action.
    if (event.target === this && "route" in detail) return;
    const name = (detail as { name?: unknown }).name;

    switch (name) {
      case DEVICES_ACTIONS.add:
        this.addDevice();
        break;
      case DEVICES_ACTIONS.retry:
        this.load();
        break;
      case DEVICES_ACTIONS.changeRole:
        this.openRoleSheet();
        break;
      case DEVICES_ACTIONS.saveRole:
        this.saveRole();
        break;
      case DEVICES_ACTIONS.cancelRole:
        this.closeRoleSheet();
        break;
      case DEVICES_ACTIONS.forget:
        this.openForgetDialog();
        break;
      case DEVICES_ACTIONS.confirmForget:
        this.confirmForget();
        break;
      case DEVICES_ACTIONS.cancelForget:
        this.closeForgetDialog();
        break;
      case DEVICES_ACTIONS.setSource: {
        const metric = (event.target as Element).getAttribute("data-metric");
        if (metric !== null) this.setSource(metric);
        break;
      }
      default:
        // `back` and unknown actions: the shell's route table answers back.
        break;
    }
  };

  private readonly onKeydown = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    if (this.#forgetId !== null) {
      event.preventDefault();
      this.closeForgetDialog();
      return;
    }
    if (this.#roleSheetId !== null) {
      event.preventDefault();
      this.closeRoleSheet();
    }
  };
}

if (!customElements.get("sb-screen-devices")) {
  customElements.define("sb-screen-devices", ScreenDevices);
}

// ---- screen module (the shell's screen registry entry) ---------------------

let active: ScreenDevices | null = null;

/** Render the Devices route into the shell's screen host and read `devices_state()`. */
export function mount(root: HTMLElement, ctx: ScreenContext): void {
  const screen = document.createElement("sb-screen-devices") as ScreenDevices;
  screen.className = "sb-screen sb-screen-devices";
  screen.setAttribute("data-route", ctx.route);
  screen.setHeader = ctx.setHeader ?? null;
  screen.setFooter = ctx.setFooterAction ?? null;
  active = screen;
  root.replaceChildren(screen);
  screen.begin();
}

/** The Devices surface is fully DTO-driven through its own reads; no poll DTO. */
export function update(_dto: unknown): void {
  // No DTO-backed state beyond the screen's own wrapper answers.
}

/** Remove everything mount created; a late answer is ignored. */
export function unmount(): void {
  if (active === null) return;
  active.setHeader = null;
  active.setFooter?.("", "", false);
  active.setFooter = null;
  active.remove();
  active = null;
}
