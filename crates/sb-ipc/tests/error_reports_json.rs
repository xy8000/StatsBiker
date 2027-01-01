//! The error-report diagnostics contract (PLT-25, DSN-09 Error reports surface): golden JSON for `ErrorReportDto` and `ErrorReportsDto` (empty and
//! populated), the mapping from the `sb-app` view, the kind vocabulary and
//! the negative contract — a report carries the kind word, the timestamp and
//! the text only, never a file-system path, a credential or ride data.
//!
//! No `std::fs` here — arch rule R5 scans test code too, so the golden files
//! are read with `include_str!`.

use sb_app::ErrorReport;
use sb_ipc::{
    BootFailureDto, BootPhaseDto, ErrorReportDto, ErrorReportsDto, error_report_dto,
    error_reports_dto,
};

const REPORT_GOLDEN: &str = include_str!("golden/error_report_dto.json");
const REPORTS_GOLDEN: &str = include_str!("golden/error_reports_dto.json");

fn assert_golden(actual: serde_json::Value, golden_str: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden_str).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn panic_report() -> ErrorReport {
    ErrorReport {
        file_name: "rust-panic-1798284737000.txt".to_owned(),
        kind: "rust-panic",
        timestamp_ms: Some(1_798_284_737_000),
        text: "kind: rust-panic\ntimestamp: 1798284737000\nthread: main\n\
               location: crates/sb-shell-core/src/lib.rs:42:17\nmessage: boom\n"
            .to_owned(),
    }
}

fn launch_log() -> ErrorReport {
    ErrorReport {
        file_name: "launch.log".to_owned(),
        kind: "launch",
        timestamp_ms: None,
        text: "1798284700000 launch pid=1 version=0.1.19\n".to_owned(),
    }
}

#[test]
fn error_report_dto_golden() {
    let dto = error_report_dto(&panic_report());
    assert_eq!(
        dto,
        ErrorReportDto {
            file_name: "rust-panic-1798284737000.txt".to_owned(),
            kind: "rust-panic",
            timestamp_ms: Some(1_798_284_737_000),
            text: panic_report().text,
        }
    );
    assert_golden(
        serde_json::to_value(&dto).expect("the DTO serialises"),
        REPORT_GOLDEN,
    );
}

#[test]
fn error_reports_dto_golden() {
    let empty = error_reports_dto(&[]);
    assert_eq!(empty, ErrorReportsDto { reports: vec![] });
    assert_eq!(
        serde_json::to_value(&empty).expect("the DTO serialises"),
        serde_json::json!({ "reports": [] })
    );

    let dto = error_reports_dto(&[panic_report(), launch_log()]);
    assert_eq!(dto.reports.len(), 2);
    assert_eq!(dto.reports[1].kind, "launch");
    assert_eq!(dto.reports[1].timestamp_ms, None);
    assert_golden(
        serde_json::to_value(&dto).expect("the DTO serialises"),
        REPORTS_GOLDEN,
    );
}

/// PLT-25, DSN-09: the failed-start payload the app shell's `boot()` sends to
/// `record_boot_failure` travels camelCase and round-trips unchanged — the
/// command's argument is exactly this JSON shape.
#[test]
fn boot_failure_dto_travels_camel_case_from_the_ui() {
    let wire = serde_json::json!({
        "message": "the start did not finish within 20000 ms — capabilities did not answer",
        "action": "capabilities",
        "route": "home",
        "version": "0.1.25",
        "time": "2026-12-29T10:58:06.370Z",
        "phases": [
            { "name": "js-boot-entry", "atMs": 420 },
            { "name": "capabilities asked", "atMs": 440 },
            { "name": "deadline-fired", "atMs": 20440 }
        ]
    });
    let dto: BootFailureDto =
        serde_json::from_value(wire.clone()).expect("the UI payload deserialises");
    assert_eq!(dto.action, "capabilities");
    assert_eq!(
        dto.phases[2],
        BootPhaseDto {
            name: "deadline-fired".to_owned(),
            at_ms: 20_440,
        }
    );
    // An old six-field payload still deserialises: the error-context fields
    // default to `None`.
    assert_eq!(dto.retryable, None);
    assert_eq!(dto.reason, None);
    assert_eq!(dto.copy_key, None);
    assert_eq!(dto.boot_attempts, None);
    assert_eq!(dto.boot_elapsed_ms, None);

    let mut expected = wire;
    expected["retryable"] = serde_json::Value::Null;
    expected["reason"] = serde_json::Value::Null;
    expected["copyKey"] = serde_json::Value::Null;
    expected["bootAttempts"] = serde_json::Value::Null;
    expected["bootElapsedMs"] = serde_json::Value::Null;
    assert_eq!(serde_json::to_value(&dto).expect("serialises"), expected);
}

/// Issue 756: the error context the UI sends travels camelCase and round-trips
/// unchanged — retryable, reason, copyKey, bootAttempts and bootElapsedMs.
#[test]
fn boot_failure_dto_carries_the_optional_error_context() {
    let wire = serde_json::json!({
        "message": "the store is still opening — another StatsBiker window may be using it",
        "action": "capabilities",
        "route": "home",
        "version": "0.1.31",
        "time": "2027-01-01T14:15:08.968Z",
        "phases": [{ "name": "js-boot-entry", "atMs": 123 }],
        "retryable": true,
        "reason": "storeStillOpening",
        "copyKey": "app.error.stillOpening",
        "bootAttempts": 4,
        "bootElapsedMs": 24890
    });
    let dto: BootFailureDto =
        serde_json::from_value(wire.clone()).expect("the UI payload deserialises");
    assert_eq!(dto.retryable, Some(true));
    assert_eq!(dto.reason.as_deref(), Some("storeStillOpening"));
    assert_eq!(dto.copy_key.as_deref(), Some("app.error.stillOpening"));
    assert_eq!(dto.boot_attempts, Some(4));
    assert_eq!(dto.boot_elapsed_ms, Some(24_890));
    assert_eq!(serde_json::to_value(&dto).expect("serialises"), wire);
}

#[test]
fn the_report_dto_carries_only_file_name_kind_timestamp_and_text() {
    let value = serde_json::to_value(error_report_dto(&panic_report())).expect("serialises");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["fileName", "kind", "text", "timestampMs"]);
    // The file name is an identity only — never a directory or a full path —
    // and the report text travels verbatim.
    assert_eq!(
        value["fileName"].as_str().expect("a string"),
        "rust-panic-1798284737000.txt"
    );
    assert!(!value["fileName"].as_str().expect("a string").contains('/'));
    assert!(
        value["text"]
            .as_str()
            .expect("a string")
            .contains("message: boom")
    );
}
