//! Contract test for `device_readings {}` → `DeviceReadingsDto` (Issue #238,
//! E1–E6): golden JSON of the whole read as the UI receives it, the
//! no-device shape and the mapping of the `sb-app` projection.
//!
//! The golden is **produced by the mapper**: the fixture builds a real
//! `sb_app::DeviceReadings` (registry + readings cache + resolved sources +
//! ERG key + target) and maps it through [`device_readings_dto`], so the file
//! pins both the projection's words and the wire shape. No `std::fs` here —
//! arch rule R5 scans test code too, so the file is read with `include_str!`.

use sb_app::{
    Capabilities, DeviceMetricReading, DeviceReadingRow, DeviceReadings, DeviceRegistry,
    ReadingCache, ResolvedSources, TargetMode, TargetReading, device_readings,
};
use sb_domain::{DeviceId, DeviceState, Metric, Millis, Sample, SourceId, SourcePriority, Watt};
use sb_ipc::{DeviceMetricReadingDto, DeviceReadingRowDto, DeviceReadingsDto, device_readings_dto};

const DEVICE_READINGS_GOLDEN: &str = include_str!("golden/device_readings_dto.json");

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect();
    keys.sort_unstable();
    keys
}

fn id(name: &str) -> DeviceId {
    DeviceId::new(name)
}

fn trainer_capabilities() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

/// A registry with the three devices of the description: control trainer,
/// power meter and heart-rate strap — all ready.
fn registry() -> DeviceRegistry {
    let mut registry = DeviceRegistry::new();
    registry
        .connected(
            &id("ble:aa:bb:cc:dd:ee:ff"),
            "Wahoo Kickr",
            &trainer_capabilities(),
            1_000,
        )
        .expect("the trainer connects");
    registry
        .connected(
            &id("ble:11:22:33:44:55:66"),
            "Assioma Duo",
            &Capabilities {
                power: true,
                ..Capabilities::default()
            },
            1_001,
        )
        .expect("the meter connects");
    registry
        .connected(
            &id("ble:22:33:44:55:66:77"),
            "Garmin HRM",
            &Capabilities {
                heart_rate: true,
                ..Capabilities::default()
            },
            1_002,
        )
        .expect("the strap connects");
    registry
}

/// The meter first for power; everything else resolves in registration order.
fn priority() -> SourcePriority {
    let mut priority = SourcePriority::new();
    priority
        .set_order(
            Metric::Power,
            vec![id("ble:11:22:33:44:55:66"), id("ble:aa:bb:cc:dd:ee:ff")],
        )
        .expect("two distinct ids");
    priority
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("an in-range watt value")
}

fn sample(seq: u64, device: &str, metric: Metric) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(0),
        source: SourceId::new(id(device), metric),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// The readings projection of the description: trainer 205 W / 88 rpm fresh,
/// meter 218 W fresh, strap 142 bpm 18 s old (stale), the written ERG target
/// 148 W on the trainer — read at monotonic 20 000 ms.
fn readings_fixture() -> DeviceReadings {
    let registry = registry();
    let now_ms = 20_000;
    let mut cache = ReadingCache::new();
    // The trainer's combined FTMS tick: labelled Power, carries power and
    // cadence.
    cache.observe_sample(
        &Sample {
            power: Some(watts(205)),
            cadence_rpm: Some(88),
            ..sample(1, "ble:aa:bb:cc:dd:ee:ff", Metric::Power)
        },
        19_600,
    );
    cache.observe_sample(
        &Sample {
            power: Some(watts(218)),
            ..sample(2, "ble:11:22:33:44:55:66", Metric::Power)
        },
        19_750,
    );
    cache.observe_sample(
        &Sample {
            heart_rate_bpm: Some(142),
            ..sample(3, "ble:22:33:44:55:66:77", Metric::HeartRate)
        },
        2_000,
    );
    let resolved = ResolvedSources::resolve(&registry, &priority());
    let target = TargetReading {
        value: 148,
        mode: TargetMode::Erg,
        device_id: id("ble:aa:bb:cc:dd:ee:ff"),
    };
    let erg_regulates_on = id("ble:aa:bb:cc:dd:ee:ff");
    device_readings(
        &cache,
        now_ms,
        sb_app::STALE_AFTER_MS,
        &registry,
        &resolved,
        Some(&erg_regulates_on),
        Some(&target),
    )
}

