//! RC-09 — the connection-log export contract (DEV-10, PLT-10, A-BLE-6):
//! golden JSON for `ConnectionLogPreviewDto` in its populated and its
//! no-ride shape (`rideId: null`, `entryCount: 0`, `suggestedFileName:
//! null`) and for `ConnectionLogExportDto`, the `json | text` format word and
//! the negative contract (no job/progress/cancel type, no date arithmetic
//! outside the core).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{ConnectionLogExportDto, ConnectionLogPreviewDto};

const PREVIEW_GOLDEN: &str = include_str!("golden/connection_log_preview_dto.json");
const PREVIEW_NO_RIDE_GOLDEN: &str = include_str!("golden/connection_log_preview_no_ride_dto.json");
const EXPORT_GOLDEN: &str = include_str!("golden/connection_log_export_dto.json");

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

/// The populated preview for the newest finalised ride with a connection
/// log: the ride id, its entry count and the core-built suggested name
/// (`YYYY-MM-DD_HHMM_connection-log.<json|txt>`, A-BLE-6).
fn populated_preview(format: &'static str, suggested: &str) -> ConnectionLogPreviewDto {
    ConnectionLogPreviewDto {
        format,
        ride_id: Some("ride-1792596000000".to_owned()),
        entry_count: 14,
        suggested_file_name: Some(suggested.to_owned()),
    }
}

/// The no-ride shape: no finalised ride carries a log — the frozen
/// `No ride logged yet` state (UI-35), a state and not an error.
fn no_ride_preview(format: &'static str) -> ConnectionLogPreviewDto {
    ConnectionLogPreviewDto {
        format,
        ride_id: None,
        entry_count: 0,
        suggested_file_name: None,
    }
}

// --- golden JSON per new type -----------------------------------------------

#[test]
fn connection_log_preview_dto_golden() {
    let preview = populated_preview("json", "2026-12-16_1800_connection-log.json");
    let json = serde_json::to_value(&preview).unwrap();
    assert_golden(json.clone(), PREVIEW_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["entryCount", "format", "rideId", "suggestedFileName"]
    );
    assert_eq!(json["format"], "json");
    assert_eq!(json["rideId"], "ride-1792596000000");
    assert_eq!(json["entryCount"], 14);
    assert_eq!(
        json["suggestedFileName"],
        "2026-12-16_1800_connection-log.json"
    );
}

#[test]
fn connection_log_preview_no_ride_dto_golden() {
    let preview = no_ride_preview("json");
    let json = serde_json::to_value(&preview).unwrap();
    assert_golden(json.clone(), PREVIEW_NO_RIDE_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["entryCount", "format", "rideId", "suggestedFileName"]
    );
    assert!(json["rideId"].is_null());
    assert!(json["suggestedFileName"].is_null());
    assert_eq!(json["entryCount"], 0);
    assert_eq!(json["entryCount"].as_u64(), Some(0));
}

#[test]
fn connection_log_export_dto_golden() {
    let written = ConnectionLogExportDto {
        format: "json",
        file_name: "2026-12-16_1800_connection-log.json".to_owned(),
        byte_count: 2214,
        entry_count: 14,
        place: "/home/athlete/Downloads/2026-12-16_1800_connection-log.json".to_owned(),
    };
    let json = serde_json::to_value(&written).unwrap();
    assert_golden(json.clone(), EXPORT_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        ["byteCount", "entryCount", "fileName", "format", "place"]
    );
    assert_eq!(json["format"], "json");
    assert_eq!(json["byteCount"], 2214);
    assert_eq!(json["entryCount"], 14);
    assert_eq!(json["fileName"], "2026-12-16_1800_connection-log.json");
}

#[test]
fn the_format_word_covers_json_and_text_and_the_suggested_name_extension() {
    // A-BLE-6: the format word is `json` or `text`; the suggested name is the
    // core's `YYYY-MM-DD_HHMM_connection-log.<json|txt>` — `txt`, not `text`,
    // as the extension.
    let text_preview = populated_preview("text", "2026-12-16_1800_connection-log.txt");
    let json = serde_json::to_value(&text_preview).unwrap();
    assert_eq!(json["format"], "text");
    assert_eq!(
        json["suggestedFileName"],
        "2026-12-16_1800_connection-log.txt"
    );
    // The no-ride shape carries the requested format word and stays empty.
    let none = serde_json::to_value(no_ride_preview("text")).unwrap();
    assert_eq!(
        none,
        serde_json::json!({
            "format": "text",
            "rideId": null,
            "entryCount": 0,
            "suggestedFileName": null
        })
    );
    let written = serde_json::to_value(ConnectionLogExportDto {
        format: "text",
        file_name: "2026-12-16_1800_connection-log.txt".to_owned(),
        byte_count: 1487,
        entry_count: 14,
        place: "/home/athlete/Downloads/2026-12-16_1800_connection-log.txt".to_owned(),
    })
    .unwrap();
    assert_eq!(written["format"], "text");
    assert_eq!(written["fileName"], "2026-12-16_1800_connection-log.txt");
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
fn the_connection_log_contract_carries_no_job_progress_or_cancel_type() {
    // RC-09 acceptance: the export is one synchronous answer or an error —
    // no job, progress, percentage or cancel field (Q32 = c deviations).
    let forbids = ["job", "progress", "percent", "cancel"];
    for golden in [PREVIEW_GOLDEN, PREVIEW_NO_RIDE_GOLDEN, EXPORT_GOLDEN] {
        let value: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
        let mut names = Vec::new();
        keys(&value, &mut names);
        for name in names {
            for forbidden in forbids {
                assert!(
                    !name.contains(forbidden),
                    "the RC-09 contract must not carry a `{name}` field"
                );
            }
        }
    }
}
