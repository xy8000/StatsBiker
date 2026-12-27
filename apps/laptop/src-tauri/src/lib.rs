//! The laptop app root (layer 5, D-APK-2): the Tauri v2 window over the shared
//! shell library `sb-shell-core`.
//!
//! The composition root (`wire()`), the session owner (`service.rs`), the
//! device I/O lanes (`io.rs`), the clock (`clock.rs`), the app start path
//! (`startup.rs`), the Tauri command forwarders (`commands.rs`) and the one
//! `run(context)` builder live in `sb-shell-core` at layer 4, so the phone
//! shell (PLT-01) shares them instead of copying them. This crate is the thin
//! app root: [`run`] supplies this app's `tauri::generate_context!()` (the
//! macro reads this crate's `tauri.conf.json`, D-APK-3), `main.rs` is the
//! desktop entry, and the re-exports below are the surface `tests/` keeps
//! using.
//!
//! With `--features shell` this crate also builds the window; without it, the
//! library still builds, which is what makes the workspace test job run with
//! no webview.

#![forbid(unsafe_code)]

pub use sb_shell_core::{clock, cluster, io, service, startup, wire};

/// The UI contract this runtime exposes. Re-exported so the shell's public
/// surface names the same types the commands return, in every build.
pub use sb_app::{
    PreRideView, SessionSettings, SessionSnapshot, SessionState, WorkoutFlow, WorkoutLibrary,
};
pub use sb_ipc::{
    BackupResultDto, CapabilitiesDto, ErrorDto, ExportFormatDto, ExportPreviewDto, ExportResultDto,
    HistoryDto, HistoryQueryDto, HomeDto, PairedDto, PlanDto, PreRideDto, RestoreResultDto,
    SaveSettingsDto, SessionStateDto, SummaryDto, SyncAuditDto, SyncCredentialDto, SyncQueueRowDto,
    SyncStatusDto, SyncSwitchesDto, WorkoutLibraryDto,
};

pub use sb_shell_core::clock::{SystemClock, local_backup_stamp, local_date, local_stamp};
pub use sb_shell_core::service::{Shell, TICK_PERIOD};
pub use sb_shell_core::wire::{DEFAULT_GARMIN_BASE_URL, DEFAULT_UPLOAD_BASE_URL, Runtime, wire};

/// Start the laptop window (BE-89, D-APK-3): this app root's own
/// `tauri::generate_context!()` — the macro resolves `tauri.conf.json` from
/// this crate's directory — handed to the shared builder in `sb-shell-core`.
/// `main.rs` is the desktop entry; `#[cfg_attr(mobile, …)]` is the entry point
/// Tauri's mobile build needs from the library.
#[cfg(all(feature = "shell", not(target_os = "android")))]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // `generate_context!()` is generic over the runtime; the laptop runs on
    // Tauri's Wry runtime.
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
