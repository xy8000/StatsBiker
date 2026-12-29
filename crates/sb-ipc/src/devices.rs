//! Devices and pairing contract (RC-08: DEV-01, DEV-02, DEV-04, DEV-05)

use crate::{CapabilitiesDto, DeviceLineDto, device_entry_line};
use serde::Serialize;
use ts_rs::TS;

/// One device the scan found, as the Pair surface lists it (RC-08, UI-33;
/// `scan_devices { timeoutMs }` answers [`ScanResultDto`]).
///
/// `kind` is the discovery kind word (`trainer`, `heartRate`, `cyclingPower`,
/// `speedCadence`); `controllable` says the device advertises FTMS control
/// (a trainer; Control Point is settled at connect, DEV-01); `paired` says the
/// device is already in the registry or remembered, so the row reads as paired
/// rather than offering `Pair` (DEV-02, DEV-11).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DiscoveredDeviceDto {
    /// The device id the operator's `pair_device { deviceId }` and
    /// `forget_device { deviceId }` take (UI-33's nearby list row).
    pub id: String,
    /// The advertised name the nearby list shows (UI-33).
    pub name: String,
    /// The discovery kind word: `trainer`, `heartRate`, `cyclingPower` or
    /// `speedCadence`. UI-33 labels the row with it.
    pub kind: &'static str,
    /// Whether the device advertises control (FTMS); a sensor is never
    /// controllable (UI-33's `Pair as control` / sensor distinction).
    pub controllable: bool,
    /// Whether the device is already paired (registry or remembered); UI-33
    /// renders it as paired and offers no second pair (DEV-02, DEV-11).
    pub paired: bool,
    /// Whether the paired device is connected right now (HR-Tracker,
    /// B2): the registry entry is in `ready` or `degraded`. A remembered strap
    /// that is asleep reads `paired: true, ready: false`, and the Pair surface
    /// offers `Connect` instead of an inert `Paired`.
    pub ready: bool,
}

/// The answer of `scan_devices { timeoutMs }` (RC-08, A-BLE-5): the devices
/// the manual scan found, in scan order. A scan that finds nothing answers an
/// empty list, not an error (BE-48). The scan connects nothing (D-BLE-4).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ScanResultDto {
    /// The discovered devices, one [`DiscoveredDeviceDto`] each (UI-33's
    /// nearby list; empty is its `nothing found` state).
    pub devices: Vec<DiscoveredDeviceDto>,
}

/// The standard-GATT facts a sensor reported at connect (HR-Tracker):
/// Battery Level (`0x180F` / `0x2A19`) and Body Sensor Location (`0x2A38`).
/// Both fields are nullable because not every model exposes them — the sensor
/// detail panel renders `Not reported` for a `null`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SensorFactsDto {
    /// Battery level in percent (`0…=100`), or `null` when the sensor does not
    /// report it (HR-Tracker).
    pub battery_percent: Option<u8>,
    /// Where the sensor is worn: `other`, `chest`, `wrist`, `finger`, `hand`,
    /// `earLobe`, `foot`, or `null` when not reported or unknown.
    pub body_location: Option<&'static str>,
}

/// One row of the Devices surface table (RC-08, A-BLE-4, UI-34's `L08
/// Devices` and `DSN-01 · Devices — roles and states`).
///
/// A new row type, **not** a widened [`DeviceLineDto`]: the line keeps the
/// contract Home, the pre-ride check and the session snapshot read, so their
/// fixtures do not move. `kind` is the discovery kind word of the device and
/// `signal` is the link signal word (`good`, `fair`, `poor`, `unknown`) the
/// SIGNAL column renders as bars, never as a score number (A-BLE-3). `sensor`
/// carries the standard-GATT facts of a sensor (`null` for a trainer) for the
/// sensor detail panel (HR-Tracker).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceRowDto {
    /// The device's line: id, name, role, state and the capability flags the
    /// row's role and state cells read (UI-34).
    pub line: DeviceLineDto,
    /// The discovery kind word: `trainer`, `heartRate`, `cyclingPower` or
    /// `speedCadence` (UI-34's device-kind label).
    pub kind: &'static str,
    /// The link signal word from the device's RSSI: `good`, `fair`, `poor` or
    /// `unknown` without a reading (UI-34's SIGNAL column, three bars at most,
    /// never a dBm number).
    pub signal: &'static str,
    /// The sensor facts at connect for a sensor kind (`Some` with possible
    /// `null` fields), `null` for a trainer (HR-Tracker).
    pub sensor: Option<SensorFactsDto>,
}

/// One metric's ordered source priority (RC-08, DEV-04, UI-34's priority
/// sheet). `metric` is the word `power`, `cadence`, `heartRate` or `speed`
/// (the same four the session and settings use); `deviceIds` is the ordered
/// list of device ids the athlete put for that metric, first ready source
/// winning. An id the registry does not know stays listed (BE-50).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct MetricPriorityDto {
    /// The metric word: `power`, `cadence`, `heartRate` or `speed`.
    pub metric: &'static str,
    /// The ordered device ids for this metric, highest priority first
    /// (UI-34 renders one priority row per id; empty means no preference).
    pub device_ids: Vec<String>,
}

