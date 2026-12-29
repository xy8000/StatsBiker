//! Device readings contract (E1–E6)

use crate::device_state_name;
use serde::Serialize;
use ts_rs::TS;

/// One metric's last reading of a device row (`DeviceReadingRowDto.readings`,
/// §3 of the device overview): the newest value this device delivered for the metric, its
/// age on the monotonic clock and whether the age reached the staleness
/// threshold (LIVE-06). `value: null` / `ageMs: null` / `stale: false` when
/// the device has not delivered the metric yet — never a zero.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceMetricReadingDto {
    /// The metric word: `power`, `cadence`, `heartRate` or `speed`.
    pub metric: &'static str,
    /// The newest value observed for this device and metric, or `null` when
    /// none arrived yet.
    pub value: Option<u16>,
    /// Age of that observation in milliseconds against the monotonic clock,
    /// `null` without a value.
    pub age_ms: Option<i64>,
    /// The age reached the staleness threshold (2 000 ms, LIVE-06): the screen
    /// shows `—` and `STALE <age>` instead of the frozen number.
    pub stale: bool,
}

/// One device row of the device overview's live read (§3): the
/// registry entry in registration order with its DEV-05 state and the
/// readings of exactly the metrics its capabilities name — a metric the device
/// does not advertise carries no reading row.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceReadingRowDto {
    /// The device the row belongs to (the registry's `DeviceId`).
    pub device_id: String,
    /// The DEV-05 state word (`idle`, `scanning`, `connecting`, `ready`,
    /// `degraded`, `reconnecting`, `lost`, `closed`): the same vocabulary as
    /// `DeviceLineDto.state`, so a mismatch with the rendered table is
    /// detectable.
    pub state: &'static str,
    /// One reading per metric the device supplies, in the fixed order power,
    /// cadence, heart rate, speed.
    pub readings: Vec<DeviceMetricReadingDto>,
}

/// One value-type cell of the device overview (E5, E6): the value
/// of one of the five value types, the device that resolves it and — for the
/// four measured types — the age and staleness of its last observation.
///
/// `valueType` is `power`, `cadence`, `heartRate`, `speed` or `target`. `mode`
/// is set for the target only (`erg` or `sim`) and `null` for the measured
/// types. A type without a source is `value: null`, `deviceId: null`,
/// `deviceName: null`, `ageMs: null`, `stale: false`; a stale type keeps its
/// last value and age so the screen can say `—` and `STALE <age>` (E4).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct ValueReadingDto {
    /// The value-type word: `power`, `cadence`, `heartRate`, `speed` or
    /// `target` (always these five, in this order, target last).
    pub value_type: &'static str,
    /// The value: watts, rpm, bpm and km/h for the measured types, watts
    /// (ERG) or the SIM gear `0..=9` (SIM) for the target; `null` when absent.
    pub value: Option<u16>,
    /// The device the value type resolves to: the resolved source of the
    /// metric, the control device for the target; `null` when nothing
    /// supplies the type.
    pub device_id: Option<String>,
    /// The resolving device's name as the registry knows it, or `null`
    /// together with `deviceId`.
    pub device_name: Option<String>,
    /// Age of the last observation in milliseconds (measured types only);
    /// `null` for the target and for a type without a value.
    pub age_ms: Option<i64>,
    /// The age reached the staleness threshold (LIVE-06); `false` for the
    /// target and for a type without a value.
    pub stale: bool,
    /// `erg` (the written ERG target in watts) or `sim` (the SIM gear `0..=9`)
    /// for the target; `null` for the four measured types and without a ride.
    pub mode: Option<&'static str>,
}

/// The answer of `device_readings {}` (E1–E6): one rebuilt read of
/// the device surface's live values, so the Device overview polls **one**
/// command while its route is open.
///
/// It is not `devices_state`: the drain it performs is destructive (it consumes
/// the port's pending samples), so `devices_state` stays the pure structural
/// read and this read serves the live numbers. `devices` carries one row per
/// registry entry with the values that device delivers; `values` always
/// carries the five value types in the fixed order power, cadence, heart
/// rate, speed, target; `ergRegulatesOn` is the `<device>:power` key of the
/// control device the ERG loop regulates on (DEV-04), the same spelling as
/// `LiveReadoutDto.ergRegulatesOn`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct DeviceReadingsDto {
    /// One row per device in the registry, in registration order; empty when
    /// no device is registered.
    pub devices: Vec<DeviceReadingRowDto>,
    /// The five value types in the fixed order power, cadence, heart rate,
    /// speed, target.
    pub values: Vec<ValueReadingDto>,
    /// The device whose own power the ERG loop regulates on, as
    /// `<device>:power` (DEV-04): the control device while it is ready and
    /// measures power; `null` otherwise. With no Power Match the resolved
    /// power source may differ — the screen states this one beside it.
    pub erg_regulates_on: Option<String>,
}

/// Map the `sb-app` readings read (§4.3 of the device-readings specification)
/// onto the wire:
/// [`sb_app::DeviceReadings`] one-to-one — one row per device with its metric
/// words, the five value types in their fixed order and the ERG-regulates key
/// as `<device>:power`.
pub fn device_readings_dto(readings: &sb_app::DeviceReadings) -> DeviceReadingsDto {
    DeviceReadingsDto {
        devices: readings
            .devices
            .iter()
            .map(|row| DeviceReadingRowDto {
                device_id: row.device_id.as_str().to_owned(),
                state: device_state_name(row.state),
                readings: row
                    .readings
                    .iter()
                    .map(|reading| DeviceMetricReadingDto {
                        metric: reading.metric.word(),
                        value: reading.value,
                        age_ms: reading.age_ms,
                        stale: reading.stale,
                    })
                    .collect(),
            })
            .collect(),
        values: readings
            .values
            .iter()
            .map(|value| ValueReadingDto {
                value_type: value.value_type.word(),
                value: value.value,
                device_id: value.device_id.as_ref().map(|id| id.as_str().to_owned()),
                device_name: value.device_name.clone(),
                age_ms: value.age_ms,
                stale: value.stale,
                mode: value.mode.map(sb_app::TargetMode::word),
            })
            .collect(),
        erg_regulates_on: readings
            .erg_regulates_on
            .as_ref()
            .map(|device| sb_domain::SourceId::new(device.clone(), sb_domain::Metric::Power).key()),
    }
}

// --- Connection-log export contract (RC-09: DEV-10, PLT-10) -----------------