fn dto_fixture() -> DeviceReadingsDto {
    device_readings_dto(&readings_fixture())
}

#[test]
fn device_readings_dto_golden() {
    let dto = dto_fixture();
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), DEVICE_READINGS_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["devices", "ergRegulatesOn", "values"],
        "the contract is three fields: devices, values, ergRegulatesOn"
    );

    // The per-device rows: registration order, capability-decided metrics
    // and the FTMS cadence under the trainer.
    let devices = json["devices"].as_array().expect("devices is a list");
    assert_eq!(devices.len(), 3);
    let ids: Vec<&str> = devices
        .iter()
        .map(|row| row["deviceId"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "ble:aa:bb:cc:dd:ee:ff",
            "ble:11:22:33:44:55:66",
            "ble:22:33:44:55:66:77"
        ],
        "registration order"
    );
    for row in devices {
        assert_eq!(row["state"], "ready");
        assert_eq!(
            sorted_keys(row),
            ["deviceId", "readings", "state"],
            "one row is deviceId, state and readings"
        );
    }
    assert_eq!(
        devices[0]["readings"],
        serde_json::json!([
            { "metric": "power", "value": 205, "ageMs": 400, "stale": false },
            { "metric": "cadence", "value": 88, "ageMs": 400, "stale": false }
        ]),
        "the trainer's FTMS tick carries both numbers under its device"
    );
    assert_eq!(
        devices[1]["readings"],
        serde_json::json!([
            { "metric": "power", "value": 218, "ageMs": 250, "stale": false }
        ])
    );
    assert_eq!(
        devices[2]["readings"],
        serde_json::json!([
            { "metric": "heartRate", "value": 142, "ageMs": 18000, "stale": true }
        ]),
        "a stale value keeps its number and age; the screen decides"
    );

    // The five value types in their fixed order, the target last.
    let values = json["values"].as_array().expect("values is a list");
    assert_eq!(values.len(), 5);
    let types: Vec<&str> = values
        .iter()
        .map(|value| value["valueType"].as_str().unwrap())
        .collect();
    assert_eq!(types, ["power", "cadence", "heartRate", "speed", "target"]);
    assert_eq!(values[0]["value"], 218);
    assert_eq!(values[0]["deviceId"], "ble:11:22:33:44:55:66");
    assert_eq!(values[0]["deviceName"], "Assioma Duo");
    assert_eq!(values[0]["mode"], serde_json::Value::Null);
    assert_eq!(values[2]["stale"], true);
    assert_eq!(values[3]["value"], serde_json::Value::Null);
    assert_eq!(values[3]["deviceId"], serde_json::Value::Null);
    assert_eq!(
        values[4],
        serde_json::json!({
            "valueType": "target",
            "value": 148,
            "deviceId": "ble:aa:bb:cc:dd:ee:ff",
            "deviceName": "Wahoo Kickr",
            "ageMs": null,
            "stale": false,
            "mode": "erg"
        })
    );
    assert_eq!(
        json["ergRegulatesOn"], "ble:aa:bb:cc:dd:ee:ff:power",
        "the same `<device>:power` spelling as LiveReadoutDto.ergRegulatesOn"
    );
}

#[test]
fn a_read_with_no_device_answers_no_rows_and_five_absent_value_types() {
    let registry = DeviceRegistry::new();
    let resolved = ResolvedSources::resolve(&registry, &SourcePriority::new());
    let readings = device_readings(
        &ReadingCache::new(),
        5_000,
        sb_app::STALE_AFTER_MS,
        &registry,
        &resolved,
        None,
        None,
    );
    let json = serde_json::to_value(device_readings_dto(&readings)).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "devices": [],
            "values": [
                { "valueType": "power", "value": null, "deviceId": null, "deviceName": null, "ageMs": null, "stale": false, "mode": null },
                { "valueType": "cadence", "value": null, "deviceId": null, "deviceName": null, "ageMs": null, "stale": false, "mode": null },
                { "valueType": "heartRate", "value": null, "deviceId": null, "deviceName": null, "ageMs": null, "stale": false, "mode": null },
                { "valueType": "speed", "value": null, "deviceId": null, "deviceName": null, "ageMs": null, "stale": false, "mode": null },
                { "valueType": "target", "value": null, "deviceId": null, "deviceName": null, "ageMs": null, "stale": false, "mode": null }
            ],
            "ergRegulatesOn": null
        }),
        "no device is an empty answer, never an error"
    );
}

