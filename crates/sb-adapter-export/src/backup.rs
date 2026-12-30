//! The [`BackupFilesPort`] adapter (BE-73, DATA-10): the backup document's
//! atomic write over the export writer's helper and the plain file read.
//!
//! The write is exactly the export write of BE-38: [`write_export_file`]
//! puts the bytes into a fresh temp file in the destination's own directory,
//! syncs it and renames it over the target; a failed write removes the temp
//! file and leaves no partial file, and the error is the permanent
//! [`PortError::ExportWrite`]. The read is a plain UTF-8 file read; a missing,
//! unreadable or non-text source is the permanent [`PortError::BackupFile`].
//!
//! A backup destination the phone's save dialog answered is an Android SAF
//! document URI (`content://…`, issue 671), not a filesystem path: the adapter
//! built with [`BackupFiles::with_documents`] writes it through the platform's
//! [`DocumentWritePort`], exactly like every other export.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use sb_ports::{BackupFilesPort, DocumentWritePort, PortError, WrittenBackup};

use crate::write::{write_export_file, write_export_file_via};

/// The [`BackupFilesPort`] adapter: the atomic export write, plus the Android
/// SAF document destination when the shell hands the phone's document write in.
#[derive(Clone, Default)]
pub struct BackupFiles {
    documents: Option<Arc<dyn DocumentWritePort + Send + Sync>>,
}

impl BackupFiles {
    /// The path-only adapter: the atomic export write beside the target.
    pub const fn new() -> Self {
        Self { documents: None }
    }

    /// The adapter that also writes an Android SAF document destination
    /// (`content://…`, issue 671) through `documents` — on the phone the JNI
    /// bridge into `Documents.kt`, selected by `sb-shell-core`.
    pub fn with_documents(documents: Arc<dyn DocumentWritePort + Send + Sync>) -> Self {
        Self {
            documents: Some(documents),
        }
    }
}

impl BackupFilesPort for BackupFiles {
    fn write_document(
        &self,
        destination_path: &str,
        document: &str,
    ) -> Result<WrittenBackup, PortError> {
        let destination = Path::new(destination_path);
        let written = match self.documents.as_deref() {
            Some(documents) => write_export_file_via(destination, document.as_bytes(), documents)?,
            None => write_export_file(destination, document.as_bytes())?,
        };
        Ok(WrittenBackup {
            file_name: written.file_name,
            byte_count: written.byte_count,
            place: written.place,
        })
    }

    fn read_document(&self, source_path: &str) -> Result<String, PortError> {
        if source_path.is_empty() {
            return Err(PortError::BackupFile(
                "the backup source path is empty".to_owned(),
            ));
        }
        fs::read_to_string(source_path)
            .map_err(|error| PortError::BackupFile(format!("{source_path}: {error}")))
    }
}
