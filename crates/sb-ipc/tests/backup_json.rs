//! DATA-10 — the backup and restore contract: golden JSON for
//! `BackupResultDto` and `RestoreResultDto`, plus the negative contract (no
//! job/progress/cancel type, no key/credential field). No `std::fs` here
//! (arch rule R5 scans test code too): the files are read with `include_str!`.

use sb_app::{BackupFacts, BackupWritten};
use sb_ipc::{
    BackupPreviewDto, BackupResultDto, RestorePreviewDto, RestoreResultDto, backup_preview_dto,
    backup_result_dto, restore_preview_dto, restore_result_dto,
};

const BACKUP_GOLDEN: &str = include_str!("golden/backup_result_dto.json");
const RESTORE_GOLDEN: &str = include_str!("golden/restore_result_dto.json");
const BACKUP_PREVIEW_GOLDEN: &str = include_str!("golden/backup_preview_dto.json");
const RESTORE_PREVIEW_GOLDEN: &str = include_str!("golden/restore_preview_dto.json");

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

#[test]
fn the_backup_written_state_names_the_file_size_ride_count_and_path() {
    let written = BackupWritten {
        file_name: "statsbiker-backup-20261216-180512.json".to_owned(),
        byte_count: 4096,
        format_version: 2,
        ride_count: 3,
        place: "/home/athlete/Downloads/statsbiker-backup-20261216-180512.json".to_owned(),
    };
    let json = serde_json::to_value(backup_result_dto(&written)).unwrap();
    assert_golden(json.clone(), BACKUP_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["byteCount", "fileName", "place", "rideCount"]
    );
    assert_eq!(json["rideCount"], 3);
    assert_eq!(json["byteCount"], 4096);
}

#[test]
fn the_restore_report_names_the_format_version_and_every_restored_count() {
    let report = restore_result_dto(2, 3, 5, true, 0);
    let json = serde_json::to_value(&report).unwrap();
    assert_golden(json.clone(), RESTORE_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "formatVersion",
            "rides",
            "settings",
            "skippedOperational",
            "templates"
        ]
    );
    assert_eq!(json["formatVersion"], 2);
    assert_eq!(json["templates"], 5);
}

#[test]
fn the_backup_preview_names_the_dialog_default_the_core_computed() {
    let dto = backup_preview_dto("statsbiker-backup-20261216-180512.json");
    let json = serde_json::to_value(&dto).unwrap();
    assert_golden(json.clone(), BACKUP_PREVIEW_GOLDEN);
    assert_eq!(sorted_keys(&json), ["suggestedFileName"]);
    assert!(dto.suggested_file_name.ends_with(".json"));
}

#[test]
fn the_restore_preview_names_the_format_version_and_ride_count() {
    let facts = BackupFacts {
        format_version: 2,
        rides: 3,
    };
    let json = serde_json::to_value(restore_preview_dto(&facts)).unwrap();
    assert_golden(json.clone(), RESTORE_PREVIEW_GOLDEN);
    assert_eq!(sorted_keys(&json), ["formatVersion", "rides"]);
    assert_eq!(json["rides"], 3);
}

#[test]
fn the_backup_contract_is_constructible_by_hand() {
    let preview = BackupPreviewDto {
        suggested_file_name: "statsbiker-backup-20261216-180512.json".to_owned(),
    };
    let restore_preview = RestorePreviewDto {
        format_version: 1,
        rides: 0,
    };
    assert!(
        serde_json::to_string(&preview)
            .unwrap()
            .contains("suggestedFileName")
    );
    assert!(
        serde_json::to_string(&restore_preview)
            .unwrap()
            .contains("\"formatVersion\":1")
    );
    let backup = BackupResultDto {
        file_name: "statsbiker-backup-20261216-180512.json".to_owned(),
        byte_count: 4096,
        ride_count: 3,
        place: "/home/athlete/Downloads/statsbiker-backup-20261216-180512.json".to_owned(),
    };
    let restore = RestoreResultDto {
        format_version: 2,
        rides: 3,
        templates: 5,
        settings: true,
        skipped_operational: 0,
    };
    assert!(
        serde_json::to_string(&backup)
            .unwrap()
            .contains("statsbiker-backup-20261216-180512.json")
    );
    assert!(
        serde_json::to_string(&restore)
            .unwrap()
            .contains("formatVersion")
    );
}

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
fn the_backup_restore_contract_carries_no_job_progress_cancel_or_key_field() {
    let forbids = [
        "job",
        "progress",
        "percent",
        "cancel",
        "key",
        "credential",
        "secret",
    ];
    for golden in [
        BACKUP_GOLDEN,
        RESTORE_GOLDEN,
        BACKUP_PREVIEW_GOLDEN,
        RESTORE_PREVIEW_GOLDEN,
    ] {
        let value: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
        let mut names = Vec::new();
        keys(&value, &mut names);
        for name in names {
            for forbidden in forbids {
                assert!(
                    !name.contains(forbidden),
                    "the DATA-10 contract must not carry a `{name}` field"
                );
            }
        }
    }
}
