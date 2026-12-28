//! BE-48 — the device pairing mappings (RC-08): `DiscoveredDevice →
//! DiscoveredDeviceDto`, the scan answer and the shared `devices_dto(...)`
//! builder (registry entries with kind and signal word, the four fixed
//! priority rows, the four resolved-source rows and the probe answer).

use sb_app::{
    Capabilities, DeviceKind, DeviceRegistry, DevicesState, HostCapabilities, LocalNetworkAccess,
};
use sb_domain::{DeviceId, DeviceRole, SourcePriority};
use sb_ipc::{
    CapabilitiesDto, DeviceRowDto, DevicesDto, DiscoveredDeviceDto, MetricPriorityDto,
    ResolvedSourceDto, ScanResultDto, devices_dto, discovered_device_dto, scan_result_dto,
};
use sb_testkit::FakeProbe;

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

fn power_meter() -> Capabilities {
    Capabilities {
        power: true,
        ..Capabilities::default()
    }
}

fn registry() -> DeviceRegistry {
    let mut registry = DeviceRegistry::new();
    registry.register(
        DeviceId::new("ble:aa:bb:cc:dd:ee:ff"),
        "Wahoo Kickr",
        DeviceRole::Control,
        DeviceKind::Trainer,
        Some(-59),
    );
    registry
        .connected(
            &DeviceId::new("ble:aa:bb:cc:dd:ee:ff"),
            "Wahoo Kickr",
            &controllable(),
            1_000,
        )
        .expect("the trainer connects");
    registry.register(
        DeviceId::new("ble:11:22:33:44:55:66"),
        "Assioma Duo",
        DeviceRole::Power,
        DeviceKind::CyclingPower,
        Some(-66),
    );
    registry
        .connected(
            &DeviceId::new("ble:11:22:33:44:55:66"),
            "Assioma Duo",
            &power_meter(),
            1_000,
        )
        .expect("the meter connects");
    registry
}

#[test]
fn a_discovered_device_maps_to_the_contract_row() {
    let device = sb_app::DiscoveredDevice {
        id: DeviceId::new("ble:aa:bb:cc:dd:ee:ff"),
        name: "Wahoo Kickr".to_owned(),
        kind: DeviceKind::Trainer,
        controllable: true,
        paired: false,
        ready: false,
    };
    let dto = discovered_device_dto(&device);
    assert_eq!(
        dto,
        DiscoveredDeviceDto {
            id: "ble:aa:bb:cc:dd:ee:ff".to_owned(),
            name: "Wahoo Kickr".to_owned(),
            kind: "trainer",
            controllable: true,
            paired: false,
            ready: false,
        }
    );

    let found = vec![
        device,
        sb_app::DiscoveredDevice {
            id: DeviceId::new("ble:11:22:33:44:55:66"),
            name: "Wahoo TICKR".to_owned(),
            kind: DeviceKind::HeartRate,
            controllable: false,
            paired: true,
            ready: false,
        },
        sb_app::DiscoveredDevice {
            id: DeviceId::new("ble:22:33:44:55:66:77"),
            name: "Assioma Duo".to_owned(),
            kind: DeviceKind::CyclingPower,
            controllable: false,
            paired: true,
            ready: true,
        },
    ];
    let scan: ScanResultDto = scan_result_dto(&found);
    assert_eq!(scan.devices.len(), 3);
    assert_eq!(scan.devices[1].kind, "heartRate");
    assert!(!scan.devices[1].controllable);
    assert!(scan.devices[1].paired);
    assert!(
        !scan.devices[1].ready,
        "a remembered strap that is not connected is paired but not ready (HR-Tracker #236)"
    );
    assert!(scan.devices[2].paired && scan.devices[2].ready);

    let empty: ScanResultDto = scan_result_dto(&[]);
    assert!(empty.devices.is_empty(), "an empty scan is an empty list");
}

