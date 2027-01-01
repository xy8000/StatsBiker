//! RC-12 — the diagnostics and capability contract (PLT-10, PLT-12): golden
//! JSON for `StorageDto`, `CapabilityRowDto`, `DiagnosticsDto` (with and
//! without a sync summary) and `DiagnosticsReportDto`; the capability row
//! list is the five rows of PLT-12 and no more (Q52 = a: no `replication`
//! row, no replication field; the cluster's local-network permission is the
//! `localNetwork` row, issue #494); the five capability state words; every field
//! is rendered by UI-45/UI-46 or carries the assertion below; the negative
//! contract (no key, no raw connection-log payload).
//!
//! No `std::fs` here — arch rule R5 scans test code too, so the golden files
//! are read with `include_str!`.

use sb_ipc::{
    CapabilityRowDto, ClusterLogDto, ConnectionLogPreviewDto, DiagnosticsDto, DiagnosticsReportDto,
    StorageDto, SyncCredentialDto, SyncDestinationRowDto, SyncLinkDto, SyncStatusDto,
    capability_row_dto, cluster_log_dto, diagnostics_report_dto, storage_dto, sync_switches_dto,
};

const STORAGE_GOLDEN: &str = include_str!("golden/storage_dto.json");
const CAPABILITY_ROW_GOLDEN: &str = include_str!("golden/capability_row_dto.json");
const DIAGNOSTICS_GOLDEN: &str = include_str!("golden/diagnostics_dto.json");
const DIAGNOSTICS_NO_SYNC_GOLDEN: &str = include_str!("golden/diagnostics_no_sync_dto.json");
const DIAGNOSTICS_REPORT_GOLDEN: &str = include_str!("golden/diagnostics_report_dto.json");
const DIAGNOSTICS_REPORT_TEXT_GOLDEN: &str =
    include_str!("golden/diagnostics_report_text_dto.json");

/// PLT-12 / RC-12 / Q52 = a: the capability row list is the five rows and no
/// more — `replication` lands with the cluster in v0.5; `localNetwork` is the
/// cluster's local-network permission (issue #494).
const CAPABILITY_ROWS: [&str; 5] = [
    "ble",
    "ant",
    "backgroundRecording",
    "notifications",
    "localNetwork",
];

/// RC-12: the five capability state words.
const CAPABILITY_STATES: [&str; 5] = [
    "available",
    "notOnThisDevice",
    "allowed",
    "denied",
    "notAsked",
];

/// RC-12 fixes these two commands; the save dialog is the existing
/// `pick_export_destination { suggestedFileName }` of the export flow.
const COMMANDS: [&str; 2] = ["diagnostics", "export_diagnostics"];

const DUMMY_KEY: &str = "test-key-not-real";

fn assert_golden(actual: serde_json::Value, golden: &str) {
    let expected: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
    assert_eq!(actual, expected);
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

fn collect_keys<'a>(value: &'a serde_json::Value, keys: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                keys.push(key.as_str());
                collect_keys(inner, keys);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_keys(item, keys);
            }
        }
        _ => {}
    }
}

fn storage() -> StorageDto {
    storage_dto(432_128_000, 1_600_000_000, 47, 5)
}

fn capability_ble() -> CapabilityRowDto {
    capability_row_dto("ble", "available")
}

fn capabilities() -> Vec<CapabilityRowDto> {
    vec![
        capability_row_dto("ble", "available"),
        capability_row_dto("ant", "notOnThisDevice"),
        capability_row_dto("backgroundRecording", "notOnThisDevice"),
        capability_row_dto("notifications", "allowed"),
        capability_row_dto("localNetwork", "allowed"),
    ]
}

fn connection_log_preview() -> ConnectionLogPreviewDto {
    ConnectionLogPreviewDto {
        format: "json",
        ride_id: Some("ride-1792596000000".into()),
        entry_count: 14,
        suggested_file_name: Some("2026-12-16_1800_connection-log.json".into()),
    }
}

fn connection_log_no_ride() -> ConnectionLogPreviewDto {
    ConnectionLogPreviewDto {
        format: "json",
        ride_id: None,
        entry_count: 0,
        suggested_file_name: None,
    }
}

