//! RC-05 — the ride detail and export contract: golden JSON per new type, the
//! five HR-zone time bands (Q35 = b), the save-dialog filename rule (Q32 = c)
//! and the negative contract (no load/NP/IF/TSS, no export job or progress
//! type).
//!
//! Every golden file is the exact JSON the UI receives: an added, renamed or
//! dropped field fails the test. No `std::fs` here — arch rule R5 scans test
//! code too, so the files are read with `include_str!`.

use sb_ipc::{ExportFormatDto, ExportPreviewDto, ExportResultDto, HrZoneTimeDto};

const HR_ZONE_TIME_GOLDEN: &str = include_str!("golden/hr_zone_time_dto.json");
const EXPORT_FORMAT_GOLDEN: &str = include_str!("golden/export_format_dto.json");
const EXPORT_PREVIEW_GOLDEN: &str = include_str!("golden/export_preview_dto.json");
const EXPORT_RESULT_GOLDEN: &str = include_str!("golden/export_result_dto.json");
const SUMMARY_GOLDEN: &str = include_str!("golden/summary_dto.json");
const GENERATED_TS: &str = include_str!("../../../ui/src/ipc.generated.ts");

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

fn format_word(format: ExportFormatDto) -> &'static str {
    match format {
        ExportFormatDto::Fit => "fit",
        ExportFormatDto::Tcx => "tcx",
        ExportFormatDto::Csv => "csv",
    }
}

/// The third band (70–80 % of 185 bpm) of the ride's five-band HR-zone
/// time block: the bounds, time and per-mille share the block prints, so the
/// UI does no zone arithmetic.
fn hr_zone_row() -> HrZoneTimeDto {
    HrZoneTimeDto {
        index: 3,
        low_percent: 70,
        high_percent: 80,
        low_bpm: 130,
        high_bpm: 148,
        duration_ms: 420_000,
        share_permille: 368,
    }
}

/// The export choice state's preview for a 50:00 planned ride at 225 W
/// (DSN-11's contents line): format, duration, samples, laps, FTP, HR max
/// and the save dialog's suggested file name.
fn preview(format: ExportFormatDto) -> ExportPreviewDto {
    ExportPreviewDto {
        format,
        duration_ms: 3_000_000,
        sample_count: 2_997,
        interval_count: 6,
        ftp_w: 225,
        max_hr_bpm: Some(185),
        suggested_file_name: format!("2026-12-16_1800_sweet-spot-60.{}", format_word(format)),
    }
}

fn result() -> ExportResultDto {
    ExportResultDto {
        format: ExportFormatDto::Fit,
        file_name: "2026-12-16_1800_sweet-spot-60.fit".into(),
        byte_count: 48_213,
        sample_count: 2_997,
        place: "/home/athlete/Downloads/2026-12-16_1800_sweet-spot-60.fit".into(),
    }
}

// --- golden JSON per new type -----------------------------------------------

#[test]
fn hr_zone_time_dto_golden() {
    assert_golden(
        serde_json::to_value(hr_zone_row()).unwrap(),
        HR_ZONE_TIME_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(hr_zone_row()).unwrap()),
        [
            "durationMs",
            "highBpm",
            "highPercent",
            "index",
            "lowBpm",
            "lowPercent",
            "sharePermille"
        ]
    );
}

#[test]
fn export_format_dto_golden() {
    assert_golden(
        serde_json::to_value(ExportFormatDto::Fit).unwrap(),
        EXPORT_FORMAT_GOLDEN,
    );
}

#[test]
fn export_preview_dto_golden() {
    assert_golden(
        serde_json::to_value(preview(ExportFormatDto::Fit)).unwrap(),
        EXPORT_PREVIEW_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(preview(ExportFormatDto::Fit)).unwrap()),
        [
            "durationMs",
            "format",
            "ftpW",
            "intervalCount",
            "maxHrBpm",
            "sampleCount",
            "suggestedFileName"
        ]
    );
}

#[test]
fn export_result_dto_golden() {
    assert_golden(
        serde_json::to_value(result()).unwrap(),
        EXPORT_RESULT_GOLDEN,
    );
    assert_eq!(
        sorted_keys(&serde_json::to_value(result()).unwrap()),
        ["byteCount", "fileName", "format", "place", "sampleCount"]
    );
}

// --- ExportFormatDto: the three lower-case words ----------------------------

