//! The phone (Android) app root (layer 5, D-APK-2, BE-90): the Tauri v2
//! mobile entry point over the shared shell library `sb-shell-core`.
//!
//! The composition root (`wire()`), the session owner (`service.rs`), the
//! device I/O lanes (`io.rs`), the clock (`clock.rs`), the app start path
//! (`startup.rs`), the Tauri command surface (`commands.rs`) and the one
//! `run<R: tauri::Runtime>(context)` builder live in `sb-shell-core` at
//! layer 4, so the phone and the laptop share them instead of copying them
//! (PLT-01, NFR-56). This crate is the thin app root: [`run`] supplies this
//! app's own `tauri::generate_context!()` (the macro reads this crate's
//! `tauri.conf.json`, D-APK-3) and carries the `mobile_entry_point` the
//! Android build calls (`lib.rs` becomes a `cdylib`/`staticlib` for it);
//! `main.rs` is the desktop-shaped entry for a local `cargo tauri dev` preview.
//!
//! With `--features shell` this crate builds the window; without it, the
//! library still builds, which is what makes the workspace test job run with
//! no webview and no Android toolchain.

#![forbid(unsafe_code)]

/// The shared shell library this app root is built on (layer 4, BE-88, BE-89,
/// D-APK-2): the composition root (`wire()`), the session owner (`service.rs`),
/// the device I/O lanes (`io.rs`), the clock (`clock.rs`), the app start path
/// (`startup.rs`), the Tauri command surface (`commands.rs`) and the one
/// `run<R: tauri::Runtime>(context)` builder. Re-exported so the phone crate's
/// public surface names the shared shell, as the laptop root does.
pub use sb_shell_core;

/// Start the phone shell (BE-90, D-APK-2/D-APK-3): this app root's own
/// `tauri::generate_context!()` — the macro resolves `tauri.conf.json` from
/// this crate's directory — handed to the shared builder in `sb-shell-core`.
///
/// `#[cfg_attr(mobile, …)]` is the entry point Tauri's mobile build needs
/// from the library (`start_app`, called from the generated Android activity);
/// on a desktop preview build `main.rs` calls the same function.
#[cfg(feature = "shell")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `generate_context!()` is generic over the runtime; both the Android
    // WebView and the desktop preview run on Tauri's Wry runtime.
    let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    if let Err(error) = sb_shell_core::run(context) {
        // PLT-10, DSN-09: write `errors/start-error-<epoch>.txt` before
        // the process ends (a silent no-op while `setup` never resolved the
        // data directory).
        sb_shell_core::error_hook::record_start_error(&error.to_string());
        eprintln!("StatsBiker could not start: {error}");
        std::process::exit(1);
    }
}
