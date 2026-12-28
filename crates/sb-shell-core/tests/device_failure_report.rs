//! PLT-25 (F3): the raw OS text of a failed connect, scan or pair is kept in
//! an Error report — explainable without a terminal — while the athlete reads
//! the vocabulary sentence only. A separate test binary so the error-report
//! directory `OnceLock` is resolved once here.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use sb_shell_core::error_hook;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sb-device-failure-report-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the temp dir is created");
    dir
}

/// PLT-25 / PLT-19: a failed connect leaves a `device-failure-<epoch>.txt`
/// report (kind `report`) carrying the device, the vocabulary reason word and
/// the adapter's own OS text.
#[test]
fn plt25_a_failed_connect_keeps_the_os_text_in_an_error_report() {
    let dir = temp_dir("report");
    let errors = dir.join("errors");
    error_hook::set_error_dir(errors.clone());
    assert_eq!(error_hook::error_dir(), Some(errors.as_path()));

    let raw = "ble: D-Bus error: org.bluez.Error.InProgress";
    assert!(error_hook::record_device_failure(
        "fake-kickr",
        "busyOtherProgram",
        raw
    ));

    let report = std::fs::read_dir(&errors)
        .expect("the error dir exists")
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("device-failure-"))
        })
        .expect("one device-failure report was written");
    let text = std::fs::read_to_string(report.path()).expect("the report is readable");
    assert!(text.contains("kind: report"), "{text}");
    assert!(text.contains("device: fake-kickr"), "{text}");
    assert!(text.contains("reason: busyOtherProgram"), "{text}");
    assert!(text.contains(&format!("detail: {raw}")), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
