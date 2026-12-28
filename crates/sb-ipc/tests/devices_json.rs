//! RC-08 — the device and pairing contract (DEV-01, DEV-02, DEV-04, DEV-05):
//! golden JSON per new type, `ScanResultDto` with its empty-scan shape and the
//! `DevicesDto` with the four fixed priority and resolved rows (`deviceId:
//! null` where nothing ready supplies the metric).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{
    CapabilitiesDto, DeviceLineDto, DeviceRowDto, DevicesDto, DiscoveredDeviceDto,
    MetricPriorityDto, ResolvedSourceDto, ScanResultDto, SensorFactsDto,
};

const DISCOVERED_DEVICE_GOLDEN: &str = include_str!("golden/discovered_device_dto.json");
const SCAN_RESULT_GOLDEN: &str = include_str!("golden/scan_result_dto.json");
const DEVICE_ROW_GOLDEN: &str = include_str!("golden/device_row_dto.json");
const DEVICE_ROW_STRAP_GOLDEN: &str = include_str!("golden/device_row_strap_dto.json");
const SENSOR_FACTS_GOLDEN: &str = include_str!("golden/sensor_facts_dto.json");
const METRIC_PRIORITY_GOLDEN: &str = include_str!("golden/metric_priority_dto.json");
const RESOLVED_SOURCE_GOLDEN: &str = include_str!("golden/resolved_source_dto.json");
const DEVICES_GOLDEN: &str = include_str!("golden/devices_dto.json");

fn assert_golden(actual: serde_json::Value, golden_str: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden_str).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    keys
}

