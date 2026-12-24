//! The [`BackupFilesPort`] adapter (BE-73, DATA-10): the backup document's
//! atomic write over the export writer's helper and the plain file read.
//!
//! The write is exactly the export write of BE-38: [`write_export_file`]
//! puts the bytes into a fresh temp file in the destination's own directory,
//! syncs it and renames it over the target; a failed write removes the temp
//! file and leaves no partial file, and the error is the permanent
//! [`PortError::ExportWrite`]. The read is a plain UTF-8 file read; a missing,
//! unreadable or non-text source is the permanent [`PortError::BackupFile`].

use std::fs;
use std::path::Path;

use sb_ports::{BackupFilesPort, PortError, WrittenBackup};

use crate::write::write_export_file;

/// The [`BackupFilesPort`] adapter: one value, no state.
#[derive(Debug, Clone, Copy, Default)]
pub struct BackupFiles;

impl BackupFiles {
    /// The one adapter value.
    pub const fn new() -> Self {
        Self
    }
}

impl BackupFilesPort for BackupFiles {
    fn write_document(
        &self,
        destination_path: &str,
        document: &str,
    ) -> Result<WrittenBackup, PortError> {
        let written = write_export_file(Path::new(destination_path), document.as_bytes())?;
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
