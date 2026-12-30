//! Issue 671 — the Android SAF export destination: a `content://…` document
//! URI the phone's save dialog answered is written through the platform's
//! `DocumentWritePort`, never as a filesystem path, and the desktop path write
//! stays untouched.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sb_adapter_export::{
    BackupFiles, Format, export, is_document_destination, write_export_file, write_export_file_via,
    write_export_via,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, ExportModel, RideDevice, RideHeader, RideId, RideRecord,
    StartModeSource, Watt, ride_export,
};
use sb_ports::{BackupFilesPort, DocumentWritePort, PortError};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// The Download URI the phone's save dialog answered in issue #671.
const DOWNLOAD_URI: &str =
    "content://com.android.providers.downloads.documents/document/msf%3A1000000291";

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-export-document-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .expect("the temp dir is readable")
            .map(|entry| {
                entry
                    .expect("a readable entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One recorded `write_document` call: the document URI and the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DocumentCall {
    uri: String,
    bytes: Vec<u8>,
}

/// The `DocumentWritePort` double of this test file: records every call and
/// answers either the display name or a refusal.
#[derive(Clone)]
struct RecordingDocuments {
    calls: Arc<Mutex<Vec<DocumentCall>>>,
    answer: Result<String, String>,
}

impl RecordingDocuments {
    fn accepting(display_name: &str) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            answer: Ok(display_name.to_owned()),
        }
    }

    fn refusing(reason: &str) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            answer: Err(reason.to_owned()),
        }
    }

    fn calls(&self) -> Vec<DocumentCall> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl DocumentWritePort for RecordingDocuments {
    fn write_document(&self, uri: &str, bytes: &[u8]) -> Result<String, PortError> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(DocumentCall {
                uri: uri.to_owned(),
                bytes: bytes.to_vec(),
            });
        self.answer.clone().map_err(PortError::ExportWrite)
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn model() -> ExportModel {
    let header = RideHeader::at_start(
        RideId::new("ride-1797444000000").unwrap(),
        1_797_444_000_000,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::HeartRate],
    )]);
    let record = RideRecord {
        header,
        interventions: Vec::new(),
        samples: Vec::new(),
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };
    ride_export(&record)
}

#[test]
fn only_a_content_uri_is_a_document_destination() {
    assert!(is_document_destination(Path::new(DOWNLOAD_URI)));
    assert!(!is_document_destination(Path::new(
        "/storage/emulated/0/Download/statsbiker.json"
    )));
    assert!(!is_document_destination(Path::new("relative.json")));
    assert!(!is_document_destination(Path::new("")));
}

/// Issue 671: the URI the Android save dialog answered is handed to the
/// document port verbatim with the rendered bytes; the written state carries
/// the provider's display name, the byte count and the URI as `place`.
#[test]
fn a_content_uri_goes_to_the_document_port_with_the_exact_bytes() {
    let documents = RecordingDocuments::accepting("statsbiker-diagnostics-20261230-203150.json");
    let written = write_export_file_via(Path::new(DOWNLOAD_URI), b"{\"entries\":[]}", &documents)
        .expect("the document write answers");
    assert_eq!(
        documents.calls(),
        [DocumentCall {
            uri: DOWNLOAD_URI.to_owned(),
            bytes: b"{\"entries\":[]}".to_vec(),
        }],
        "the exact URI and bytes reach the provider"
    );
    assert_eq!(
        written.file_name,
        "statsbiker-diagnostics-20261230-203150.json"
    );
    assert_eq!(written.byte_count, 14);
    assert_eq!(
        written.place, DOWNLOAD_URI,
        "the destination the athlete chose"
    );
}