/// The trainer line every existing device fixture carries (Wahoo Kickr,
/// ready, full FTMS capabilities) — the same line the row nests.
fn kickr_line() -> DeviceLineDto {
    DeviceLineDto {
        id: "ble:aa:bb:cc:dd:ee:ff".to_owned(),
        name: "Wahoo Kickr".to_owned(),
        role: "control",
        state: "ready",
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        heart_rate: false,
        speed: false,
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}

/// The power sensor the priority and resolved rows name (Assioma Duo).
fn power_sensor_line() -> DeviceLineDto {
    DeviceLineDto {
        id: "ble:11:22:33:44:55:66".to_owned(),
        name: "Assioma Duo".to_owned(),
        role: "power",
        state: "ready",
        control: false,
        simulation: false,
        resistance: false,
        power: true,
        cadence: false,
        heart_rate: false,
        speed: false,
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}

fn kickr_discovered() -> DiscoveredDeviceDto {
    DiscoveredDeviceDto {
        id: "ble:aa:bb:cc:dd:ee:ff".to_owned(),
        name: "Wahoo Kickr".to_owned(),
        kind: "trainer",
        controllable: true,
        paired: false,
        ready: false,
    }
}

fn trainer_row() -> DeviceRowDto {
    DeviceRowDto {
        line: kickr_line(),
        kind: "trainer",
        signal: "good",
        sensor: None,
    }
}

fn strap_line() -> DeviceLineDto {
    DeviceLineDto {
        id: "ble:11:22:33:44:55:66".to_owned(),
        name: "HRM-Pro Plus:123456".to_owned(),
        role: "heartRate",
        state: "ready",
        control: false,
        simulation: false,
        resistance: false,
        power: false,
        cadence: false,
        heart_rate: true,
        speed: false,
        missing_characteristics: Vec::new(),
        read_only_reason: None,
        contention: None,
        connection_limit: None,
        ready: true,
    }
}

fn strap_row() -> DeviceRowDto {
    DeviceRowDto {
        line: strap_line(),
        kind: "heartRate",
        signal: "good",
        sensor: Some(SensorFactsDto {
            battery_percent: Some(85),
            body_location: Some("chest"),
        }),
    }
}

fn devices_fixture() -> DevicesDto {
    DevicesDto {
        capabilities: CapabilitiesDto {
            ble: true,
            ant: false,
            platform: "linux".to_owned(),
        },
        devices: vec![
            trainer_row(),
            DeviceRowDto {
                line: power_sensor_line(),
                kind: "cyclingPower",
                signal: "fair",
                sensor: Some(SensorFactsDto {
                    battery_percent: None,
                    body_location: None,
                }),
            },
        ],
        priorities: vec![
            MetricPriorityDto {
                metric: "power",
                device_ids: vec![
                    "ble:11:22:33:44:55:66".to_owned(),
                    "ble:aa:bb:cc:dd:ee:ff".to_owned(),
                ],
            },
            MetricPriorityDto {
                metric: "cadence",
                device_ids: vec!["ble:aa:bb:cc:dd:ee:ff".to_owned()],
            },
            MetricPriorityDto {
                metric: "heartRate",
                device_ids: Vec::new(),
            },
            MetricPriorityDto {
                metric: "speed",
                device_ids: Vec::new(),
            },
        ],
        resolved: vec![
            ResolvedSourceDto {
                metric: "power",
                device_id: Some("ble:11:22:33:44:55:66".to_owned()),
                device_name: Some("Assioma Duo".to_owned()),
            },
            ResolvedSourceDto {
                metric: "cadence",
                device_id: Some("ble:aa:bb:cc:dd:ee:ff".to_owned()),
                device_name: Some("Wahoo Kickr".to_owned()),
            },
            ResolvedSourceDto {
                metric: "heartRate",
                device_id: None,
                device_name: None,
            },
            ResolvedSourceDto {
                metric: "speed",
                device_id: None,
                device_name: None,
            },
        ],
    }
}

// --- golden JSON per new type -----------------------------------------------

#[test]
fn discovered_device_dto_golden() {
    let json = serde_json::to_value(kickr_discovered()).unwrap();
    assert_golden(json.clone(), DISCOVERED_DEVICE_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["controllable", "id", "kind", "name", "paired", "ready"]
    );
    assert_eq!(json["kind"], "trainer");
    assert_eq!(json["ready"], false);
}

#[test]
fn scan_result_dto_golden() {
    let scan = ScanResultDto {
        devices: vec![
            kickr_discovered(),
            DiscoveredDeviceDto {
                id: "ble:11:22:33:44:55:66".to_owned(),
                name: "Wahoo TICKR".to_owned(),
                kind: "heartRate",
                controllable: false,
                paired: true,
                ready: false,
            },
        ],
    };
    let json = serde_json::to_value(&scan).unwrap();
    assert_golden(json.clone(), SCAN_RESULT_GOLDEN);
    assert_eq!(sorted_keys(&json), ["devices"]);
    // A scan that finds nothing is an empty list, never an error (BE-48).
    let empty = serde_json::to_value(ScanResultDto {
        devices: Vec::new(),
    })
    .unwrap();
    assert_eq!(empty, serde_json::json!({ "devices": [] }));
}

#[test]
fn device_row_dto_golden() {
    let json = serde_json::to_value(trainer_row()).unwrap();
    assert_golden(json.clone(), DEVICE_ROW_GOLDEN);
    assert_eq!(sorted_keys(&json), ["kind", "line", "sensor", "signal"]);
    // The row nests the untouched DeviceLineDto contract (A-BLE-4): the line
    // keeps its 14 fields, the row adds only kind, signal and the sensor facts
    // beside it (HR-Tracker #236: `sensor` is null for a trainer).
    assert_eq!(json["kind"], "trainer");
    assert_eq!(json["signal"], "good");
    assert_eq!(json["sensor"], serde_json::Value::Null);
    assert_eq!(json["line"]["role"], "control");
    assert_eq!(json["line"]["state"], "ready");
}

#[test]
fn sensor_facts_dto_golden_carries_both_nullable_facts() {
    let facts = SensorFactsDto {
        battery_percent: Some(85),
        body_location: Some("chest"),
    };
    let json = serde_json::to_value(&facts).unwrap();
    assert_golden(json.clone(), SENSOR_FACTS_GOLDEN);
    assert_eq!(sorted_keys(&json), ["batteryPercent", "bodyLocation"]);
    // A fact the strap does not report is null, never a made-up value.
    let none = serde_json::to_value(SensorFactsDto {
        battery_percent: None,
        body_location: None,
    })
    .unwrap();
    assert_eq!(
        none,
        serde_json::json!({ "batteryPercent": null, "bodyLocation": null })
    );
}

#[test]
fn a_heart_rate_strap_row_golden_carries_its_sensor_facts() {
    let json = serde_json::to_value(strap_row()).unwrap();
    assert_golden(json.clone(), DEVICE_ROW_STRAP_GOLDEN);
    assert_eq!(json["kind"], "heartRate");
    assert_eq!(json["sensor"]["batteryPercent"], 85);
    assert_eq!(json["sensor"]["bodyLocation"], "chest");
    // A strap without reported facts still has the sensor block, both fields
    // null — the screen renders `Not reported` from it.
    let without = DeviceRowDto {
        sensor: Some(SensorFactsDto {
            battery_percent: None,
            body_location: None,
        }),
        ..strap_row()
    };
    let json = serde_json::to_value(without).unwrap();
    assert_eq!(json["sensor"]["batteryPercent"], serde_json::Value::Null);
    assert_eq!(json["sensor"]["bodyLocation"], serde_json::Value::Null);
}

#[test]
fn metric_priority_dto_golden() {
    let priority = MetricPriorityDto {
        metric: "power",
        device_ids: vec![
            "ble:11:22:33:44:55:66".to_owned(),
            "ble:aa:bb:cc:dd:ee:ff".to_owned(),
        ],
    };
    let json = serde_json::to_value(&priority).unwrap();
    assert_golden(json.clone(), METRIC_PRIORITY_GOLDEN);
    assert_eq!(sorted_keys(&json), ["deviceIds", "metric"]);
    assert_eq!(json["metric"], "power");
    let empty = serde_json::to_value(MetricPriorityDto {
        metric: "speed",
        device_ids: Vec::new(),
    })
    .unwrap();
    assert_eq!(
        empty,
        serde_json::json!({ "metric": "speed", "deviceIds": [] })
    );
}

#[test]
fn resolved_source_dto_golden() {
    let resolved = ResolvedSourceDto {
        metric: "power",
        device_id: Some("ble:11:22:33:44:55:66".to_owned()),
        device_name: Some("Assioma Duo".to_owned()),
    };
    let json = serde_json::to_value(&resolved).unwrap();
    assert_golden(json.clone(), RESOLVED_SOURCE_GOLDEN);
    assert_eq!(sorted_keys(&json), ["deviceId", "deviceName", "metric"]);
    // Nothing ready supplies the metric: both fields are null, not an error.
    let none = serde_json::to_value(ResolvedSourceDto {
        metric: "heartRate",
        device_id: None,
        device_name: None,
    })
    .unwrap();
    assert_eq!(
        none,
        serde_json::json!({ "metric": "heartRate", "deviceId": null, "deviceName": null })
    );
}

#[test]
fn devices_dto_golden() {
    let fixture = devices_fixture();
    let json = serde_json::to_value(&fixture).unwrap();
    assert_golden(json.clone(), DEVICES_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["capabilities", "devices", "priorities", "resolved"]
    );
    assert_eq!(
        sorted_keys(&json["capabilities"]),
        ["ant", "ble", "platform"]
    );
    assert_eq!(json["capabilities"]["ble"], true);
    assert_eq!(json["devices"].as_array().unwrap().len(), 2);
    assert_eq!(json["devices"][0]["kind"], "trainer");
    assert_eq!(json["devices"][0]["signal"], "good");
    assert!(
        json["devices"][0]["sensor"].is_null(),
        "a trainer has no sensor facts"
    );
    assert_eq!(json["devices"][1]["kind"], "cyclingPower");
    assert_eq!(
        json["devices"][1]["sensor"],
        serde_json::json!({ "batteryPercent": null, "bodyLocation": null })
    );
    // The four priority rows are always present in the fixed order power,
    // cadence, heartRate, speed — empty lists included.
    let priorities = json["priorities"].as_array().unwrap();
    assert_eq!(priorities.len(), 4);
    assert_eq!(
        priorities
            .iter()
            .map(|row| row["metric"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed"]
    );
    assert_eq!(priorities[2]["deviceIds"], serde_json::json!([]));
    // The four resolved rows are always present in the same fixed order;
    // null where nothing ready supplies the metric.
    let resolved = json["resolved"].as_array().unwrap();
    assert_eq!(resolved.len(), 4);
    assert_eq!(
        resolved
            .iter()
            .map(|row| row["metric"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed"]
    );
    assert_eq!(resolved[0]["deviceName"], "Assioma Duo");
    for index in [2, 3] {
        assert!(resolved[index]["deviceId"].is_null());
        assert!(resolved[index]["deviceName"].is_null());
    }
}

// --- contract guards --------------------------------------------------------

fn keys(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                out.push(key.to_ascii_lowercase());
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

#[test]
fn the_device_contract_carries_no_metrics_or_internals() {
    // No load/NP/IF/TSS-shaped field, no start-scale leak (RC-08 acceptance).
    let forbids = [
        "load",
        "np",
        "if",
        "tss",
        "ftp",
        "startscale",
        "normalizedpower",
        "intensityfactor",
        "stress",
    ];
    for golden in [
        DISCOVERED_DEVICE_GOLDEN,
        SCAN_RESULT_GOLDEN,
        DEVICE_ROW_GOLDEN,
        DEVICE_ROW_STRAP_GOLDEN,
        SENSOR_FACTS_GOLDEN,
        METRIC_PRIORITY_GOLDEN,
        RESOLVED_SOURCE_GOLDEN,
        DEVICES_GOLDEN,
    ] {
        let value: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
        let mut names = Vec::new();
        keys(&value, &mut names);
        for name in names {
            for forbidden in forbids {
                assert!(
                    !name.contains(forbidden),
                    "the RC-08 contract must not carry a `{name}` field"
                );
            }
        }
    }
}
