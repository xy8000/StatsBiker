//! Tauri build script. Runs only when the `shell` feature is on, so a machine
//! without the webview libraries or the Android NDK still builds the rest of
//! the workspace.
//!
//! Build scripts do not see `cfg(feature)`: `CARGO_FEATURE_<NAME>` is the only
//! signal, so a `#[cfg(feature = "shell")]` here would compile to nothing and
//! the shell build would lose its generated context.

fn main() {
    if std::env::var_os("CARGO_FEATURE_SHELL").is_some() {
        tauri_build::build();
    }
}