#[test]
fn devices_dto_builds_rows_priorities_resolved_and_the_probe_answer() {
    let registry = registry();
    let mut priority = SourcePriority::new();
    priority
        .set_order(
            sb_domain::Metric::Power,
            vec![
                DeviceId::new("ble:11:22:33:44:55:66"),
                DeviceId::new("ble:aa:bb:cc:dd:ee:ff"),
            ],
        )
        .expect("priority accepts two distinct ids");
    priority
        .set_order(
            sb_domain::Metric::Speed,
            vec![DeviceId::new("ble:00:00:00:00:00:01")],
        )
        .expect("an unknown id stays listed");
    let probe = FakeProbe::new(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let state = DevicesState::read(&probe, &registry, &priority);

    let dto: DevicesDto = devices_dto(&state, "linux");

    assert_eq!(
        dto.capabilities,
        CapabilitiesDto {
            ble: true,
            ant: false,
            platform: "linux".to_owned(),
        }
    );

    let rows: Vec<(&str, &str, &str, &str)> = dto
        .devices
        .iter()
        .map(|row: &DeviceRowDto| (row.line.id.as_str(), row.line.role, row.kind, row.signal))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("ble:aa:bb:cc:dd:ee:ff", "control", "trainer", "good"),
            ("ble:11:22:33:44:55:66", "power", "cyclingPower", "fair"),
        ]
    );
    assert!(
        dto.devices[0].sensor.is_none(),
        "a trainer row carries no sensor facts block (HR-Tracker #236)"
    );
    assert_eq!(
        dto.devices[1].sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: None,
            body_location: None,
        }),
        "a sensor row carries the block with null facts it did not report"
    );

    // The four priority rows in the fixed order, unknown ids kept as the id.
    let priorities: Vec<(&str, Vec<&str>)> = dto
        .priorities
        .iter()
        .map(|row: &MetricPriorityDto| {
            (
                row.metric,
                row.device_ids.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        priorities,
        vec![
            (
                "power",
                vec!["ble:11:22:33:44:55:66", "ble:aa:bb:cc:dd:ee:ff"]
            ),
            ("cadence", vec![]),
            ("heartRate", vec![]),
            ("speed", vec!["ble:00:00:00:00:00:01"]),
        ]
    );

    // The four resolved rows in the same order, names from the registry and
    // null where nothing ready supplies the metric.
    let resolved_rows: Vec<(&str, Option<&str>, Option<&str>)> = dto
        .resolved
        .iter()
        .map(|row: &ResolvedSourceDto| {
            (
                row.metric,
                row.device_id.as_deref(),
                row.device_name.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        resolved_rows,
        vec![
            ("power", Some("ble:11:22:33:44:55:66"), Some("Assioma Duo")),
            (
                "cadence",
                Some("ble:aa:bb:cc:dd:ee:ff"),
                Some("Wahoo Kickr")
            ),
            ("heartRate", None, None),
            ("speed", None, None),
        ]
    );
}

#[test]
fn a_device_without_a_scan_reading_has_the_unknown_signal_word() {
    let mut registry = DeviceRegistry::new();
    registry.register(
        DeviceId::new("ble:01"),
        "Mystery Trainer",
        DeviceRole::Control,
        DeviceKind::Trainer,
        None,
    );
    let priority = SourcePriority::new();
    let probe = FakeProbe::new(HostCapabilities {
        ble: false,
        ant: false,
        background_recording: false,
        notifications: false,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let state = DevicesState::read(&probe, &registry, &priority);
    let dto = devices_dto(&state, "macos");
    assert_eq!(dto.devices[0].signal, "unknown");
    assert_eq!(dto.devices[0].kind, "trainer");
    assert!(!dto.capabilities.ble);
    assert_eq!(dto.resolved[0].device_id, None);
}

/// HR-Tracker #236: the sensor facts (battery percent, body sensor location)
/// reach the wire for a strap and map their words; a strap that reports only
/// some of them keeps the other null.
#[test]
fn sensor_facts_map_to_the_wire_words_and_stay_null_when_unreported() {
    let mut registry = DeviceRegistry::new();
    registry.register(
        DeviceId::new("ble:11:22:33:44:55:66"),
        "HRM-Pro Plus:123456",
        DeviceRole::HeartRate,
        DeviceKind::HeartRate,
        Some(-61),
    );
    let caps = Capabilities {
        heart_rate: true,
        sensor: sb_app::SensorFacts {
            battery_percent: Some(85),
            body_location: Some(sb_app::BodyLocation::Chest),
        },
        ..Capabilities::default()
    };
    registry
        .connected(
            &DeviceId::new("ble:11:22:33:44:55:66"),
            "HRM-Pro Plus:123456",
            &caps,
            1_000,
        )
        .expect("the strap connects");
    registry.register(
        DeviceId::new("ble:33:44:55:66:77:88"),
        "HRM 200",
        DeviceRole::HeartRate,
        DeviceKind::HeartRate,
        Some(-64),
    );
    let caps = Capabilities {
        heart_rate: true,
        sensor: sb_app::SensorFacts {
            battery_percent: None,
            body_location: Some(sb_app::BodyLocation::EarLobe),
        },
        ..Capabilities::default()
    };
    registry
        .connected(
            &DeviceId::new("ble:33:44:55:66:77:88"),
            "HRM 200",
            &caps,
            1_000,
        )
        .expect("the second strap connects");

    let probe = FakeProbe::new(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let state = DevicesState::read(&probe, &registry, &SourcePriority::new());
    let dto = devices_dto(&state, "linux");
    assert_eq!(
        dto.devices[0].sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: Some(85),
            body_location: Some("chest"),
        })
    );
    assert_eq!(
        dto.devices[1].sensor,
        Some(sb_ipc::SensorFactsDto {
            battery_percent: None,
            body_location: Some("earLobe"),
        }),
        "an unreported fact stays null, the reported one keeps its word"
    );
}
