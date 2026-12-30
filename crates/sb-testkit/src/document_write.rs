//! The Android SAF document-write double (issue 671).
//!
//! The shell's `cargo test -p sb-shell-core` suite drives the `content://`
//! export branch over this double: every `write_document(uri, bytes)` call is
//! recorded with the exact URI and the exact bytes the shell handed over, and
//! the double answers either a display name (accepted) or a refusal.

use std::sync::{Arc, Mutex, MutexGuard};

use sb_ports::{DocumentWritePort, PortError};

/// One recorded `write_document` call: the document URI and the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentWriteCall {
    pub uri: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
struct State {
    calls: Vec<DocumentWriteCall>,
    answer: Result<String, String>,
}

/// An in-memory `DocumentWritePort` double. Clones share the same record, so a
/// test keeps a handle while the shell owns the port.
#[derive(Debug, Clone)]
pub struct FakeDocumentWrite {
    state: Arc<Mutex<State>>,
}

impl FakeDocumentWrite {
    fn with_answer(answer: Result<String, String>) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                calls: Vec::new(),
                answer,
            })),
        }
    }

    /// A double that accepts every document write and answers `display_name`
    /// as the document's name (the name the provider lists).
    pub fn accepting(display_name: impl Into<String>) -> Self {
        Self::with_answer(Ok(display_name.into()))
    }

    /// A double that refuses every document write with `reason` (the platform
    /// text an `ExportWrite` carries).
    pub fn refusing(reason: impl Into<String>) -> Self {
        Self::with_answer(Err(reason.into()))
    }

    fn locked(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Every `write_document(uri, bytes)` call the shell made, in order.
    pub fn calls(&self) -> Vec<DocumentWriteCall> {
        self.locked().calls.clone()
    }
}

impl DocumentWritePort for FakeDocumentWrite {
    fn write_document(&self, uri: &str, bytes: &[u8]) -> Result<String, PortError> {
        let mut state = self.locked();
        state.calls.push(DocumentWriteCall {
            uri: uri.to_owned(),
            bytes: bytes.to_vec(),
        });
        state.answer.clone().map_err(PortError::ExportWrite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_records_the_uri_and_the_bytes_and_answers_its_name() {
        let handle = FakeDocumentWrite::accepting("statsbiker-diagnostics.json");
        let port = handle.clone();
        let name = port
            .write_document(
                "content://com.android.providers.downloads.documents/document/msf%3A1",
                b"{\"a\":1}",
            )
            .expect("the double accepts");
        assert_eq!(name, "statsbiker-diagnostics.json");
        assert_eq!(
            handle.calls(),
            [DocumentWriteCall {
                uri: "content://com.android.providers.downloads.documents/document/msf%3A1"
                    .to_owned(),
                bytes: b"{\"a\":1}".to_vec(),
            }]
        );
    }

    #[test]
    fn a_refusing_double_answers_the_permanent_export_write_error() {
        let port = FakeDocumentWrite::refusing("IOException: no stream");
        let error = port
            .write_document("content://x/document/1", b"x")
            .expect_err("the double refuses");
        assert!(matches!(&error, PortError::ExportWrite(text) if text == "IOException: no stream"));
        assert!(
            error.is_permanent(),
            "a refused document is never retryable"
        );
    }
}
