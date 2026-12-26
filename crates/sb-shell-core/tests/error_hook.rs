//! PLT-25, DSN-09: the Rust capturer end to end — the panic hook, the launch
//! directory `OnceLock` and the `run()` start-error file. A separate test
//! binary so the hook and the directory are installed once here and touch no
//! other test binary's `OnceLock`.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use sb_shell_core::error_hook;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sb-error-hook-it-{tag}-{}-{}",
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

#[test]
fn a_start_error_and_a_real_panic_each_leave_their_report() {
    let dir = temp_dir("hooks");
    let errors = dir.join("errors");
    error_hook::set_error_dir(errors.clone());
    error_hook::install_panic_hook();
    assert_eq!(error_hook::error_dir(), Some(errors.as_path()));

    // The `run()` `Err` path writes `start-error-<epoch>.txt`.
    assert!(error_hook::record_start_error("the window could not open"));
    let start = std::fs::read_dir(&errors)
        .expect("the directory exists")
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("start-error-")
        })
        .expect("a start-error report");
    let text = std::fs::read_to_string(start.path()).expect("the report reads");
    assert!(text.contains("kind: start-error"));
    assert!(text.contains("StatsBiker could not start: the window could not open"));

    // A real panic on a named thread goes through the installed hook (which
    // chains to the previous hook) and writes `rust-panic-<epoch>.txt`.
    let joined = std::thread::Builder::new()
        .name("sb-hook-it".into())
        .spawn(|| {
            let caught = std::panic::catch_unwind(|| panic!("hook boom"));
            caught.is_err()
        })
        .expect("the thread spawns")
        .join();
    assert!(matches!(joined, Ok(true) | Err(_)));

    let panic_report = std::fs::read_dir(&errors)
        .expect("the directory exists")
        .filter_map(|entry| entry.ok())
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("rust-panic-")
        })
        .expect("a rust-panic report");
    let text = std::fs::read_to_string(panic_report.path()).expect("the report reads");
    assert!(text.contains("kind: rust-panic"));
    assert!(text.contains("thread: sb-hook-it"));
    assert!(text.contains("message: hook boom"));
    assert!(text.contains("location: "));

    let _ = std::fs::remove_dir_all(&dir);
}
