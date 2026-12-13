//! Tauri build script. Runs only when the `shell` feature is on, so a machine
//! without webkit2gtk still builds the rest of the workspace.

fn main() {
    if std::env::var_os("CARGO_FEATURE_SHELL").is_some() {
        tauri_build::build();
    }
}