#[test]
fn export_format_dto_is_the_three_lowercase_words() {
    assert_eq!(serde_json::to_value(ExportFormatDto::Fit).unwrap(), "fit");
    assert_eq!(serde_json::to_value(ExportFormatDto::Tcx).unwrap(), "tcx");
    assert_eq!(serde_json::to_value(ExportFormatDto::Csv).unwrap(), "csv");
    // The words round-trip: the shell's export commands (BE-38) deserialize
    // the same word the UI sends.
    for (format, word) in [
        (ExportFormatDto::Fit, "fit"),
        (ExportFormatDto::Tcx, "tcx"),
        (ExportFormatDto::Csv, "csv"),
    ] {
        let parsed: ExportFormatDto = serde_json::from_value(serde_json::json!(word)).unwrap();
        assert_eq!(parsed, format);
    }
    assert!(
        serde_json::from_value::<ExportFormatDto>(serde_json::json!("gpx")).is_err(),
        "gpx is outside the contract"
    );
}

// --- the filename rule (Q32 = c) -------------------------------------------

#[test]
fn suggested_file_name_follows_the_rule_and_differs_per_format() {
    let names: Vec<String> = [
        ExportFormatDto::Fit,
        ExportFormatDto::Tcx,
        ExportFormatDto::Csv,
    ]
    .into_iter()
    .map(|format| preview(format).suggested_file_name)
    .collect();

    for (name, extension) in names.iter().zip(["fit", "tcx", "csv"]) {
        // `YYYY-MM-DD_HHMM_<workout-slug>.<fit|tcx|csv>`
        assert!(name.starts_with("2026-12-16_1800_"), "{name}");
        assert!(name.ends_with(&format!(".{extension}")), "{name}");
        let stem = name
            .strip_suffix(&format!(".{extension}"))
            .expect("one extension");
        let slug = stem
            .strip_prefix("2026-12-16_1800_")
            .expect("date and time prefix");
        assert!(!slug.is_empty(), "the workout slug is present: {name}");
        assert!(
            slug.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
            "the slug is lower-case kebab: {name}"
        );
        assert!(!slug.contains(' '), "no whitespace in the suggested name");
        assert_eq!(
            name.matches('.').count(),
            1,
            "the extension is the one dot: {name}"
        );
    }

    // One name per format: the dialog's default changes with the selected
    // format while the ride part stays the same.
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 3, "the suggested name differs per format");
    assert_eq!(names[0].strip_suffix(".fit"), names[1].strip_suffix(".tcx"));
    assert_eq!(names[0].strip_suffix(".fit"), names[2].strip_suffix(".csv"));
}

#[test]
fn the_preview_contents_line_carries_the_export_counts_and_snapshot() {
    let json = serde_json::to_value(preview(ExportFormatDto::Fit)).unwrap();
    assert_eq!(json["format"], "fit");
    assert_eq!(json["durationMs"], 3_000_000);
    assert_eq!(json["sampleCount"], 2_997);
    assert_eq!(json["intervalCount"], 6);
    assert_eq!(json["ftpW"], 225);
    assert_eq!(json["maxHrBpm"], 185);

    // A ride with no max HR carries null — the contents line omits the HR
    // max part instead of inventing a value.
    let mut without_hr = preview(ExportFormatDto::Csv);
    without_hr.max_hr_bpm = None;
    let json = serde_json::to_value(without_hr).unwrap();
    assert!(json["maxHrBpm"].is_null());
}

// --- the five-band HR-zone time block (Q35 = b) -----------------------------

#[test]
fn the_ride_detail_carries_five_hr_zone_bands_with_bounds_and_time() {
    let summary: serde_json::Value = serde_json::from_str(SUMMARY_GOLDEN).unwrap();
    let bands = summary["hrZoneTimes"].as_array().unwrap();
    assert_eq!(bands.len(), 5, "five bands when the ride carried a max HR");

    let expected_percents = [(50u64, 60u64), (60, 70), (70, 80), (80, 90), (90, 100)];
    let mut total_ms = 0u64;
    let mut total_share = 0u64;
    for (i, (band, (low_percent, high_percent))) in bands.iter().zip(expected_percents).enumerate()
    {
        assert_eq!(
            sorted_keys(band),
            [
                "durationMs",
                "highBpm",
                "highPercent",
                "index",
                "lowBpm",
                "lowPercent",
                "sharePermille"
            ]
        );
        assert_eq!(band["index"], (i + 1) as u64, "index 1..5");
        assert_eq!(band["lowPercent"], low_percent);
        assert_eq!(band["highPercent"], high_percent);
        let low_bpm = band["lowBpm"].as_u64().unwrap();
        let high_bpm = band["highBpm"].as_u64().unwrap();
        assert!(low_bpm < high_bpm, "a band has a bpm range: {band}");
        assert!(band["durationMs"].as_u64().is_some(), "time is a number");
        assert!(
            band["sharePermille"].as_u64().is_some(),
            "Q35 = b: every band carries its per-mille share as a number: {band}"
        );
        // The band bounds are derived from the ride's own max HR, so the UI
        // does no zone arithmetic: band 1 starts at 50 % of it, band 5 ends
        // exactly at it.
        let max_hr = summary["maxHrBpm"].as_u64().unwrap();
        assert_eq!(low_bpm, (max_hr * low_percent).div_ceil(100), "band {i}");
        assert_eq!(high_bpm, (max_hr * high_percent + 50) / 100, "band {i}");
        total_ms += band["durationMs"].as_u64().unwrap();
        total_share += band["sharePermille"].as_u64().unwrap();
    }
    assert_eq!(
        total_share, 1_000,
        "Q35 = b (issue 548): the five band shares add up to exactly 1 000"
    );
    assert_eq!(
        bands[4]["highBpm"].as_u64().unwrap(),
        summary["maxHrBpm"].as_u64().unwrap(),
        "the top band ends at the stored max HR"
    );
    assert!(
        total_ms <= summary["durationMs"].as_u64().unwrap(),
        "the band times never exceed the ride (samples below 50 % are in no band)"
    );

    // The max HR source is the ride's own word — measured or estimated,
    // never a default.
    assert!(matches!(
        summary["maxHrSource"].as_str(),
        Some("measured" | "estimated")
    ));
    assert!(!summary["maxHrSource"].is_null());
}

