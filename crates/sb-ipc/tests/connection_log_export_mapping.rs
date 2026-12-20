//! BE-51 — the connection-log export mappings into the RC-09 contract: the
//! use case's preview (populated and no-ride shape) maps to the golden
//! `ConnectionLogPreviewDto` JSON and a written export maps to the golden
//! `ConnectionLogExportDto` JSON.

use sb_app::{ConnectionLogExportFormat, ConnectionLogPreview};
use sb_ipc::{
    ConnectionLogExportDto, ConnectionLogPreviewDto, connection_log_export_dto,
    connection_log_preview_dto,
};

const PREVIEW_GOLDEN: &str = include_str!("golden/connection_log_preview_dto.json");
const PREVIEW_NO_RIDE_GOLDEN: &str = include_str!("golden/connection_log_preview_no_ride_dto.json");
const EXPORT_GOLDEN: &str = include_str!("golden/connection_log_export_dto.json");

#[test]
fn the_populated_preview_maps_to_the_rc09_golden_json() {
    let preview = ConnectionLogPreview {
        format: ConnectionLogExportFormat::Json,
        ride_id: Some("ride-1792596000000".to_owned()),
        entry_count: 14,
        suggested_file_name: Some("2026-12-16_1800_connection-log.json".to_owned()),
    };
    let mapped: ConnectionLogPreviewDto = connection_log_preview_dto(&preview);
    let actual = serde_json::to_value(&mapped).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(PREVIEW_GOLDEN).expect("golden is valid JSON");
    assert_eq!(actual, expected);
    assert_eq!(mapped.format, "json");
}

#[test]
fn the_no_ride_preview_maps_to_the_rc09_null_shape() {
    let preview = ConnectionLogPreview {
        format: ConnectionLogExportFormat::Json,
        ride_id: None,
        entry_count: 0,
        suggested_file_name: None,
    };
    let mapped = connection_log_preview_dto(&preview);
    let actual = serde_json::to_value(&mapped).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(PREVIEW_NO_RIDE_GOLDEN).expect("golden is valid JSON");
    assert_eq!(actual, expected);
    let text = connection_log_preview_dto(&ConnectionLogPreview {
        format: ConnectionLogExportFormat::Text,
        ..preview
    });
    assert_eq!(text.format, "text", "the requested format word is kept");
}

#[test]
fn the_written_export_maps_to_the_rc09_written_state_golden_json() {
    let mapped: ConnectionLogExportDto = connection_log_export_dto(
        ConnectionLogExportFormat::Json,
        "2026-12-16_1800_connection-log.json",
        2214,
        14,
        "/home/athlete/Downloads/2026-12-16_1800_connection-log.json",
    );
    let actual = serde_json::to_value(&mapped).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(EXPORT_GOLDEN).expect("golden is valid JSON");
    assert_eq!(actual, expected);

    let text = connection_log_export_dto(
        ConnectionLogExportFormat::Text,
        "2026-12-16_1800_connection-log.txt",
        1487,
        14,
        "/home/athlete/Downloads/2026-12-16_1800_connection-log.txt",
    );
    assert_eq!(text.format, "text");
    assert_eq!(text.file_name, "2026-12-16_1800_connection-log.txt");
}
