//! The default (no `shell` feature) phone binary is a stub: there is no window
//! without `--features shell`, and it says so on stderr and exits 0. Running
//! it here is its one automated check — and it gives the coverage job a
//! measured path through `apps/phone/src-tauri/src/main.rs` (Coveralls diff
//! coverage on a new app root otherwise sees only unexecuted binary lines).
//!
//! The real window entry (`main` with `--features shell`) is the Android
//! mobile entry point: it is proven by the `tauri shell (sb-shell-phone)` and
//! `android (check)` / `android (apk, aarch64)` jobs, not by a desktop run.

use std::process::Command;

#[test]
fn default_build_binary_explains_there_is_no_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_sb-shell-phone"))
        .output()
        .expect("run the phone binary");
    assert!(
        output.status.success(),
        "the default-build phone binary must exit 0, got {:?}",
        output.status
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("built without --features shell"),
        "the default-build phone binary must explain why there is no window, stderr: {stderr:?}"
    );
}
