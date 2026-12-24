//! BE-73 — the backup and restore use cases (DATA-10): the suggested file
//! name, the atomic backup through the two ports, the version-first refusal of
//! a newer document and the fresh-target ride count. Pure use-case tests over
//! in-memory doubles; no file, no clock, no reader.

use std::cell::RefCell;

use sb_app::{
    AppError, backup_store, restore_into_fresh, restore_report_from, restore_report_from_document,
    restore_target_rides, suggested_backup_file_name,
};
use sb_domain::{
    CalendarDate, ControlMode, DeviceId, EndedBy, ExportStamp, InterventionKind, Metric, Millis,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{
    BackupFilesPort, PortError, RestoreReport, RideLogPort, StoreExportPort, StoreRestorePort,
    WrittenBackup,
};
use sb_testkit::InMemoryLog;

const V2_DOCUMENT: &str = r#"{"format_version":2,"rides":[{"ride_id":"a"},{"ride_id":"b","nested":{"list":[1,2,3]}}],"settings":{"ftp_w":200}}"#;

#[derive(Default)]
struct FakeFiles {
    document: RefCell<Option<String>>,
    writes: RefCell<Vec<(String, String)>>,
}

impl BackupFilesPort for FakeFiles {
    fn write_document(
        &self,
        destination_path: &str,
        document: &str,
    ) -> Result<WrittenBackup, PortError> {
        self.writes
            .borrow_mut()
            .push((destination_path.to_owned(), document.to_owned()));
        Ok(WrittenBackup {
            file_name: "statsbiker-backup-20261216-180512.json".to_owned(),
            byte_count: document.len() as u64,
            place: destination_path.to_owned(),
        })
    }

    fn read_document(&self, source_path: &str) -> Result<String, PortError> {
        if source_path == "missing.json" {
            return Err(PortError::BackupFile("missing.json: not found".to_owned()));
        }
        self.document
            .borrow()
            .clone()
            .ok_or_else(|| PortError::BackupFile("no document in the double".to_owned()))
    }
}

struct FakeExport {
    document: Result<String, PortError>,
}

impl FakeExport {
    fn ok(document: &str) -> Self {
        Self {
            document: Ok(document.to_owned()),
        }
    }

    fn failing() -> Self {
        Self {
            document: Err(PortError::Store("the dump failed".to_owned())),
        }
    }
}

impl StoreExportPort for FakeExport {
    fn export_store(&self) -> Result<String, PortError> {
        self.document.clone()
    }
}

struct FakeRestore {
    calls: RefCell<Vec<String>>,
    outcome: Result<RestoreReport, PortError>,
}

impl FakeRestore {
    fn new(outcome: Result<RestoreReport, PortError>) -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            outcome,
        }
    }
}

impl StoreRestorePort for FakeRestore {
    fn restore(&mut self, document: &str) -> Result<RestoreReport, PortError> {
        self.calls.borrow_mut().push(document.to_owned());
        self.outcome.clone()
    }
}

fn stamp(second: u8) -> ExportStamp {
    let date = CalendarDate::new(2026, 12, 16).unwrap();
    ExportStamp::with_second(date, 18, 5, second).unwrap()
}

#[test]
fn the_suggested_backup_name_is_the_stamp_as_yyyymmdd_hhmmss() {
    assert_eq!(
        suggested_backup_file_name(stamp(12)),
        "statsbiker-backup-20261216-180512.json"
    );
    assert_eq!(
        suggested_backup_file_name(
            ExportStamp::new(CalendarDate::new(2026, 1, 2).unwrap(), 3, 4).unwrap()
        ),
        "statsbiker-backup-20260102-030400.json"
    );
}

#[test]
fn backup_store_dumps_through_the_port_and_writes_the_document_atomically() {
    let export = FakeExport::ok(V2_DOCUMENT);
    let files = FakeFiles::default();
    let written = backup_store(&export, &files, "/home/athlete/backup.json").unwrap();
    assert_eq!(written.file_name, "statsbiker-backup-20261216-180512.json");
    assert_eq!(written.byte_count, V2_DOCUMENT.len() as u64);
    assert_eq!(written.format_version, 2);
    assert_eq!(written.ride_count, 2);
    assert_eq!(written.place, "/home/athlete/backup.json");
    let writes = files.writes.borrow();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].0, "/home/athlete/backup.json");
    assert_eq!(writes[0].1, V2_DOCUMENT);
}