fn sync_summary() -> SyncStatusDto {
    SyncStatusDto {
        destination: "intervals",
        state: "synced",
        last_synced_at_epoch_ms: Some(1_797_445_260_000),
        queued_count: 0,
        conflict_count: 0,
        next_attempt_at_epoch_ms: None,
        credential: SyncCredentialDto {
            saved: true,
            last_four: Some("7f2a".into()),
            state: "saved",
        },
        switches: sync_switches_dto("intervals", false, false, false, true),
        queue: Vec::new(),
        destinations: vec![
            SyncDestinationRowDto {
                destination: "intervals",
                state: "synced",
                last_synced_at_epoch_ms: Some(1_797_445_260_000),
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: SyncCredentialDto {
                    saved: true,
                    last_four: Some("7f2a".into()),
                    state: "saved",
                },
                link: SyncLinkDto {
                    owner_device_id: Some("9c1f0b2c3d4e5f60718293a4b5c6d8f3".into()),
                    owner_device_name: Some("Laptop".into()),
                    connected_through_cluster: false,
                    owned_here: true,
                    can_connect_here: false,
                },
            },
            SyncDestinationRowDto {
                destination: "strava",
                state: "notConfigured",
                last_synced_at_epoch_ms: None,
                queued_count: 0,
                remote_id: None,
                ride_id: None,
                credential: SyncCredentialDto {
                    saved: false,
                    last_four: None,
                    state: "none",
                },
                link: SyncLinkDto {
                    owner_device_id: None,
                    owner_device_name: None,
                    connected_through_cluster: false,
                    owned_here: false,
                    can_connect_here: true,
                },
            },
        ],
        // The diagnostics summary is the RC-11 status only: it carries no
        // field mapping (UI-48), no athlete-value read and no Garmin record
        // (UI-49).
        field_mapping: None,
        athlete_values: None,
        garmin_import: None,
    }
}

/// The cluster log entries of the golden diagnostics DTO (issue 639, PLT-20,
/// CLU-01; issue 670 adds the causes, issue 764 the blocked-lane step cause):
/// one blocked sync state naming its failing step, one link lost with its
/// cause word, one sync state, one dial failure with its word, one pairing
/// refusal with a reason, one leader change with its basis and one pairing.
fn cluster_log_entries() -> Vec<sb_app::ClusterLogEntry> {
    use sb_app::{ClusterLogEntry, ClusterLogKind};
    vec![
        ClusterLogEntry {
            at_ms: 1_797_445_465_000,
            kind: ClusterLogKind::SyncState,
            device_name: "Pixel 8".into(),
            state: Some("error".into()),
            reason: Some("blocked: seed: store, pending 38, never converged".into()),
        },
        ClusterLogEntry {
            at_ms: 1_797_445_460_000,
            kind: ClusterLogKind::LinkLost,
            device_name: "Pixel 8".into(),
            state: None,
            reason: Some("keepalive silence".into()),
        },
        ClusterLogEntry {
            at_ms: 1_797_445_452_000,
            kind: ClusterLogKind::SyncState,
            device_name: "Pixel 8".into(),
            state: Some("synced".into()),
            reason: None,
        },
        ClusterLogEntry {
            at_ms: 1_797_445_380_000,
            kind: ClusterLogKind::DialFailed,
            device_name: "Pixel 8".into(),
            state: None,
            reason: Some("unreachable".into()),
        },
        ClusterLogEntry {
            at_ms: 1_797_445_370_000,
            kind: ClusterLogKind::PairingRefused,
            device_name: "ThinkPad".into(),
            state: None,
            reason: Some("not in the trust list".into()),
        },
        ClusterLogEntry {
            at_ms: 1_797_445_360_000,
            kind: ClusterLogKind::LeaderChanged,
            device_name: "ThinkPad".into(),
            state: None,
            reason: Some("weight_election".into()),
        },
        ClusterLogEntry {
            at_ms: 1_797_445_320_000,
            kind: ClusterLogKind::Paired,
            device_name: "Pixel 8".into(),
            state: None,
            reason: None,
        },
    ]
}