#[test]
fn a_sim_target_is_the_resistance_percent_with_the_sim_word() {
    let registry = registry();
    let resolved = ResolvedSources::resolve(&registry, &priority());
    let target = TargetReading {
        value: 42,
        mode: TargetMode::Sim,
        device_id: id("ble:aa:bb:cc:dd:ee:ff"),
    };
    let readings = device_readings(
        &ReadingCache::new(),
        0,
        sb_app::STALE_AFTER_MS,
        &registry,
        &resolved,
        None,
        Some(&target),
    );
    let json = serde_json::to_value(device_readings_dto(&readings)).unwrap();
    let target = &json["values"][4];
    assert_eq!(target["valueType"], "target");
    assert_eq!(target["value"], 42);
    assert_eq!(target["mode"], "sim");
    assert_eq!(target["deviceName"], "Wahoo Kickr");
    assert!(
        json["ergRegulatesOn"].is_null(),
        "no control power, no ERG key"
    );
}

#[test]
fn the_mapper_keeps_every_value_type_and_device_row_one_to_one() {
    let readings = readings_fixture();
    let dto = device_readings_dto(&readings);
    assert_eq!(dto.devices.len(), readings.devices.len());
    for (row, source) in dto.devices.iter().zip(&readings.devices) {
        assert_eq!(row.device_id, source.device_id.as_str());
        assert_eq!(
            row.readings.len(),
            source.readings.len(),
            "a row carries exactly the metrics its device supplies"
        );
    }
    assert_eq!(dto.values.len(), 5);
    assert_eq!(
        dto.values
            .iter()
            .map(|value| value.value_type)
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed", "target"]
    );
    assert_eq!(
        dto.values
            .iter()
            .filter(|value| value.mode.is_some())
            .map(|value| value.value_type)
            .collect::<Vec<_>>(),
        ["target"],
        "only the target carries a mode"
    );

    // A device row whose metric never arrived keeps the reading row with an
    // absent value, no age and `stale: false`; a lost device keeps its state
    // word.
    let empty = DeviceReadings {
        devices: vec![DeviceReadingRow {
            device_id: id("ble:aa:bb:cc:dd:ee:ff"),
            state: DeviceState::Lost,
            readings: vec![DeviceMetricReading {
                metric: Metric::Power,
                value: None,
                age_ms: None,
                stale: false,
            }],
        }],
        values: Vec::new(),
        erg_regulates_on: None,
    };
    assert_eq!(
        device_readings_dto(&empty).devices,
        vec![DeviceReadingRowDto {
            device_id: "ble:aa:bb:cc:dd:ee:ff".to_owned(),
            state: "lost",
            readings: vec![DeviceMetricReadingDto {
                metric: "power",
                value: None,
                age_ms: None,
                stale: false,
            }],
        }]
    );
}

#[test]
fn the_contract_carries_no_units_and_no_copy() {
    // Units and words live in the UI catalog: the core and the DTO carry the
    // metric words, the numbers and the state words only.
    let json = serde_json::to_value(dto_fixture()).unwrap();
    let mut names = Vec::new();
    keys(&json, &mut names);
    let forbidden = ["watt", "rpm", "bpm", "kmh", "km/h", "label", "title"];
    for name in &names {
        for word in forbidden {
            assert!(
                !name.to_ascii_lowercase().contains(word),
                "the device-readings contract must not carry a `{name}` field"
            );
        }
    }
    // The words the contract does carry are its own vocabulary: no label, no
    // unit word — only the metric words, the state word, the mode word, the
    // device names and the ids.
    let mut words = Vec::new();
    strings(&json, &mut words);
    for word in [
        "power",
        "cadence",
        "heartRate",
        "speed",
        "target",
        "ready",
        "erg",
    ] {
        assert!(
            words.iter().any(|value| value == word),
            "the contract names `{word}`"
        );
    }
    for forbidden in [
        "watt", "Watts", "rpm", "bpm", "km/h", "STALE", "stale", "Live",
    ] {
        assert!(
            !words.iter().any(|value| value.contains(forbidden)),
            "the contract must not carry the word `{forbidden}`"
        );
    }
}

fn keys(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                out.push(key.clone());
                keys(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                keys(item, out);
            }
        }
        _ => {}
    }
}

fn strings(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for nested in map.values() {
                strings(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                strings(item, out);
            }
        }
        serde_json::Value::String(text) => out.push(text.clone()),
        _ => {}
    }
}
