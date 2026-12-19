//! BE-38 — the export mappings into the RC-05 contract: the export use case's
//! preview maps to the golden `ExportPreviewDto` JSON, a written export maps
//! to the golden `ExportResultDto` JSON, and the format word converts both
//! ways between the domain and the wire.

use sb_app::ExportPreview;
use sb_domain::ExportFormat;
use sb_ipc::{
    ExportFormatDto, ExportPreviewDto, ExportResultDto, export_preview_dto, export_result_dto,
};

const EXPORT_PREVIEW_GOLDEN: &str = include_str!("golden/export_preview_dto.json");
const EXPORT_RESULT_GOLDEN: &str = include_str!("golden/export_result_dto.json");

#[test]
fn the_export_preview_use_case_answer_maps_to_the_rc05_golden_json() {
    let preview = ExportPreview {
        format: ExportFormat::Fit,
        duration_ms: 3_000_000,
        sample_count: 2_997,
        interval_count: 6,
        ftp_w: 225,
        max_hr_bpm: Some(185),
        suggested_file_name: "2026-12-16_1800_sweet-spot-60.fit".to_owned(),
    };
    let mapped: ExportPreviewDto = export_preview_dto(&preview);
    let actual = serde_json::to_value(&mapped).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(EXPORT_PREVIEW_GOLDEN).expect("golden is valid JSON");
    assert_eq!(actual, expected);
    assert_eq!(mapped.format, ExportFormatDto::Fit);
}

#[test]
fn the_written_export_maps_to_the_rc05_written_state_golden_json() {
    let mapped: ExportResultDto = export_result_dto(
        ExportFormat::Fit,
        "2026-12-16_1800_sweet-spot-60.fit",
        48_213,
        2_997,
        "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit",
    );
    let actual = serde_json::to_value(&mapped).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(EXPORT_RESULT_GOLDEN).expect("golden is valid JSON");
    assert_eq!(actual, expected);
}

#[test]
fn the_format_word_converts_both_ways_between_domain_and_wire() {
    for (format, dto, word) in [
        (ExportFormat::Fit, ExportFormatDto::Fit, "fit"),
        (ExportFormat::Tcx, ExportFormatDto::Tcx, "tcx"),
        (ExportFormat::Csv, ExportFormatDto::Csv, "csv"),
    ] {
        assert_eq!(ExportFormatDto::from(format), dto);
        assert_eq!(ExportFormat::from(dto), format);
        assert_eq!(format.word(), word);
        assert_eq!(ExportFormat::parse(word), Some(format));
    }
}
