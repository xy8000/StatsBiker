//! BE-73 — the backup document's file adapter (DATA-10): atomic write through
//! the export writer's helper, plain read, no partial file on failure.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use sb_adapter_export::BackupFiles;
use sb_ports::{BackupFilesPort, PortError};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-backup-files-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("the temp dir is created");
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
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

#[test]
fn a_backup_document_round_trips_through_the_atomic_write_and_the_read() {
    let dir = TempDir::new("round-trip");
    let target = dir.path().join("statsbiker-backup-20261216-180512.json");
    let files = BackupFiles::new();
    let document = "{\"format_version\":2}\n";

    let written = files
        .write_document(target.to_str().unwrap(), document)
        .expect("the backup writes");
    assert_eq!(written.file_name, "statsbiker-backup-20261216-180512.json");
    assert_eq!(written.byte_count, document.len() as u64);
    assert_eq!(written.place, target.to_str().unwrap());
    assert_eq!(fs::read(&target).unwrap(), document.as_bytes());
    assert_eq!(
        dir.entries(),
        vec!["statsbiker-backup-20261216-180512.json"]
    );

    let read = files.read_document(target.to_str().unwrap()).unwrap();
    assert_eq!(read, document);
}

#[test]
fn a_second_write_replaces_the_whole_file_and_leaves_no_temp_file_beside_it() {
    let dir = TempDir::new("replace");
    let target = dir.path().join("backup.json");
    let files = BackupFiles::new();
    files
        .write_document(target.to_str().unwrap(), "first")
        .unwrap();
    files
        .write_document(target.to_str().unwrap(), "the longer second document")
        .unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"the longer second document");
    assert_eq!(dir.entries(), vec!["backup.json"]);
}

#[test]
fn a_failed_write_is_permanent_and_leaves_no_partial_file() {
    let dir = TempDir::new("failed");
    let files = BackupFiles::new();

    // A missing parent directory, a directory as the destination and an empty
    // path are all permanent write errors.
    let missing = dir.path().join("absent").join("backup.json");
    let error = files
        .write_document(missing.to_str().unwrap(), "{}")
        .expect_err("a missing directory is refused");
    assert!(matches!(error, PortError::ExportWrite(_)));
    assert!(error.is_permanent());

    let error = files
        .write_document(dir.path().to_str().unwrap(), "{}")
        .expect_err("a directory destination is refused");
    assert!(matches!(error, PortError::ExportWrite(_)));
    assert!(error.is_permanent());

    let error = files
        .write_document("", "{}")
        .expect_err("an empty path is refused");
    assert!(matches!(error, PortError::ExportWrite(_)));
    assert!(error.is_permanent());

    assert!(dir.entries().is_empty(), "no temp or partial file is left");
}

#[test]
fn an_unreadable_source_is_the_permanent_backup_file_error() {
    let dir = TempDir::new("read");
    let files = BackupFiles::new();
    let missing = dir.path().join("absent.json");
    let error = files
        .read_document(missing.to_str().unwrap())
        .expect_err("a missing file is refused");
    assert!(matches!(error, PortError::BackupFile(_)));
    assert!(error.is_permanent());
    assert!(error.to_string().contains("could not read the backup file"));

    let error = files
        .read_document("")
        .expect_err("an empty path is refused");
    assert!(matches!(error, PortError::BackupFile(_)));
    assert!(error.to_string().contains("empty"));
}