fn diagnostics() -> DiagnosticsDto {
    DiagnosticsDto {
        version: "0.1.17".into(),
        schema_version: 28,
        storage: storage(),
        capabilities: capabilities(),
        connection_log: connection_log_preview(),
        sync_summary: Some(sync_summary()),
        cluster_log: cluster_log_dto(&cluster_log_entries()),
    }
}

fn diagnostics_no_sync() -> DiagnosticsDto {
    DiagnosticsDto {
        version: "0.1.17".into(),
        schema_version: 1,
        storage: storage_dto(65_536, 1_600_000_000, 0, 5),
        capabilities: capabilities(),
        connection_log: connection_log_no_ride(),
        sync_summary: None,
        cluster_log: cluster_log_dto(&[]),
    }
}

// --- golden JSON per type ----------------------------------------------------

#[test]
fn storage_dto_golden() {
    let json = serde_json::to_value(storage()).unwrap();
    assert_golden(json.clone(), STORAGE_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["databaseBytes", "freeBytes", "rideCount", "templateCount"]
    );
    assert_eq!(json["rideCount"], 47);
    assert_eq!(json["templateCount"], 5);
    assert_eq!(json["databaseBytes"], 432_128_000_u64);
    assert_eq!(json["freeBytes"], 1_600_000_000_u64);
}

#[test]
fn capability_row_dto_golden() {
    let json = serde_json::to_value(capability_ble()).unwrap();
    assert_golden(json.clone(), CAPABILITY_ROW_GOLDEN);
    assert_eq!(sorted_keys(&json), ["row", "state"]);
    assert_eq!(json["row"], "ble");
    assert_eq!(json["state"], "available");
}

#[test]
fn diagnostics_dto_golden_with_sync_summary() {
    let json = serde_json::to_value(diagnostics()).unwrap();
    assert_golden(json.clone(), DIAGNOSTICS_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "capabilities",
            "clusterLog",
            "connectionLog",
            "schemaVersion",
            "storage",
            "syncSummary",
            "version"
        ]
    );
    assert_eq!(json["version"], "0.1.17");
    assert_eq!(json["schemaVersion"], 28);
    assert_eq!(json["syncSummary"]["destination"], "intervals");
    assert_eq!(json["syncSummary"]["state"], "synced");
    let rows = json["capabilities"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    let words: Vec<&str> = rows
        .iter()
        .map(|row| row["row"].as_str().expect("a row word"))
        .collect();
    assert_eq!(words, CAPABILITY_ROWS);
}

/// Issue 764 Card 2: the diagnostics cluster log DTO carries the closed
/// blocked-lane step cause of a `syncState` `error` entry.
#[test]
fn issue764_the_sync_state_error_entry_carries_the_blocked_step_cause() {
    let json = serde_json::to_value(diagnostics()).unwrap();
    let log = &json["clusterLog"];
    assert_eq!(log["total"], 7);
    let first = &log["entries"][0];
    assert_eq!(first["kind"], "syncState");
    assert_eq!(first["state"], "error");
    assert_eq!(
        first["reason"],
        "blocked: seed: store, pending 38, never converged"
    );
}

#[test]
fn diagnostics_dto_golden_without_a_sync_summary() {
    let json = serde_json::to_value(diagnostics_no_sync()).unwrap();
    assert_golden(json.clone(), DIAGNOSTICS_NO_SYNC_GOLDEN);
    assert!(
        json["syncSummary"].is_null(),
        "no destination, null summary"
    );
    assert_eq!(json["schemaVersion"], 1);
    assert!(json["connectionLog"]["rideId"].is_null());
    assert_eq!(json["connectionLog"]["entryCount"], 0);
    assert!(json["connectionLog"]["suggestedFileName"].is_null());
    assert_eq!(
        sorted_keys(&json),
        [
            "capabilities",
            "clusterLog",
            "connectionLog",
            "schemaVersion",
            "storage",
            "syncSummary",
            "version"
        ]
    );
}

