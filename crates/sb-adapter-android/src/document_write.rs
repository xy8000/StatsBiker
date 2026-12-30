//! The Android SAF document write (issue 671).
//!
//! [`AndroidDocumentWrite`] is the phone's [`DocumentWritePort`]: the export
//! writer asks it only when the save dialog handed back a `content://…`
//! document URI — a Storage Access Framework destination that is not a
//! filesystem path. The one production bridge ([`crate::jni_bridge::JniDocumentWrite`],
//! Android target only) calls `Documents.writeDocument(uri, bytes)` in the
//! phone's `gen/android` (`app/src/main/java/de/xy8000/statsbiker/Documents.kt`),
//! which writes the bytes with `ContentResolver.openOutputStream(uri)` — the
//! `ContentResolver` route `tauri-plugin-fs` also takes for a `content://`
//! destination.
//!
//! Kotlin answers a status line: `ok:<display name>` (the name the provider
//! lists, which Downloads shows) or `err:<detail>` (the exception class and
//! message, or that no stream could be opened). This module owns the mapping
//! of that line onto the port answer; the provider call itself is exercised on
//! the device only.

use sb_ports::{DocumentWritePort, PortError};

/// The `ok:` status prefix of the Kotlin answer, followed by the document's
/// display name.
const OK_PREFIX: &str = "ok:";

/// The `err:` status prefix of the Kotlin answer, followed by the reason.
const ERR_PREFIX: &str = "err:";

/// What the document write asks of the Android runtime: private to the crate,
/// so the JNI bridge (Android target) and the fake bridge (host tests)
/// implement the same call.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) trait DocumentWriteBridge {
    /// `Documents.writeDocument(uri, bytes)` — the status line `ok:<display
    /// name>` or `err:<detail>`. A bridge with no running activity answers an
    /// `err:` line too, never a phantom success.
    fn write_document(&self, uri: &str, bytes: &[u8]) -> String;
}

/// Map the Kotlin status line onto the document's display name or the reason
/// the write failed.
fn parse_answer(answer: &str) -> Result<String, String> {
    if let Some(name) = answer.strip_prefix(OK_PREFIX) {
        let name = name.trim();
        if !name.is_empty() {
            return Ok(name.to_owned());
        }
    }
    if let Some(detail) = answer.strip_prefix(ERR_PREFIX) {
        return Err(detail.trim().to_owned());
    }
    Err(format!(
        "the Android document bridge answered an unknown status {answer:?}"
    ))
}

/// The SAF document write behind [`DocumentWritePort`] (issue 671).
/// `sb-shell-core` selects it under `cfg(target_os = "android")` only; every
/// other target has no document provider (`NoDocumentWrite`).
pub struct AndroidDocumentWrite {
    bridge: Box<dyn DocumentWriteBridge + Send + Sync>,
}

impl AndroidDocumentWrite {
    /// The production write: the JNI bridge into the Kotlin `Documents` object
    /// of the phone's `gen/android`.
    #[cfg(target_os = "android")]
    pub fn new() -> Self {
        Self {
            bridge: Box::new(crate::jni_bridge::JniDocumentWrite),
        }
    }

    /// A write over a bridge double: the tests run on the host with no device
    /// and no JNI. Never wired by the shell.
    #[cfg(test)]
    fn with_bridge(bridge: impl DocumentWriteBridge + Send + Sync + 'static) -> Self {
        Self {
            bridge: Box::new(bridge),
        }
    }
}

#[cfg(target_os = "android")]
impl Default for AndroidDocumentWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentWritePort for AndroidDocumentWrite {
    fn write_document(&self, uri: &str, bytes: &[u8]) -> Result<String, PortError> {
        parse_answer(&self.bridge.write_document(uri, bytes)).map_err(PortError::ExportWrite)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn the_answer_line_maps_to_the_display_name_or_the_reason() {
        assert_eq!(
            parse_answer("ok:statsbiker-backup-20261230-203150.json").unwrap(),
            "statsbiker-backup-20261230-203150.json"
        );
        assert_eq!(
            parse_answer("err:IOException: openOutputStream: ENOENT").unwrap_err(),
            "IOException: openOutputStream: ENOENT"
        );
        assert!(
            parse_answer("ok:").is_err(),
            "an empty display name is no name"
        );
        assert!(
            parse_answer("ok:   ").is_err(),
            "a blank display name is no name"
        );
        assert!(
            parse_answer("partial")
                .unwrap_err()
                .contains("unknown status"),
            "an unexpected answer is refused, never read as a written document"
        );
    }

    #[test]
    fn a_port_call_reaches_the_one_kotlin_method_with_the_uri_and_the_bytes() {
        type Recorded = Vec<(String, Vec<u8>)>;

        #[derive(Clone)]
        struct Recording {
            calls: Arc<Mutex<Recorded>>,
            answer: String,
        }
        impl DocumentWriteBridge for Recording {
            fn write_document(&self, uri: &str, bytes: &[u8]) -> String {
                self.calls
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push((uri.to_owned(), bytes.to_vec()));
                self.answer.clone()
            }
        }
        let calls = Arc::new(Mutex::new(Vec::new()));
        let write = AndroidDocumentWrite::with_bridge(Recording {
            calls: Arc::clone(&calls),
            answer: "ok:statsbiker-diagnostics-20261230-203150.json".to_owned(),
        });
        let name = write
            .write_document(
                "content://com.android.providers.downloads.documents/document/msf%3A1",
                b"{\"entries\":[]}",
            )
            .expect("the bridge accepts");
        assert_eq!(name, "statsbiker-diagnostics-20261230-203150.json");
        assert_eq!(
            calls
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .as_slice(),
            [(
                "content://com.android.providers.downloads.documents/document/msf%3A1".to_owned(),
                b"{\"entries\":[]}".to_vec()
            )]
        );
    }

    #[test]
    fn a_refused_document_write_answers_the_permanent_export_write_error() {
        struct Refusing;
        impl DocumentWriteBridge for Refusing {
            fn write_document(&self, _uri: &str, _bytes: &[u8]) -> String {
                "err:SecurityException: no permission for the document".to_owned()
            }
        }
        let write = AndroidDocumentWrite::with_bridge(Refusing);
        let error = write
            .write_document("content://x/document/1", b"x")
            .expect_err("the bridge refuses");
        assert!(
            matches!(&error, PortError::ExportWrite(text) if text == "SecurityException: no permission for the document"),
            "the platform's reason reaches the athlete verbatim: {error}"
        );
        assert!(
            error.is_permanent(),
            "a refused document is never retryable"
        );
    }

    /// Issue 671: `sb-shell-core` shares the document write across its command
    /// threads (`Arc<dyn DocumentWritePort + Send + Sync>`), so the adapter
    /// type must be `Send + Sync`; this fails to compile otherwise.
    #[test]
    fn the_document_write_is_send_sync_for_the_shell() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<AndroidDocumentWrite>();
    }
}