/// The source that actually supplies one metric right now (RC-08, DEV-04,
/// UI-34's resolved-source line). `deviceId` and `deviceName` are `null`
/// where no ready device supplies the metric — the §8.6 `3 + 1` case, an
/// answer not an error.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ResolvedSourceDto {
    /// The metric word: `power`, `cadence`, `heartRate` or `speed`.
    pub metric: &'static str,
    /// The id of the device the resolver picked for this metric, or `null`
    /// when nothing ready supplies it (UI-34's resolved line and UI-33's
    /// 3 + 1 hint).
    pub device_id: Option<String>,
    /// The picked device's name as the registry knows it, or `null` together
    /// with `deviceId` (UI-34 prints the name, never an adapter handle).
    pub device_name: Option<String>,
}

/// The answer of `pair_device { deviceId }`, `forget_device { deviceId }` and
/// `devices_state {}` (RC-08, A-BLE-5, UI-34's `L08 Devices`): one rebuilt
/// read of the whole device surface, so the screen re-renders from the core's
/// answer and keeps no device state of its own.
///
/// `priorities` always carries the four metric rows in the fixed order
/// `power`, `cadence`, `heartRate`, `speed`; `resolved` always carries the
/// four metrics in the same order, `deviceId: null` where nothing ready
/// supplies the metric.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DevicesDto {
    /// What this client can do, read from the runtime probe per call (PLT-12)
    /// — UI-34's capability row and UI-33's capability statement.
    pub capabilities: CapabilitiesDto,
    /// One [`DeviceRowDto`] per device in the registry (UI-34's table; empty
    /// on a fresh shell).
    pub devices: Vec<DeviceRowDto>,
    /// The four metric priority rows in the fixed order `power`, `cadence`,
    /// `heartRate`, `speed` (UI-34's priority sheet and resolved line).
    pub priorities: Vec<MetricPriorityDto>,
    /// The four resolved source rows in the fixed order `power`, `cadence`,
    /// `heartRate`, `speed`, `deviceId: null` / `deviceName: null` where
    /// nothing ready supplies the metric (UI-34's resolved row, UI-33's
    /// 3 + 1 hint).
    pub resolved: Vec<ResolvedSourceDto>,
}

// --- Device pairing mappings (BE-48: DEV-01, DEV-02, DEV-05, DEV-11) -------

/// Fill one [`DiscoveredDeviceDto`] from a scan's discovery record (BE-48).
/// The words are the contract's own: `kind` is the discovery kind word, the
/// flags are the scan's answer and the registry/remembered paired state.
pub fn discovered_device_dto(device: &sb_app::DiscoveredDevice) -> DiscoveredDeviceDto {
    DiscoveredDeviceDto {
        id: device.id.as_str().to_owned(),
        name: device.name.clone(),
        kind: device.kind.word(),
        controllable: device.controllable,
        paired: device.paired,
        ready: device.ready,
    }
}

/// The answer of `scan_devices { timeoutMs }` (BE-48, RC-08): the scan order
/// kept; a scan that found nothing is an empty list, never an error.
pub fn scan_result_dto(devices: &[sb_app::DiscoveredDevice]) -> ScanResultDto {
    ScanResultDto {
        devices: devices.iter().map(discovered_device_dto).collect(),
    }
}

/// Map the port's sensor facts onto the wire type (HR-Tracker). Both
/// fields stay nullable: a fact the strap did not report is `null`.
pub fn sensor_facts_dto(facts: sb_app::SensorFacts) -> SensorFactsDto {
    SensorFactsDto {
        battery_percent: facts.battery_percent,
        body_location: facts.body_location.map(sb_app::BodyLocation::word),
    }
}

/// The shared `DevicesDto` mapper (BE-48, BE-50, RC-08): the `sb-app`
/// [`sb_app::DevicesState`] read (one entry per registry entry with its kind
/// word and signal word from `sb_domain::signal_word`, never a dBm number; the
/// four priority rows in the fixed metric order `power`, `cadence`,
/// `heartRate`, `speed`; the four resolved-source rows in the same order with
/// `deviceId`/`deviceName` null where nothing ready supplies the metric; and
/// the host capability probe's answer read per call) projected onto the wire.
/// The platform word is the shell's `std::env::consts::OS`.
pub fn devices_dto(state: &sb_app::DevicesState, platform: &str) -> DevicesDto {
    DevicesDto {
        capabilities: CapabilitiesDto {
            ble: state.capabilities.ble,
            ant: state.capabilities.ant,
            platform: platform.to_owned(),
        },
        devices: state
            .devices
            .iter()
            .map(|entry| DeviceRowDto {
                line: device_entry_line(entry),
                kind: entry.kind.word(),
                signal: sb_domain::signal_word(entry.rssi).word(),
                sensor: match entry.kind {
                    sb_app::DeviceKind::Trainer => None,
                    _ => Some(sensor_facts_dto(entry.capabilities.sensor)),
                },
            })
            .collect(),
        priorities: state
            .priorities
            .iter()
            .map(|row| MetricPriorityDto {
                metric: row.metric.word(),
                device_ids: row
                    .device_ids
                    .iter()
                    .map(|id| id.as_str().to_owned())
                    .collect(),
            })
            .collect(),
        resolved: state
            .resolved
            .iter()
            .map(|row| ResolvedSourceDto {
                metric: row.metric.word(),
                device_id: row.device_id.as_ref().map(|id| id.as_str().to_owned()),
                device_name: row.device_name.clone(),
            })
            .collect(),
    }
}

// --- Device readings contract (E1–E6) ---------------------------------------