/// PLT-20, CLU-01 (issue 639): the DTO carries newest-first entries, keeps
/// the newest 50 and names the ring total; an empty ring yields an empty list
/// with total 0.
#[test]
fn plt20_clu01_the_cluster_log_dto_carries_newest_first_entries_and_the_total() {
    use sb_app::{ClusterLogEntry, ClusterLogKind};
    let entries: Vec<ClusterLogEntry> = (0..60)
        .rev()
        .map(|index| ClusterLogEntry {
            at_ms: 1_797_445_000_000 - index,
            kind: ClusterLogKind::LinkRestored,
            device_name: format!("device-{index}"),
            state: None,
            reason: None,
        })
        .collect();
    let dto = cluster_log_dto(&entries);
    assert_eq!(dto.total, 60);
    assert_eq!(dto.entries.len(), 50);
    assert_eq!(dto.entries[0].kind, "linkRestored");
    assert_eq!(dto.entries[0].at_ms, 1_797_445_000_000 - 59);
    assert_eq!(dto.entries[0].device_name, "device-59");
    assert_eq!(dto.entries[49].device_name, "device-10");
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(
        sorted_keys(&json),
        ["entries", "total"],
        "the cluster log DTO carries the entries and the total only"
    );
    let empty: ClusterLogDto = cluster_log_dto(&[]);
    assert!(empty.entries.is_empty());
    assert_eq!(empty.total, 0);
}

/// PLT-20, CLU-01 (issue 670): the extended vocabulary reaches the DTO with
/// the cause word in `reason` for the new kinds — the link-lost cause, the
/// dial failure word, the leader-change basis and the join refusal word.
#[test]
fn plt20_clu01_the_cluster_log_dto_carries_the_issue_670_kinds_and_causes() {
    use sb_app::{ClusterLogEntry, ClusterLogKind};
    let entries: Vec<ClusterLogEntry> = [
        (ClusterLogKind::LinkLost, Some("refused: protocol version")),
        (
            ClusterLogKind::DialFailed,
            Some("refused: not in the trust list"),
        ),
        (ClusterLogKind::SessionFormed, None),
        (ClusterLogKind::SessionAdopted, None),
        (ClusterLogKind::LeaderChanged, Some("owner_loss_fallback")),
        (ClusterLogKind::JoinRefused, Some("protocol version")),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (kind, reason))| ClusterLogEntry {
        at_ms: 1_797_445_400_000 - index as i64,
        kind,
        device_name: "LP-XPS 15".into(),
        state: None,
        reason: reason.map(str::to_owned),
    })
    .collect();
    let dto = cluster_log_dto(&entries);
    assert_eq!(dto.total, 6);
    let kinds: Vec<&str> = dto.entries.iter().map(|entry| entry.kind).collect();
    assert_eq!(
        kinds,
        [
            "linkLost",
            "dialFailed",
            "sessionFormed",
            "sessionAdopted",
            "leaderChanged",
            "joinRefused",
        ]
    );
    let reasons: Vec<Option<&str>> = dto
        .entries
        .iter()
        .map(|entry| entry.reason.as_deref())
        .collect();
    assert_eq!(
        reasons,
        [
            Some("refused: protocol version"),
            Some("refused: not in the trust list"),
            None,
            None,
            Some("owner_loss_fallback"),
            Some("protocol version"),
        ]
    );
}

#[test]
fn diagnostics_report_dto_golden_json() {
    let dto: DiagnosticsReportDto = diagnostics_report_dto(
        "json",
        "2026-12-16_1805_diagnostics.json",
        2048,
        "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json",
    );
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), DIAGNOSTICS_REPORT_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["byteCount", "fileName", "format", "place"]
    );
    assert_eq!(dto.format, "json");
    assert!(dto.file_name.ends_with(".json"));
    assert_eq!(dto.byte_count, 2048);
}

#[test]
fn diagnostics_report_dto_golden_text() {
    let dto = diagnostics_report_dto(
        "text",
        "2026-12-16_1805_diagnostics.txt",
        1536,
        "/home/athlete/Downloads/2026-12-16_1805_diagnostics.txt",
    );
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), DIAGNOSTICS_REPORT_TEXT_GOLDEN);
    assert_eq!(dto.format, "text");
    assert!(dto.file_name.ends_with(".txt"));
}

// --- the capability matrix: five rows of PLT-12 and no more -------------------

