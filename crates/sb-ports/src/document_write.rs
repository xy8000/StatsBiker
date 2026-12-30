//! The Android Storage Access Framework document write (issue 671).
//!
//! Android's save dialog (`pick_export_destination`) does not answer a
//! filesystem path: the Storage Access Framework creates the document inside a
//! `DocumentsProvider` (on the phone `com.android.providers.downloads.documents`,
//! the Downloads folder) and hands back its `content://…` document URI. Such a
//! URI is not a directory — no temp file can be created beside it and there is
//! nothing to `rename` — so the shared export writer never treats it as a path
//! (`sb_adapter_export::write::is_document_destination`): the bytes go into the
//! document through the provider.
//!
//! The port is the one Android edge of that write: on the phone it is the JNI
//! bridge into `Documents.writeDocument` in the `gen/android` project
//! (`app/src/main/java/de/xy8000/statsbiker/Documents.kt`), which writes with
//! `ContentResolver.openOutputStream(uri)` — the same `ContentResolver` route
//! `tauri-plugin-fs` takes for its own `content://` writes. Every other target
//! has no document provider and refuses the URI (`NoDocumentWrite` in
//! `sb-shell-core`), so a `content://` destination is never written as a file.

use crate::error::PortError;

/// Write export bytes into an Android SAF document the save dialog created.
pub trait DocumentWritePort {
    /// Write `bytes` into the document at `uri` (a `content://…` document URI)
    /// and answer the document's display name — the name the provider lists
    /// and Downloads shows — or [`PortError::ExportWrite`] carrying the
    /// platform's own reason when the provider refused the write.
    ///
    /// Permanent on failure: a provider that refused the document cannot take
    /// the same bytes on a retry.
    fn write_document(&self, uri: &str, bytes: &[u8]) -> Result<String, PortError>;
}
