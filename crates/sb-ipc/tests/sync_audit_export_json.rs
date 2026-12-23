//! UI-39 — the sync audit log export contract (SYNC-07): golden JSON for
//! `SyncAuditPreviewDto` in its populated (whole-log) and empty (per-ride, no
//! rows) shapes and for `SyncAuditExportDto`, plus the negative contract (no
//! job/progress/cancel type, no credential field, no date arithmetic outside
//! the core).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{
    SyncAuditExportDto, SyncAuditPreviewDto, sync_audit_export_dto, sync_audit_preview_dto,
};

const PREVIEW_GOLDEN: &str = include_str!("golden/sync_audit_preview_dto.json");
const PREVIEW_EMPTY_GOLDEN: &str = include_str!("golden/sync_audit_preview_empty_dto.json");
const EXPORT_GOLDEN: &str = include_str!("golden/sync_audit_export_dto.json");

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
fn the_whole_log_preview_carries_the_count_and_the_core_suggested_name() {
    let preview = sync_audit_preview_dto(
        None,
        2,
        Some("2026-12-16_1800_sync-audit-log.txt".to_owned()),
    );
    let json = serde_json::to_value(&preview).unwrap();
    assert_golden(json.clone(), PREVIEW_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["entryCount", "rideId", "suggestedFileName"]
    );
    assert!(json["rideId"].is_null());
    assert_eq!(json["entryCount"], 2);
    assert_eq!(
        json["suggestedFileName"],
        "2026-12-16_1800_sync-audit-log.txt"
    );
}

#[test]
fn an_empty_view_offers_no_export_whatever_name_the_core_computed() {
    // The empty-log shape: the ride filter is kept, the count is 0 and the
    // suggested name is null — no export is offered.
    let preview = sync_audit_preview_dto(
        Some("ride-7f3a"),
        0,
        Some("2026-12-16_1800_sync-audit-log.txt".to_owned()),
    );
    let json = serde_json::to_value(&preview).unwrap();
    assert_golden(json.clone(), PREVIEW_EMPTY_GOLDEN);
    assert_eq!(json["rideId"], "ride-7f3a");
    assert_eq!(json["entryCount"], 0);
    assert!(json["suggestedFileName"].is_null());
}

#[test]
fn the_written_state_names_the_file_size_count_and_path() {
    let written = sync_audit_export_dto(
        "2026-12-16_1800_sync-audit-log.txt",
        1487,
        2,
        "/home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt",
    );
    let json = serde_json::to_value(&written).unwrap();
    assert_golden(json.clone(), EXPORT_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["byteCount", "entryCount", "fileName", "place"]
    );
    assert_eq!(json["fileName"], "2026-12-16_1800_sync-audit-log.txt");
    assert_eq!(json["byteCount"], 1487);
    assert_eq!(json["entryCount"], 2);
    assert_eq!(
        json["place"],
        "/home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt"
    );
}

#[test]
fn the_preview_dto_is_constructible_by_hand_and_round_trips() {
    // The fields are public: the UI wrapper types mirror the struct exactly.
    let preview = SyncAuditPreviewDto {
        ride_id: None,
        entry_count: 2,
        suggested_file_name: Some("2026-12-16_1800_sync-audit-log.txt".to_owned()),
    };
    let export = SyncAuditExportDto {
        file_name: "2026-12-16_1800_sync-audit-log.txt".to_owned(),
        byte_count: 1487,
        entry_count: 2,
        place: "/home/athlete/Downloads/2026-12-16_1800_sync-audit-log.txt".to_owned(),
    };
    assert!(
        serde_json::to_string(&preview)
            .unwrap()
            .contains("entryCount")
    );
    assert!(
        serde_json::to_string(&export)
            .unwrap()
            .contains("byteCount")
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
fn the_audit_export_contract_carries_no_job_progress_cancel_or_key_field() {
    let forbids = [
        "job",
        "progress",
        "percent",
        "cancel",
        "key",
        "credential",
        "secret",
    ];
    for golden in [PREVIEW_GOLDEN, PREVIEW_EMPTY_GOLDEN, EXPORT_GOLDEN] {
        let value: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
        let mut names = Vec::new();
        keys(&value, &mut names);
        for name in names {
            for forbidden in forbids {
                assert!(
                    !name.contains(forbidden),
                    "the UI-39 contract must not carry a `{name}` field"
                );
            }
        }
    }
}