#[test]
fn capability_rows_are_the_five_rows_of_plt_12_and_no_more() {
    assert_eq!(
        CAPABILITY_ROWS,
        [
            "ble",
            "ant",
            "backgroundRecording",
            "notifications",
            "localNetwork"
        ]
    );
    assert_eq!(capabilities().len(), CAPABILITY_ROWS.len());
    for (index, word) in CAPABILITY_ROWS.iter().enumerate() {
        assert!(
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "a capability row word starts lower-case: {word}"
        );
        let dto = CapabilityRowDto {
            row: word,
            state: "available",
        };
        assert_eq!(serde_json::to_value(&dto).unwrap()["row"], *word);
        assert_eq!(capabilities()[index].row, *word);
    }
    assert!(
        !CAPABILITY_ROWS.contains(&"replication"),
        "Q52 = a: no replication row in v0.4 — it lands with the cluster"
    );
}

#[test]
fn capability_state_words_are_the_five_contract_words() {
    assert_eq!(
        CAPABILITY_STATES,
        [
            "available",
            "notOnThisDevice",
            "allowed",
            "denied",
            "notAsked"
        ]
    );
    for word in CAPABILITY_STATES {
        assert!(
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "a capability state word starts lower-case: {word}"
        );
        let dto = CapabilityRowDto {
            row: "ble",
            state: word,
        };
        assert_eq!(serde_json::to_value(&dto).unwrap()["state"], word);
    }
}

#[test]
fn q52_answer_a_no_replication_row_and_no_replication_field() {
    let json = serde_json::to_value(diagnostics()).unwrap();
    let mut keys = Vec::new();
    collect_keys(&json, &mut keys);
    for key in &keys {
        assert!(
            !key.to_ascii_lowercase().contains("replication"),
            "Q52 = a: the diagnostics contract carries no replication field: {key}"
        );
    }
    for row in json["capabilities"].as_array().unwrap() {
        assert_ne!(row["row"], "replication");
    }
}

// --- every field is rendered by UI-45/UI-46 or carries this test --------------

#[test]
fn every_field_is_rendered_by_ui_45_or_ui_46_or_carries_this_test() {
    // (contract field, the surface that renders it — UI-45 diagnostics screen
    // or UI-46 capability surfaces; the assertion below proves the field is
    // in the DTO so neither side can drop it silently).
    let diagnostics_fields = [
        ("version", "UI-45 build row"),
        (
            "schemaVersion",
            "UI-45 schema row (requirement governs, §6 item 20)",
        ),
        ("storage", "UI-45 storage section"),
        (
            "capabilities",
            "UI-45 capability matrix / UI-46 pair surface",
        ),
        ("connectionLog", "UI-45 Connection log — last ride entry"),
        (
            "clusterLog",
            "UI-45 Diagnostics cluster-log row and its read-only view (issue 639)",
        ),
        (
            "syncSummary",
            "UI-45 sync section (requirement governs, §6 item 20)",
        ),
    ];
    let json = serde_json::to_value(diagnostics()).unwrap();
    let mut expected: Vec<&str> = diagnostics_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&json), expected);

    let storage_fields = [
        ("databaseBytes", "UI-45 storage row"),
        ("freeBytes", "UI-45 storage row"),
        ("rideCount", "UI-45 storage row"),
        ("templateCount", "UI-45 storage row"),
    ];
    let storage_json = serde_json::to_value(storage()).unwrap();
    let mut expected: Vec<&str> = storage_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&storage_json), expected);

    let capability_fields = [
        ("row", "UI-45/UI-46 capability row label"),
        ("state", "UI-45/UI-46 capability row dot and state word"),
    ];
    let row_json = serde_json::to_value(capability_ble()).unwrap();
    let mut expected: Vec<&str> = capability_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&row_json), expected);

    let report_fields = [
        ("format", "UI-45 written state"),
        ("fileName", "UI-45 written state"),
        ("byteCount", "UI-45 written state"),
        ("place", "UI-45 written state"),
    ];
    let report_json = serde_json::to_value(diagnostics_report_dto(
        "json",
        "2026-12-16_1805_diagnostics.json",
        2048,
        "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json",
    ))
    .unwrap();
    let mut expected: Vec<&str> = report_fields.iter().map(|(key, _)| *key).collect();
    expected.sort_unstable();
    assert_eq!(sorted_keys(&report_json), expected);
}

// --- the negative contract: no key, no raw connection-log payload ------------

