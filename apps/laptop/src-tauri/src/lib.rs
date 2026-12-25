//! The laptop app root (layer 5, D-APK-2): the Tauri v2 window, the command
//! forwarders and the desktop entry point over the shared shell library
//! `sb-shell-core`.
//!
//! The composition root (`wire()`), the session owner (`service.rs`), the
//! device I/O lanes (`io.rs`), the clock (`clock.rs`) and the app start path
//! (`startup.rs`) live in `sb-shell-core` at layer 4, so the phone shell
//! (PLT-01) shares them instead of copying them. This crate is the thin app
//! root: `commands.rs` forwards the 76 Tauri commands, `main.rs` is the
//! desktop entry, and the re-exports below are the surface `tests/` keeps
//! using.
//!
//! With `--features shell` this crate also builds the window; without it, the
//! library still builds, which is what makes the workspace test job run with
//! no webview.

#![forbid(unsafe_code)]

pub use sb_shell_core::{clock, io, service, startup, wire};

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
pub use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime, wire};

#[cfg(feature = "shell")]
pub mod commands;
