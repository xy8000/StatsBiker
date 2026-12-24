//! The Tauri v2 shell (ADR-0001): composition root, command surface and the
//! one driving adapter the product owns — the clock.
//!
//! It is the only crate that may name `tauri`, and it is the only crate allowed
//! to know *which* adapter is in use. Everything it wires is behind a port, so
//! the wiring is the whole dependency graph in one file: change a line here to
//! swap BLE for the bridge, or the file log for SQLite, and no other crate
//! moves.
//!
//! With `--features shell` this crate also builds the window; without it, it
//! still builds the composition, which is what makes the wiring testable on a
//! machine with no webview.

#![forbid(unsafe_code)]

pub mod clock;
pub mod io;
pub mod service;
pub mod startup;
pub mod wire;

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

pub use clock::{SystemClock, local_backup_stamp, local_date, local_stamp};
pub use service::{Shell, TICK_PERIOD};
pub use wire::{DEFAULT_UPLOAD_BASE_URL, Runtime, wire};

#[cfg(feature = "shell")]
pub mod commands;
