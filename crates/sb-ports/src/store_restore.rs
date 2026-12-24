//! The full-store restore port (BE-72, DATA-10, D-V4-13, D-V4-11).
//!
//! DATA-10 asks for a backup of the ride store that restores into a fresh
//! instance with identical ride ids and summaries and spot-checked identical
//! samples, refusing a document whose schema is newer than the reader knows.
//! The writer is [`StoreExportPort`](crate::StoreExportPort); this is the
//! reader half: one call reads the documented full-store JSON document
//! (`docs/architecture/full-store-export.md`) into a **fresh** data directory.
//!
//! **Fresh instance only.** A store that already holds data is never merged
//! into, overwritten or repaired by this port: the target data directory must
//! be empty (or absent). A document whose `format_version` this build does not
//! know — in particular any version newer than
//! [`FULL_STORE_FORMAT_VERSION`](crate::FULL_STORE_FORMAT_VERSION) — is refused
//! loudly and writes nothing (DATA-10, WKT-02's rule applied to the store
//! dump). Format 1 and format 2 are accepted; a format-1 document restores
//! with the sync sections empty (it carries none).
//!
//! **The port speaks values only.** The document is text and the format is the
//! adapter's business; no serialiser type or file-system path crosses this
//! trait. The credential section carries the keystore reference and the key's
//! last four characters only — a key never exists in the store or the document
//! (D-V4-12, Q41 = a).

use crate::error::PortError;

/// What one successful restore wrote (DATA-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    /// The `format_version` the document itself carried (`1` or `2`). A
    /// format-1 document stays a format-1 document and is reported as such —
    /// it is never relabelled as the current writer's version.
    pub format_version: u32,
    /// How many rides were restored (one per `rides[]` entry, including a
    /// merged duplicate; tombstoned rides are carried by `ride_deletions`
    /// only and are not counted here).
    pub rides: u32,
    /// How many template files were staged and moved into the restored
    /// `<data-dir>/workouts/` folder.
    pub templates: u32,
    /// Whether the store's one settings row was restored from the document.
    pub settings: bool,
    /// How many operational records the document carried that the restore
    /// deliberately skipped (the exclusion rule of
    /// `docs/architecture/full-store-export.md` §9.2: `schema_history` and the
    /// pre-migration backup metadata). A document written by the exporter
    /// carries none, so this is `0`; the field states in the report that the
    /// operational rows are never carried across a restore.
    pub skipped_operational: u32,
}

/// The restore half of the full-store document (BE-72, DATA-10).
///
/// One call restores the documented full-store JSON document (the bytes
/// [`StoreExportPort`](crate::StoreExportPort) produced) into a fresh data
/// directory: the database rows in one transaction and the template files
/// staged and moved into place, with a failure rolling the transaction back
/// and leaving no template file.
pub trait StoreRestorePort {
    /// Restore `document` into the fresh target this adapter owns.
    ///
    /// Refuses a document whose `format_version` this build does not know
    /// (loud [`PortError::Store`], nothing written) and refuses a target data
    /// directory that is not empty (restore is into a fresh instance only).
    /// A corrupt document — a finalisation row whose content hash does not
    /// recompute from the restored record — aborts the whole restore.
    fn restore(&mut self, document: &str) -> Result<RestoreReport, PortError>;
}
