//! The full-store dump port (BE-43, DATA-12, Q34 = a).
//!
//! v0.2 ships when "every stored record is serialisable into a documented
//! format". Q34 = a puts that behind a small, **read-only** port: one call
//! renders the whole store — every SQLite table of `<data-dir>/statsbiker.db`
//! and the template files of `<data-dir>/workouts/` — into one documented JSON
//! document with a `format_version`, in a deterministic order.
//!
//! **No restore, no delete, no network.** v0.2 only *reads* the store out; the
//! restore half (DATA-10) is v0.4, and there is no shell command and no UI
//! action for this port (a button whose file nobody can restore would be the
//! lie DSN-06 refused to draw).
//!
//! **The document is text.** The format is the adapter's business: the port
//! returns the rendered JSON document as a `String` and names no serialiser
//! type, exactly as a port speaks domain values only. The format — every
//! section, every field, the deterministic order — is specified in
//! `docs/architecture/full-store-export.md`.

use crate::error::PortError;

/// The `format_version` of the documented full-store JSON document
/// (`docs/architecture/full-store-export.md`, BE-43, DATA-12). A document a
/// later build writes under a new shape carries a new number; a reader never
/// guesses at a version it does not know (the WKT-02 rule, applied to the
/// store dump).
///
/// Format 1 (BE-43, v0.2) covered migrations 1–19. Format 2 (BE-71, D-V4-13,
/// DATA-12/DATA-10) keeps every v1 section and adds the sync tables
/// (`sync_switches`, `sync_queue`, `ride_sync_state`, `ride_sync_conflicts`,
/// `ride_sync_conflict_fields`, `sync_audit_log`, `sync_credentials`,
/// `sync_remote_checks`). A reader refuses a newer version and accepts 1 and 2;
/// a format-1 document is never silently relabelled as 2.
pub const FULL_STORE_FORMAT_VERSION: u32 = 2;

/// The read-only full-store dump port (BE-43, DATA-12, Q34 = a).
///
/// One call renders the complete store as the documented full-store JSON
/// document: `format_version`, the settings (max HR and retention policy
/// included), source priority, remembered devices, planned entries and the
/// library seeder, every ride (header, plan snapshot, devices and roles,
/// interventions, samples, gaps, connection log, finalisation and HR-zone
/// times), the merge rows, the deletion tombstones and the raw template files
/// of `<data-dir>/workouts/`.
pub trait StoreExportPort {
    /// Render the whole store as the documented full-store JSON document.
    ///
    /// **Read-only:** the call changes nothing — no row is written, deleted or
    /// updated, no template file is touched, nothing leaves the machine. The
    /// same store state always yields the same bytes: every section has a
    /// fixed order, so two dumps of an unchanged store are byte-identical.
    fn export_store(&self) -> Result<String, PortError>;
}