#[test]
fn no_key_and_no_raw_connection_log_payload() {
    let mut values = vec![
        serde_json::to_value(storage()).unwrap(),
        serde_json::to_value(capability_ble()).unwrap(),
        serde_json::to_value(diagnostics()).unwrap(),
        serde_json::to_value(diagnostics_no_sync()).unwrap(),
        serde_json::to_value(diagnostics_report_dto(
            "json",
            "2026-12-16_1805_diagnostics.json",
            2048,
            "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json",
        ))
        .unwrap(),
    ];
    let mut keys = Vec::new();
    for value in &mut values {
        // Issue 639: `clusterLog.entries` is the named event list of the
        // read-only cluster log (the DTO's own field, checked below), not a
        // raw connection-log payload — the raw-payload sweep covers every
        // other field of the contract.
        if let serde_json::Value::Object(map) = value {
            map.remove("clusterLog");
        }
        collect_keys(value, &mut keys);
    }
    assert!(
        keys.len() > 30,
        "the sweep walked every field of every diagnostics DTO"
    );

    for key in &keys {
        let lower = key.to_ascii_lowercase();
        for forbidden in [
            "apikey",
            "authorization",
            "secret",
            "password",
            "token",
            "payload",
            "raw",
            "entries",
            "lines",
            "replication",
            "progress",
            "cancel",
        ] {
            assert!(
                !lower.contains(forbidden),
                "RC-12: the diagnostics contract carries no {forbidden} field: {key}"
            );
        }
    }
    for value in &values {
        let text = serde_json::to_string(value).unwrap();
        assert!(
            !text.contains(DUMMY_KEY),
            "no diagnostics answer echoes a key: {text}"
        );
    }

    // Issue 639: the cluster log carries the newest 50 named events and the
    // ring total only — the closed event vocabulary, no frame payload.
    let cluster_log = serde_json::to_value(diagnostics()).unwrap()["clusterLog"].clone();
    assert_eq!(sorted_keys(&cluster_log), ["entries", "total"]);
    assert_eq!(
        sorted_keys(&cluster_log["entries"][0]),
        ["atMs", "deviceName", "kind", "reason", "state"]
    );

    // The connection-log entry is the BE-51 preview and nothing more: the raw
    // detail stays in the exported file (DSN-09 decision 3).
    let log = serde_json::to_value(connection_log_preview()).unwrap();
    assert_eq!(
        sorted_keys(&log),
        ["entryCount", "format", "rideId", "suggestedFileName"]
    );

    // The sync summary carries the credential record only, never a key.
    let credential = serde_json::to_value(sync_summary().credential).unwrap();
    assert_eq!(sorted_keys(&credential), ["lastFour", "saved", "state"]);
    assert_eq!(credential["lastFour"].as_str().unwrap().len(), 4);
}

#[test]
fn the_commands_fixed_by_rc_12() {
    assert_eq!(COMMANDS, ["diagnostics", "export_diagnostics"]);
    for command in COMMANDS {
        assert!(
            command.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "a command name stays a lower-case identifier: {command}"
        );
    }
    assert!(
        COMMANDS.contains(&"export_diagnostics"),
        "export_diagnostics {{ format, destinationPath }} answers DiagnosticsReportDto"
    );
}

#[test]
fn every_diagnostics_dto_is_debug_clone_and_value_equal() {
    // The contract DTOs derive Debug, Clone and PartialEq: the UI's error
    // paths and the shell's comparisons rely on all three, so each one is
    // exercised here (a derive cannot be dropped silently).
    let storage = storage();
    assert_eq!(storage.clone(), storage);
    assert!(format!("{storage:?}").contains("432128000"));

    let row = capability_ble();
    assert_eq!(row.clone(), row);
    assert!(format!("{row:?}").contains("ble"));

    let all = diagnostics();
    assert_eq!(all.clone(), all);
    assert!(format!("{all:?}").contains("0.1.17"));
    assert_eq!(all.storage, storage);

    let report = diagnostics_report_dto(
        "json",
        "2026-12-16_1805_diagnostics.json",
        2048,
        "/home/athlete/Downloads/2026-12-16_1805_diagnostics.json",
    );
    assert_eq!(report.clone(), report);
    assert!(format!("{report:?}").contains("diagnostics"));
}