#[test]
fn the_summary_golden_carries_the_snapshot_and_export_counts() {
    let summary: serde_json::Value = serde_json::from_str(SUMMARY_GOLDEN).unwrap();
    assert_eq!(summary["workoutName"], "Sweet Spot 60");
    assert_eq!(summary["baseFtpW"], 225);
    assert_eq!(summary["startScaleN"], 0);
    assert_eq!(summary["stepCount"], 0);
    assert_eq!(summary["effectiveFtpW"], 225);
    assert_eq!(summary["maxHrBpm"], 185);
    assert_eq!(summary["maxHrSource"], "measured");
    assert_eq!(summary["zoneModel"], "zone model Z1–Z7 v1");
    assert_eq!(summary["planChecksum"], "fnv1a64:0123456789abcdef");
    // The resolved export series (1 Hz over 1 200 s) — not the raw two-device
    // row count, which would be twice as large.
    assert_eq!(summary["sampleCount"], 1_200);
    assert_eq!(summary["durationMs"], 1_200_000);
    assert_eq!(summary["sampleCount"], 1_200, "one sample per second");
}

// --- Q32 = c: no export job and no progress type ----------------------------

#[test]
fn there_is_no_export_job_or_progress_type() {
    assert!(
        !GENERATED_TS.contains("ExportJob"),
        "Q32 = c: no export job type exists"
    );
    assert!(
        !GENERATED_TS.contains("ExportProgress"),
        "Q32 = c: no export progress type exists"
    );
    // The preview and the result are the whole export contract: no job id, no
    // percentage, no cancel token and no share/show-in-folder field.
    for (value, _name) in [
        (
            serde_json::to_value(preview(ExportFormatDto::Fit)).unwrap(),
            "preview",
        ),
        (serde_json::to_value(result()).unwrap(), "result"),
    ] {
        for key in sorted_keys(&value) {
            let lower = key.to_ascii_lowercase();
            for forbidden in [
                "job",
                "progress",
                "percent",
                "cancel",
                "share",
                "folder",
                "directory",
            ] {
                assert!(
                    !lower.contains(forbidden),
                    "Q32 = c: {forbidden} leaked into the export contract: {key}"
                );
            }
        }
    }
}

// --- Q18 = a, DATA-14: no load, no NP/IF/TSS -------------------------------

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

#[test]
fn the_ride_detail_and_export_contract_carries_no_load_and_no_np_if_tss() {
    let summary: serde_json::Value = serde_json::from_str(SUMMARY_GOLDEN).unwrap();
    let preview = serde_json::to_value(preview(ExportFormatDto::Fit)).unwrap();
    let result = serde_json::to_value(result()).unwrap();
    let mut keys = Vec::new();
    collect_keys(&summary, &mut keys);
    collect_keys(&preview, &mut keys);
    collect_keys(&result, &mut keys);
    assert!(keys.len() > 60, "the sweep walked the whole contract");

    for key in &keys {
        let lower = key.to_ascii_lowercase();
        // `uploads` is the ride's upload-facts list (RC-10, SYNC-01) — an
        // upload, not a training-load figure. Every other key containing
        // "load" still fails this gate.
        if lower != "uploads" {
            assert!(
                !lower.contains("load"),
                "Q18 = a: a load field leaked into the contract: {key}"
            );
        }
        assert!(
            !lower.contains("gap"),
            "no gap list belongs in the detail/export contract: {key}"
        );
        assert!(
            !matches!(
                lower.as_str(),
                "np" | "if"
                    | "tss"
                    | "normalizedpower"
                    | "normalisedpower"
                    | "intensityfactor"
                    | "variabilityindex"
            ),
            "DATA-14: the app does not compute NP/IF/TSS: {key}"
        );
    }
}