/// Issue 671: a plain path never reaches the document port — the desktop
/// atomic write (temp file + rename) stays the one path write.
#[test]
fn a_filesystem_path_is_written_atomically_and_never_reaches_the_document_port() {
    let dir = TempDir::new("path");
    let destination = dir.path().join("ride.csv");
    let documents = RecordingDocuments::accepting("ignored.json");
    let bytes = export(&model(), Format::Csv).expect("csv renders");
    let written = write_export_file_via(&destination, &bytes, &documents).expect("the path writes");
    assert_eq!(fs::read(&destination).expect("the file is there"), bytes);
    assert!(
        documents.calls().is_empty(),
        "a path never asks the provider"
    );
    assert_eq!(written.file_name, "ride.csv");
    assert_eq!(written.place, destination.to_string_lossy());
    assert_eq!(dir.entries(), ["ride.csv"], "no temp file stays behind");
}

/// Issue 671: the ride export renders its bytes and sends them to the
/// document port for a `content://` destination.
#[test]
fn write_export_via_renders_and_hands_a_content_uri_to_the_document_port() {
    let model = model();
    let documents = RecordingDocuments::accepting("ride.csv");
    let written = write_export_via(&model, Format::Csv, Path::new(DOWNLOAD_URI), &documents)
        .expect("the document write answers");
    let expected = export(&model, Format::Csv).expect("csv renders");
    assert_eq!(
        documents.calls(),
        [DocumentCall {
            uri: DOWNLOAD_URI.to_owned(),
            bytes: expected.clone(),
        }]
    );
    assert_eq!(written.byte_count, expected.len() as u64);
}

/// Issue 671: a `content://` destination is refused by the path write — the
/// URI is never treated as a directory, and nothing is created.
#[test]
fn the_path_write_refuses_a_content_uri_and_creates_nothing() {
    let error = write_export_file(Path::new(DOWNLOAD_URI), b"x").expect_err("the URI is refused");
    assert!(
        matches!(&error, PortError::ExportWrite(text) if text.contains("document URI")),
        "the refusal names the document URI: {error}"
    );
    assert!(error.is_permanent(), "a document URI is never retryable");
    let bare = write_export_file(Path::new("content://provider/document/1"), b"x")
        .expect_err("every content URI is refused");
    assert!(matches!(&bare, PortError::ExportWrite(_)));
}

/// Issue 671: the provider's refusal reaches the caller as the permanent
/// `ExportWrite` error, never a silent success.
#[test]
fn a_refused_document_write_answers_the_export_write_error() {
    let documents = RecordingDocuments::refusing("SecurityException: no permission");
    let error = write_export_file_via(Path::new(DOWNLOAD_URI), b"x", &documents)
        .expect_err("the provider refused");
    assert!(
        matches!(&error, PortError::ExportWrite(text) if text == "SecurityException: no permission")
    );
    assert!(error.is_permanent());
    assert_eq!(documents.calls().len(), 1, "the write was attempted once");
}

/// Issue 671: the backup export shares the branch — with the document port it
/// writes a `content://` destination through the provider, and without it the
/// URI is refused like any other path write.
#[test]
fn the_backup_write_carries_a_content_uri_to_the_document_port() {
    let documents = Arc::new(RecordingDocuments::accepting(
        "statsbiker-backup-20261230-203150.json",
    ));
    let files = BackupFiles::with_documents(documents.clone());
    let written = files
        .write_document(DOWNLOAD_URI, "{\"format_version\":3}")
        .expect("the document write answers");
    assert_eq!(
        documents.calls(),
        [DocumentCall {
            uri: DOWNLOAD_URI.to_owned(),
            bytes: b"{\"format_version\":3}".to_vec(),
        }]
    );
    assert_eq!(written.file_name, "statsbiker-backup-20261230-203150.json");
    assert_eq!(written.byte_count, 20);
    assert_eq!(written.place, DOWNLOAD_URI);

    let path_only = BackupFiles::new();
    let refused = path_only
        .write_document(DOWNLOAD_URI, "{}")
        .expect_err("the path-only adapter refuses the URI");
    assert!(matches!(&refused, PortError::ExportWrite(text) if text.contains("document URI")));
}
