//! The diagnostics report entry vocabulary (BE-78, PLT-10, DEV-10).
//!
//! The diagnostics read answers a set of facts — the build, the schema, the
//! storage health, the capability rows, the connection-log entry and the sync
//! summary when a destination is configured. `export_diagnostics` renders that
//! one fact list as JSON or as plain text, and DEV-10's parity rule holds by
//! construction: both formats render the same entries, each an `entry` word
//! with its ordered `(key, value)` fields, so neither export can omit an entry
//! the other contains.
//!
//! The use case builds the list (`sb_app::diagnostics::report_entries`); the
//! export adapter renders it (`sb-adapter-export::diagnostics`). This crate
//! owns the neutral shape both sides name, as it owns the other port
//! vocabulary.

/// One entry of the diagnostics report (BE-78, DEV-10): an entry word (e.g.
/// `build`, `schema`, `storage`, `capability`, `connection_log`,
/// `cluster_advert`, `cluster_reach`, `cluster_link`, `cluster_event`,
/// `cluster_frame`, `cluster_note`, `sync`) and its ordered `(key, value)`
/// fields. Every value is the canonical string the export prints; an absent
/// value is the empty string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsReportEntry {
    /// The entry word (`build`, `schema`, `storage`, `capability`,
    /// `connection_log`, `sync`, `sync_switch` or `sync_queue`).
    pub entry: &'static str,
    /// The entry's ordered fields: `(key, value)` pairs, the same in both
    /// export formats.
    pub fields: Vec<(&'static str, String)>,
}

/// One [`DiagnosticsReportEntry`] (BE-78, DEV-10): the entry word and its
/// ordered fields.
pub fn diagnostics_report_entry(
    entry: &'static str,
    fields: Vec<(&'static str, String)>,
) -> DiagnosticsReportEntry {
    DiagnosticsReportEntry { entry, fields }
}