#[test]
fn backup_store_refuses_a_newer_document_before_writing_anything() {
    let export = FakeExport::ok(r#"{"format_version":3,"rides":[]}"#);
    let files = FakeFiles::default();
    let error = backup_store(&export, &files, "/home/athlete/backup.json").unwrap_err();
    assert!(matches!(
        error,
        AppError::BackupFormatUnsupported {
            found: 3,
            supported: 2
        }
    ));
    assert!(!error.is_retryable());
    assert!(files.writes.borrow().is_empty());
}

#[test]
fn backup_store_propagates_a_failed_dump_without_writing() {
    let export = FakeExport::failing();
    let files = FakeFiles::default();
    let error = backup_store(&export, &files, "/home/athlete/backup.json").unwrap_err();
    assert!(matches!(error, AppError::Port(PortError::Store(_))));
    assert!(!error.is_retryable());
    assert!(files.writes.borrow().is_empty());
}

#[test]
fn restore_report_from_document_validates_the_format_version_first() {
    // A newer version is refused non-retryably before its other sections are
    // read — even when the rest of the document is a shape this build does
    // not know.
    let newer = r#"{"format_version":3,"rides":"not even an array"}"#;
    let error = restore_report_from_document(newer).unwrap_err();
    assert!(matches!(
        error,
        AppError::BackupFormatUnsupported {
            found: 3,
            supported: 2
        }
    ));
    assert!(!error.is_retryable());
    assert!(error.to_string().contains("format version 3"));
    assert!(error.to_string().contains("newer"));
    assert!(error.to_string().contains("update the app"));

    // The version may sit behind other fields; it is still validated before
    // the rides section is counted.
    let later = r#"{"rides":"wrong","format_version":4}"#;
    let error = restore_report_from_document(later).unwrap_err();
    assert!(matches!(
        error,
        AppError::BackupFormatUnsupported { found: 4, .. }
    ));

    // An unsupported older/zero version is refused too, never read as the
    // nearest known version.
    let zero = restore_report_from_document(r#"{"format_version":0,"rides":[]}"#).unwrap_err();
    assert!(matches!(
        zero,
        AppError::BackupFormatUnsupported { found: 0, .. }
    ));

    // Format 1 and 2 are accepted; the rides count is the top-level array.
    let v1 =
        restore_report_from_document(r#"{"format_version":1,"rides":[{"id":"a"}],"templates":[]}"#)
            .unwrap();
    assert_eq!(
        v1,
        sb_app::BackupFacts {
            format_version: 1,
            rides: 1
        }
    );
    let v2 = restore_report_from_document(V2_DOCUMENT).unwrap();
    assert_eq!(
        v2,
        sb_app::BackupFacts {
            format_version: 2,
            rides: 2
        }
    );
    let empty = restore_report_from_document(r#"{"format_version":2,"rides":[]}"#).unwrap();
    assert_eq!(empty.rides, 0);
    // Escaped quotes and escaped backslashes inside strings do not end a
    // string early; a number version before the rides array is fine; null and
    // boolean values are skipped.
    let escaped = restore_report_from_document(
        r#"{"format_version":2,"note":"a \" } ] \\","flag":false,"ok":true,"none":null,"rides":[1]}"#,
    )
    .unwrap();
    assert_eq!(escaped.rides, 1);
}

#[test]
fn restore_report_from_document_refuses_malformed_documents() {
    for bad in [
        "",
        "[]",
        "{}",
        "{\"rides\":[]}",
        "{\"format_version\":2}",
        "{\"format_version\":2,\"rides\":{}}",
        "{\"format_version\":2,\"rides\":[}",
        "{\"format_version\":2,\"rides\":[],}",
        "{\"format_version\":\"2\",\"rides\":[]}",
        "{\"format_version\":-1,\"rides\":[]}",
        "{\"format_version\":2,\"rides\":[]} trailing",
        "{\"format_version\":2,\"rides\":[] x}",
        "{\"format_version\":2,\"note\":tru,\"rides\":[]}",
        "{\"format_version\":2,\"note\":x,\"rides\":[]}",
        "{\"format_version\":2,\"note\":\"unterminated,\"rides\":[]}",
        "{\"format_version\":2,\"note\":\"a\\",
        "{\"format_version\":2,\"note\":[1,2,\"rides\":[]}",
        "{\"format_version\":2, 3:4}",
        "{\"format_version\" 2}",
        "{\"format_version\":999999999999999999999999,\"rides\":[]}",
    ] {
        let error = restore_report_from_document(bad).unwrap_err();
        assert!(
            matches!(error, AppError::BackupDocumentInvalid { .. }),
            "{bad:?} gave {error:?}"
        );
        assert!(!error.is_retryable(), "{bad:?}");
    }
}

#[test]
fn restore_report_from_reads_the_file_and_refuses_a_missing_one() {
    let files = FakeFiles::default();
    *files.document.borrow_mut() = Some(V2_DOCUMENT.to_owned());
    let facts = restore_report_from(&files, "/home/athlete/backup.json").unwrap();
    assert_eq!(facts.format_version, 2);
    assert_eq!(facts.rides, 2);

    let error = restore_report_from(&files, "missing.json").unwrap_err();
    assert!(matches!(error, AppError::Port(PortError::BackupFile(_))));
    assert!(!error.is_retryable());
}

#[test]
fn restore_into_fresh_refuses_a_newer_document_before_calling_the_restore_port() {
    let files = FakeFiles::default();
    *files.document.borrow_mut() = Some(r#"{"format_version":3,"rides":[]}"#.to_owned());
    let report = RestoreReport {
        format_version: 2,
        rides: 0,
        templates: 0,
        settings: true,
        skipped_operational: 0,
    };
    let mut restore = FakeRestore::new(Ok(report));
    let error = restore_into_fresh(&mut restore, &files, "backup.json").unwrap_err();
    assert!(matches!(
        error,
        AppError::BackupFormatUnsupported { found: 3, .. }
    ));
    assert!(
        restore.calls.borrow().is_empty(),
        "the restore port is never called for a refused document"
    );
}

#[test]
fn restore_into_fresh_restores_the_document_and_propagates_a_failure() {
    let files = FakeFiles::default();
    *files.document.borrow_mut() = Some(V2_DOCUMENT.to_owned());
    let expected = RestoreReport {
        format_version: 2,
        rides: 2,
        templates: 1,
        settings: true,
        skipped_operational: 0,
    };
    let mut restore = FakeRestore::new(Ok(expected.clone()));
    let report = restore_into_fresh(&mut restore, &files, "backup.json").unwrap();
    assert_eq!(report, expected);
    assert_eq!(*restore.calls.borrow(), vec![V2_DOCUMENT.to_owned()]);

    let mut failing = FakeRestore::new(Err(PortError::Store("corrupt".to_owned())));
    let error = restore_into_fresh(&mut failing, &files, "backup.json").unwrap_err();
    assert!(matches!(error, AppError::Port(PortError::Store(_))));
    assert!(!error.is_retryable());
}

fn ready_header(ride: &str, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        RideId::new(ride).unwrap(),
        started_at_epoch_ms,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
}

#[test]
fn restore_target_rides_counts_finalised_and_unfinished_rides() {
    let mut log = InMemoryLog::default();
    assert_eq!(restore_target_rides(&log, &log).unwrap(), 0);

    // One finalised ride counts once.
    let ride = RideId::new("ride-finished").unwrap();
    log.open_ride(&ready_header("ride-finished", 1_797_444_000_000))
        .unwrap();
    log.append(
        &ride,
        &[Sample {
            seq: 1,
            at: Millis::from_millis(0),
            source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
            power: Some(Watt::new(200).unwrap()),
            cadence_rpm: Some(90),
            heart_rate_bpm: Some(150),
            speed_kmh: None,
        }],
    )
    .unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(1_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();
    assert_eq!(restore_target_rides(&log, &log).unwrap(), 1);

    // An unfinished ride makes the store non-fresh even though history does
    // not list it.
    log.open_ride(&ready_header("ride-unfinished", 1_797_444_100_000))
        .unwrap();
    assert_eq!(restore_target_rides(&log, &log).unwrap(), 2);
}
