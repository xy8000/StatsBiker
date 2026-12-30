//! The export file write (BE-38, Q32 = c, DATA-05): render the export and
//! write it synchronously to exactly the path the athlete chose.
//!
//! Q32 = c replaces the fixed `<data-dir>/exports/` destination with the
//! native OS save dialog: the shell passes the chosen path in and this module
//! writes it. There is no job, no progress and no cancel-while-writing — a
//! single ride export writes in milliseconds — and the write is **atomic**:
//!
//! 1. the bytes go to a fresh temp file in the destination's own directory
//!    (same filesystem, so the following rename is atomic and a partial file
//!    never carries the destination's name);
//! 2. the temp file is flushed and its bytes synced;
//! 3. `rename` moves it over the destination, replacing a previous export of
//!    the same name in one step.
//!
//! A failed write removes the temp file before it returns the error, so
//! nothing is left behind — neither a temp file nor a partial destination — and
//! a previous export at that path stays whole. Every failure is
//! [`PortError::ExportWrite`] (permanent: the same path cannot succeed on a
//! retry), never a silent success.
//!
//! **Android SAF destinations (issue 671).** Android's save dialog does not
//! answer a filesystem path: the Storage Access Framework creates the document
//! inside a `DocumentsProvider` and hands back its `content://…` document URI.
//! Such a URI is not a directory — there is no temp file to create beside it
//! and nothing to rename — so it is never written as a path
//! ([`write_export_file`] refuses it): [`write_export_file_via`] sends it to
//! the platform's [`DocumentWritePort`] (on the phone the `ContentResolver`
//! write of `Documents.kt`), where the provider owns the document. The desktop
//! path write above is untouched.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sb_domain::ExportModel;
use sb_ports::{DocumentWritePort, PortError};

use crate::{Format, export};

/// The scheme of an Android docs-provider document destination (issue 671):
/// the save dialog answers such a URI instead of a filesystem path.
pub const DOCUMENT_SCHEME: &str = "content://";

/// Per-process counter that makes every temp file name unique beside a
/// concurrent export of the same target.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Is `destination` an Android SAF document URI (`content://…`, issue 671)
/// instead of a filesystem path?
///
/// The save dialog on the phone answers
/// `content://com.android.providers.downloads.documents/document/…`; no path
/// operation may be applied to it.
pub fn is_document_destination(destination: &Path) -> bool {
    destination
        .as_os_str()
        .to_str()
        .is_some_and(|text| text.starts_with(DOCUMENT_SCHEME))
}

/// What one written export reports back to the shell (the fields of the
/// RC-05 written state without the format word): the file's name — the last
/// component of `place` —, its size in bytes and the full path written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenExport {
    /// The file's name, the last component of `place`.
    pub file_name: String,
    /// The file's size in bytes, exactly the rendered export's length.
    pub byte_count: u64,
    /// The full path actually written: the destination the athlete chose.
    pub place: String,
}

/// Render `model` in `format` and write the bytes atomically to `destination`
/// (BE-38, Q32 = c).
///
/// `destination` is the path the athlete chose — the athlete may rename the
/// dialog's suggested default — and the file is written to exactly that path:
/// a temp file in its directory, then a rename over it.
pub fn write_export(
    model: &ExportModel,
    format: Format,
    destination: &Path,
) -> Result<WrittenExport, PortError> {
    let bytes = export(model, format)?;
    write_export_file(destination, &bytes)
}

/// Render `model` in `format` and write the bytes to `destination`: an
/// Android SAF document URI (`content://…`, issue 671) goes through
/// `documents`, every other destination through the atomic path write of
/// [`write_export`].
pub fn write_export_via(
    model: &ExportModel,
    format: Format,
    destination: &Path,
    documents: &dyn DocumentWritePort,
) -> Result<WrittenExport, PortError> {
    let bytes = export(model, format)?;
    write_export_file_via(destination, &bytes, documents)
}

/// Write `bytes` to `destination` (issue 671): an Android SAF document URI
/// (`content://…`) is written through `documents` — the provider owns the
/// document and there is no directory to create a temp file in — and every
/// other destination is the atomic path write of [`write_export_file`].
///
/// The document branch answers the provider's display name as `file_name` and
/// the URI itself as `place` (the destination the athlete chose); the byte
/// count is the rendered export's length, exactly as on the path branch.
pub fn write_export_file_via(
    destination: &Path,
    bytes: &[u8],
    documents: &dyn DocumentWritePort,
) -> Result<WrittenExport, PortError> {
    if !is_document_destination(destination) {
        return write_export_file(destination, bytes);
    }
    let uri = destination
        .as_os_str()
        .to_str()
        .ok_or_else(|| PortError::ExportWrite("the document URI is not valid UTF-8".to_owned()))?;
    let file_name = documents.write_document(uri, bytes)?;
    Ok(WrittenExport {
        file_name,
        byte_count: bytes.len() as u64,
        place: uri.to_owned(),
    })
}

