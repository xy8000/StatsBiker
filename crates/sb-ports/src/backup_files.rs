//! The backup document's file edge (BE-73, DATA-10).
//!
//! DATA-10 writes the documented full-store JSON document to a path the
//! operator chose (the existing save dialog) and restores one from a path the
//! operator chose. The dump itself is [`StoreExportPort`](crate::StoreExportPort)
//! and the restore is [`StoreRestorePort`](crate::StoreRestorePort); this small
//! port is the file read and the atomic file write beside them, so the use
//! cases of `sb-app` name no `std::fs` and no `std::path` (R5) and still own
//! the flow.
//!
//! **The write is atomic** (the export writer's rule, Q32 = c): the bytes go
//! to a fresh temp file in the destination's own directory, are synced and
//! then renamed over the target; a failed write removes the temp file and
//! leaves neither a partial file nor a changed previous file. Every write
//! failure is the permanent [`PortError::ExportWrite`]; an unreadable source
//! file is the permanent [`PortError::BackupFile`].
//!
//! The document is text and the format is the store adapter's business. The
//! credential section carries the keystore reference and the last four
//! characters only — the file never carries a key (D-V4-12, Q41 = a).

use crate::error::PortError;

/// What one atomic backup write reports: the file's name (the last component
/// of `place`), its size in bytes and the full path written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenBackup {
    /// The file's name, the last component of `place`.
    pub file_name: String,
    /// The file's size in bytes, exactly the document's length.
    pub byte_count: u64,
    /// The full path actually written: the destination the operator chose.
    pub place: String,
}

/// The file edge of the backup and restore use cases (BE-73, DATA-10).
pub trait BackupFilesPort {
    /// Write `document` atomically to `destination_path` — a temp file in the
    /// destination's own directory, synced, then renamed over the target. A
    /// failed write removes the temp file and leaves no partial file.
    fn write_document(
        &self,
        destination_path: &str,
        document: &str,
    ) -> Result<WrittenBackup, PortError>;

    /// Read the backup document at `source_path` as text. A missing or
    /// unreadable file is a permanent [`PortError::BackupFile`]; no byte is
    /// written and no other file is touched.
    fn read_document(&self, source_path: &str) -> Result<String, PortError>;
}
