//! The error-report port (PLT-25, DSN-09 diagnostics error-report surface).
//!
//! The app writes what killed it into `<data-dir>/errors/` — the Kotlin
//! `SbApplication`/`MainActivity` writer, the Rust panic hook and the
//! `run()` start-error path all land there. Reading those files back into
//! Diagnostics and deleting them on an explicit operator action is a port, as
//! every other file access is: the use case in `sb-app` sorts, caps and
//! formats; the adapter in `sb-adapter-export` owns the directory layout and
//! the file names.
//!
//! The port speaks no path and no file system: it answers the reports the
//! error-report directory holds, writes one report and deletes them.

use crate::error::PortError;

/// The kind word of the launch breadcrumb (`launch.log`, one appended line
/// per process start: `<epoch-ms> launch pid=<pid> version=<versionName>`).
pub const ERROR_KIND_LAUNCH: &str = "launch";
/// The kind word of a Kotlin uncaught-exception report
/// (`android-<epoch>-<thread>.txt`).
pub const ERROR_KIND_ANDROID: &str = "android-crash";
/// The kind word of a `MainActivity.onCreate` failure before the first frame
/// (`kotlin-init-<epoch>.txt`).
pub const ERROR_KIND_KOTLIN_INIT: &str = "kotlin-init";
/// The kind word of a Rust panic report (`rust-panic-<epoch>.txt`).
pub const ERROR_KIND_RUST_PANIC: &str = "rust-panic";
/// The kind word of a `sb_shell_core::run` `Err` report
/// (`start-error-<epoch>.txt`).
pub const ERROR_KIND_START_ERROR: &str = "start-error";
/// The kind word of a `.txt` report whose name matches none of the writers
/// above.
pub const ERROR_KIND_REPORT: &str = "report";

/// One report file as the adapter read it: the file's name, the kind word its
/// name carries, the timestamp the name (or, for `launch.log`, the newest
/// breadcrumb line) carries, and the report's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorReportFile {
    /// The file's name inside the error-report directory.
    pub file_name: String,
    /// One of the `CRASH_KIND_*` words.
    pub kind: &'static str,
    /// The epoch milliseconds the file name (or the breadcrumb line) carries;
    /// `None` when no timestamp could be read.
    pub timestamp_ms: Option<u64>,
    /// The report's text (the adapter caps each read at 256 KB).
    pub text: String,
}

/// The error-report directory behind the Diagnostics crash section (PLT-25, DSN-09).
///
/// The use case (`sb_app::error_reports`) orders the answer newest first, caps
/// it and never sees a path; the adapter (`sb_adapter_export::ErrorReports`)
/// implements this over the directory the writers use.
pub trait ErrorReportPort {
    /// Every report file the error-report directory holds, in no particular order.
    /// A missing directory is an empty list, never an error.
    fn reports(&self) -> Result<Vec<ErrorReportFile>, PortError>;

    /// Delete every report file in the error-report directory (the explicit
    /// `ErrorReports löschen` operator action). Idempotent; a missing
    /// directory is a no-op.
    fn clear(&self) -> Result<(), PortError>;

    /// Write one report file `<stem>-<epoch_ms>.txt` holding `text` into the
    /// error-report directory — the writer the crash capturers and the
    /// failed-start record share — prune the directory to the ten-file /
    /// 256 KB cap (oldest first) and answer the file's name. `stem` is the
    /// report kind word (`start-error`, `rust-panic`, …); the adapter owns the
    /// file-name shape and the directory layout.
    fn write_report(&self, stem: &str, epoch_ms: u64, text: &str) -> Result<String, PortError>;
}