/// Write `bytes` atomically to `destination` (BE-38, Q32 = c).
///
/// The temp file lives in the destination's own directory and is renamed over
/// the target on success; on any failure it is removed and the destination is
/// untouched. An empty path, a path with no file name, a destination that is
/// a directory, a missing or unwritable directory and a failed rename are
/// [`PortError::ExportWrite`]. An Android document URI (`content://…`) is
/// refused here: it is no filesystem path ([`write_export_file_via`] writes it
/// through the document port, issue 671).
pub fn write_export_file(destination: &Path, bytes: &[u8]) -> Result<WrittenExport, PortError> {
    if is_document_destination(destination) {
        return Err(PortError::ExportWrite(format!(
            "{} is an Android document URI, not a filesystem path",
            destination.display()
        )));
    }
    let place = full_path(destination)?;
    let file_name = file_name_of(destination)?;
    if destination.is_dir() {
        return Err(PortError::ExportWrite(format!(
            "{} is a directory, not a file",
            place.display()
        )));
    }
    let directory = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let (temp_path, mut file) = create_temp_file(directory, &file_name)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written {
        let _ = fs::remove_file(&temp_path);
        return Err(PortError::ExportWrite(format!(
            "could not write {}: {error}",
            temp_path.display()
        )));
    }
    if let Err(error) = fs::rename(&temp_path, destination) {
        let _ = fs::remove_file(&temp_path);
        return Err(PortError::ExportWrite(format!(
            "could not move the export into {}: {error}",
            place.display()
        )));
    }
    let place_text = place.to_str().ok_or_else(|| {
        PortError::ExportWrite("the destination path is not valid UTF-8".to_owned())
    })?;
    Ok(WrittenExport {
        file_name,
        byte_count: bytes.len() as u64,
        place: place_text.to_owned(),
    })
}

/// The full path written: an absolute destination as given (never resolved
/// through a symlink — `place` is the path the athlete chose), a relative one
/// joined onto the current directory.
fn full_path(destination: &Path) -> Result<PathBuf, PortError> {
    if destination.as_os_str().is_empty() {
        return Err(PortError::ExportWrite(
            "the destination path is empty".to_owned(),
        ));
    }
    if destination.is_absolute() {
        Ok(destination.to_path_buf())
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(destination))
            .map_err(|error| {
                PortError::ExportWrite(format!("could not resolve the destination path: {error}"))
            })
    }
}

/// The destination's last path component, the file name a written export
/// reports.
fn file_name_of(destination: &Path) -> Result<String, PortError> {
    destination
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            PortError::ExportWrite(format!("{} has no file name", destination.display()))
        })
}

/// Create a fresh, uniquely named temp file beside the destination. A name
/// that already exists (a concurrent export, a stale temp file) is skipped
/// and the next counter value tried; any other error — most often a missing
/// or read-only directory — is the permanent [`PortError::ExportWrite`].
fn create_temp_file(directory: &Path, file_name: &str) -> Result<(PathBuf, File), PortError> {
    const ATTEMPTS: u32 = 16;
    for _ in 0..ATTEMPTS {
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_path = directory.join(format!(
            ".{file_name}.sb-export-{}-{counter}.tmp",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => return Ok((temp_path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(PortError::ExportWrite(format!(
                    "could not create a temp file in {}: {error}",
                    directory.display()
                )));
            }
        }
    }
    Err(PortError::ExportWrite(format!(
        "could not create a temp file in {} after {ATTEMPTS} attempts",
        directory.display()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_path_and_a_path_without_a_file_name_are_refused() {
        let empty = write_export_file(Path::new(""), b"x").unwrap_err();
        assert!(matches!(empty, PortError::ExportWrite(_)));
        assert!(empty.is_permanent(), "an empty path is never retryable");
        let directory_only = write_export_file(Path::new("/"), b"x").unwrap_err();
        assert!(matches!(directory_only, PortError::ExportWrite(_)));
    }
}
