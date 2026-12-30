//! Proves the import provenance of SYNC-10 / DATA-11 / ANA-10 (BE-82) through
//! the SQLite store: a Garmin activity converted once by
//! [`sb_domain::imported_ride_record`] is stored as any ride is, with the
//! provenance on its header (`import_source`, `import_activity_id`,
//! `import_format` of migration 32) and the samples at their own timestamps;
//! the header stays insert-only (no UPDATE, no DELETE); a partly set, unknown
//! or padded provenance is refused by the schema and by the restore; the
//! provenance survives a full-store dump and restore; and a store from before
//! migration 32 migrates forward with `None` on every existing header.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sb_adapter_store::{
    DATABASE_FILE_NAME, FullStoreExport, FullStoreRestore, SqliteStore, TemplateFolder,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, GapCause, ImportFormat, ImportProvenance, ImportSource,
    ImportedActivity, Metric, Millis, RideDevice, RideGap, RideHeader, RideId, Sample, SourceId,
    StartModeSource, Watt, import_ride_id, imported_ride_record, summarize_ride,
};
use sb_ports::{RideLogPort, StoreExportPort, StoreRestorePort};

const EDGE: &str = "garmin-edge-830";
const ACTIVITY_ID: &str = "1234567890";
const STARTED_AT_MS: u64 = 1_767_000_000_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-import-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn dir(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.0.join(DATABASE_FILE_NAME)
}

fn edge() -> RideDevice {
    RideDevice::new(
        DeviceId::new(EDGE),
        "Garmin Edge 830",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
            DeviceRole::Speed,
        ],
    )
}

fn tick(
    seq: u64,
    at_ms: i64,
    power_w: u16,
    cadence_rpm: u8,
    heart_rate: Option<u8>,
    speed_kmh: Option<u16>,
) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new(EDGE), Metric::Power),
        power: Some(Watt::new(power_w).unwrap()),
        cadence_rpm: Some(cadence_rpm),
        heart_rate_bpm: heart_rate,
        speed_kmh,
    }
}

/// The same Garmin fixture the domain unit tests convert: eight ticks at their
/// own timestamps with a four-second hole, one tick without heart rate and one
/// without speed.
fn garmin_activity(format: ImportFormat) -> ImportedActivity {
    ImportedActivity {
        provenance: ImportProvenance::new(ImportSource::Garmin, ACTIVITY_ID, format).unwrap(),
        started_at_epoch_ms: STARTED_AT_MS,
        devices: vec![edge()],
        samples: vec![
            tick(1, 0, 180, 88, Some(132), Some(24)),
            tick(2, 1_000, 185, 89, Some(134), Some(25)),
            tick(3, 2_000, 190, 90, None, Some(25)),
            tick(4, 7_000, 195, 90, Some(141), None),
            tick(5, 8_000, 200, 91, Some(143), Some(26)),
            tick(6, 9_000, 200, 91, Some(144), Some(26)),
            tick(7, 10_000, 198, 90, Some(143), Some(26)),
            tick(8, 11_000, 190, 89, Some(140), Some(25)),
        ],
        gaps: vec![RideGap::new(
            SourceId::new(DeviceId::new(EDGE), Metric::Power),
            Millis::from_millis(2_000),
            Millis::from_millis(7_000),
            GapCause::NoSample,
            1_000,
        )],
    }
}

/// Store a converted imported record the way the import run (BE-83) will:
/// open the ride, append the samples, append the gap marks, finalise.
fn store_activity(store: &mut SqliteStore, activity: &ImportedActivity) -> sb_domain::RideRecord {
    let record = imported_ride_record(activity).expect("the fixture converts");
    let ride = record.header.ride_id.clone();
    store.open_ride(&record.header).expect("the header stores");
    store
        .append(&ride, &record.samples)
        .expect("the samples store at their own timestamps");
    for gap in &record.gaps {
        store.append_gap(&ride, gap).expect("the gap mark stores");
    }
    store.finalise(&ride).expect("the ride finalises");
    store
        .read_record(&ride)
        .expect("the imported ride reads")
        .expect("the imported ride is stored")
}

/// BE-82, SYNC-10, DATA-11, ANA-10: the converted Garmin activity is stored as
/// a ride like any other and reads back identical — provenance, samples,
/// timestamps, gaps and devices; the header columns hold the three provenance
/// values; a ride this app recorded has NULL there; the record is insert-only.
#[test]
fn an_imported_ride_is_stored_with_its_provenance_samples_gaps_and_devices() {
    let dir = TempDir::new("store");
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();

    let activity = garmin_activity(ImportFormat::Fit);
    let converted = imported_ride_record(&activity).unwrap();
    let stored = store_activity(&mut store, &activity);

    assert_eq!(stored.header.import_source, converted.header.import_source);
    assert_eq!(
        stored.header.import_source,
        Some(ImportProvenance::new(ImportSource::Garmin, ACTIVITY_ID, ImportFormat::Fit).unwrap())
    );
    assert_eq!(
        stored.header.ride_id,
        import_ride_id(&activity.provenance).unwrap()
    );
    assert_eq!(stored.header.ride_id.as_str(), "import-garmin-1234567890");
    assert_eq!(stored.header.started_at_epoch_ms, STARTED_AT_MS);
    assert_eq!(
        stored.samples, activity.samples,
        "no resampling on the way in"
    );
    assert_eq!(stored.samples.len(), 8);
    let times: Vec<i64> = stored
        .samples
        .iter()
        .map(|sample| sample.at.as_millis())
        .collect();
    assert_eq!(
        times,
        vec![0, 1_000, 2_000, 7_000, 8_000, 9_000, 10_000, 11_000]
    );
    assert_eq!(stored.gaps, activity.gaps);
    assert_eq!(stored.header.devices, vec![edge()]);
    assert_eq!(stored.plan, None);
    assert_eq!(stored.header.plan_checksum, None);
    assert!(stored.interventions.is_empty());
    assert!(!stored.header.carries_ftp_snapshot());
    assert_eq!(stored.header.base_ftp_w, Watt::ZERO);

    // The summary of the stored record computes no zone from a zero FTP.
    let summary = summarize_ride(&stored, None, true);
    assert!(summary.zones.is_empty(), "no zones without an FTP snapshot");
    assert_eq!(summary.sweet_spot, None);
    assert!(summary.intervals.is_empty());
    assert_eq!(summary.workout_name, None);
    assert!(!summary.free_ride, "an imported ride is not a free ride");
    assert_eq!(summary.duration_ms, 11_000);

    // The three columns are stored as the documented words.
    let raw = Connection::open(db_path(&dir)).unwrap();
    let (source, activity_id, format): (Option<String>, Option<String>, Option<String>) = raw
        .query_row(
            "SELECT import_source, import_activity_id, import_format FROM ride_headers \
             WHERE ride_id = 'import-garmin-1234567890'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(source.as_deref(), Some("garmin"));
    assert_eq!(activity_id.as_deref(), Some(ACTIVITY_ID));
    assert_eq!(format.as_deref(), Some("fit"));

    // The header is insert-only like every ride table: no UPDATE, no DELETE.
    let update = raw
        .execute(
            "UPDATE ride_headers SET import_source = 'garmin', import_activity_id = 'other' \
             WHERE ride_id = 'import-garmin-1234567890'",
            [],
        )
        .expect_err("an UPDATE on the imported header must abort");
    assert!(update.to_string().contains("insert-only"), "{update}");
    let delete = raw
        .execute(
            "DELETE FROM ride_headers WHERE ride_id = 'import-garmin-1234567890'",
            [],
        )
        .expect_err("a DELETE on the imported header must abort");
    assert!(delete.to_string().contains("ADR-0004"), "{delete}");
}

/// A JSON activity stores the format word `json` and a second activity id
/// stores its own ride, both with their provenance.
#[test]
fn two_imported_activities_with_different_ids_and_formats_store_side_by_side() {
    let dir = TempDir::new("two");
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();

    let mut json = garmin_activity(ImportFormat::Json);
    json.provenance =
        ImportProvenance::new(ImportSource::Garmin, "9876543210", ImportFormat::Json).unwrap();
    json.started_at_epoch_ms = STARTED_AT_MS + 3_600_000;
    let fit = garmin_activity(ImportFormat::Fit);

    let stored_fit = store_activity(&mut store, &fit);
    let stored_json = store_activity(&mut store, &json);

    assert_eq!(
        stored_fit.header.ride_id.as_str(),
        "import-garmin-1234567890"
    );
    assert_eq!(
        stored_json.header.ride_id.as_str(),
        "import-garmin-9876543210"
    );
    assert_eq!(
        stored_fit.header.import_source.as_ref().unwrap().format,
        ImportFormat::Fit
    );
    assert_eq!(
        stored_json.header.import_source.as_ref().unwrap().format,
        ImportFormat::Json
    );
    assert_ne!(stored_fit.header.ride_id, stored_json.header.ride_id);
    assert_eq!(stored_fit.samples.len(), 8);
    assert_eq!(stored_json.samples.len(), 8);
}

/// `raw` is a header insert with every NOT NULL column set; `import_*` are the
/// provenance values (all `Option` so the "partly set" cases can be spelled).
fn insert_raw_header(
    raw: &Connection,
    ride: &str,
    provenance: (Option<&str>, Option<&str>, Option<&str>),
) -> rusqlite::Result<usize> {
    raw.execute(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
         start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
         start_mode_source, free_ride, plan_checksum, import_source, import_activity_id, \
         import_format) VALUES (?1, 1, 1767000000000, 0, 0, 0, 0, 'coggan-friel-5-zone', \
         NULL, 'sim', 'carried', 0, NULL, ?2, ?3, ?4)",
        rusqlite::params![ride, provenance.0, provenance.1, provenance.2],
    )
}

/// BE-82: the schema keeps the provenance whole — a partly set provenance, an
/// unknown source, an unknown format or a blank activity id is refused by the
/// CHECKs and the insert trigger, never stored as if it were provenance.
#[test]
fn the_schema_refuses_a_partly_set_or_unknown_provenance() {
    let dir = TempDir::new("check");
    drop(SqliteStore::open_in_data_dir(dir.dir()).unwrap());
    let raw = Connection::open(db_path(&dir)).unwrap();

    // Valid: all three set.
    insert_raw_header(
        &raw,
        "import-garmin-1",
        (Some("garmin"), Some("1"), Some("fit")),
    )
    .expect("a whole provenance stores");
    // Valid: none set (a ride this app recorded).
    insert_raw_header(&raw, "ride-recorded", (None, None, None)).expect("no provenance stores");

    for (ride, provenance) in [
        ("import-garmin-part1", (Some("garmin"), None, None)),
        ("import-garmin-part2", (Some("garmin"), Some("2"), None)),
        ("import-garmin-part3", (None, Some("3"), Some("json"))),
        (
            "import-garmin-empty",
            (Some("garmin"), Some("  "), Some("fit")),
        ),
        (
            "import-garmin-blank",
            (Some("garmin"), Some(""), Some("fit")),
        ),
        (
            "import-unknown-source",
            (Some("strava"), Some("4"), Some("fit")),
        ),
        (
            "import-unknown-format",
            (Some("garmin"), Some("5"), Some("tcx")),
        ),
    ] {
        let error = insert_raw_header(&raw, ride, provenance)
            .expect_err("a bad provenance must be refused by the schema");
        let text = error.to_string();
        assert!(
            text.contains("import") || text.contains("CHECK") || text.contains("provenance"),
            "{ride}: {text}"
        );
    }

    let stored: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(stored, 2, "only the two valid headers are stored");
}

/// BE-82, DATA-10: the provenance, samples and gaps survive a full-store dump
/// and a restore into a fresh data directory — the restored record equals the
/// stored one, and the document carries the three provenance fields.
#[test]
fn the_import_provenance_survives_the_full_store_dump_and_restore() {
    let source_dir = TempDir::new("dump");
    let mut store = SqliteStore::open_in_data_dir(source_dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(source_dir.dir(), &store).unwrap();
    let activity = garmin_activity(ImportFormat::Json);
    let stored = store_activity(&mut store, &activity);

    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");
    let document: serde_json::Value = serde_json::from_str(&dump).unwrap();
    let header = &document["rides"][0]["header"];
    assert_eq!(header["import_source"], serde_json::json!("garmin"));
    assert_eq!(header["import_activity_id"], serde_json::json!(ACTIVITY_ID));
    assert_eq!(header["import_format"], serde_json::json!("json"));
    assert_eq!(header["plan_checksum"], serde_json::Value::Null);
    assert_eq!(header["free_ride"], serde_json::json!(false));

    let target_root = TempDir::new("restore");
    let target = target_root.dir().join("fresh");
    let mut restore = FullStoreRestore::new(&target);
    let report = restore.restore(&dump).expect("the restore succeeds");
    assert_eq!(report.rides, 1);

    let restored = SqliteStore::open_in_data_dir(&target).unwrap();
    let restored_record = restored
        .read_record(&stored.header.ride_id)
        .unwrap()
        .expect("the imported ride is restored");
    assert_eq!(
        restored_record, stored,
        "the whole record, provenance included"
    );
    assert_eq!(
        restored_record
            .header
            .import_source
            .as_ref()
            .unwrap()
            .activity_id,
        ACTIVITY_ID
    );
    assert_eq!(restored_record.samples, activity.samples);
    assert_eq!(restored_record.gaps, activity.gaps);
}

/// BE-82: a restore document whose ride carries only part of the provenance is
/// refused whole — the restore reports a store error and stores nothing.
#[test]
fn a_restore_document_with_a_partly_set_provenance_is_refused_and_writes_nothing() {
    let source_dir = TempDir::new("bad-doc");
    let mut store = SqliteStore::open_in_data_dir(source_dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(source_dir.dir(), &store).unwrap();
    store_activity(&mut store, &garmin_activity(ImportFormat::Fit));
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");

    let mut document: serde_json::Value = serde_json::from_str(&dump).unwrap();
    document["rides"][0]["header"]["import_activity_id"] = serde_json::Value::Null;
    let broken = serde_json::to_string(&document).unwrap();

    let target_root = TempDir::new("bad-doc-target");
    let target = target_root.dir().join("fresh");
    let mut restore = FullStoreRestore::new(&target);
    let error = restore
        .restore(&broken)
        .expect_err("a partly set provenance is refused whole");
    let text = format!("{error:?}");
    assert!(
        text.contains("provenance") || text.contains("import"),
        "{text}"
    );
    assert!(
        !target.join(DATABASE_FILE_NAME).exists() || {
            let opened = SqliteStore::open_in_data_dir(&target);
            match opened {
                Ok(store) => store
                    .read_record(
                        &import_ride_id(&garmin_activity(ImportFormat::Fit).provenance).unwrap(),
                    )
                    .map(|record| record.is_none())
                    .unwrap_or(true),
                // A rolled-back restore leaves no readable store at all.
                Err(_) => true,
            }
        },
        "the refused restore stores no ride"
    );
}

/// BE-82: a store written by the previous build (schema 31) opens on this
/// build, migrates to 32, and every existing header reads `import_source:
/// None` — no provenance is invented for a ride the app recorded itself. A new
/// imported ride then stores beside them.
#[test]
fn a_store_before_migration_32_migrates_with_no_provenance_on_its_rides() {
    let dir = TempDir::new("upgrade");
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    // A ride the previous build recorded: a free ride, no provenance.
    let recorded = RideHeader::at_start(
        RideId::new("ride-recorded").unwrap(),
        STARTED_AT_MS,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride();
    store.open_ride(&recorded).unwrap();
    store
        .append(&recorded.ride_id, &[tick(1, 0, 200, 90, Some(150), None)])
        .unwrap();
    store.finalise(&recorded.ride_id).unwrap();
    drop(store);

    // Rewind the file to the schema of the previous build: the three columns
    // and the provenance trigger were not there.
    {
        let raw = Connection::open(db_path(&dir)).unwrap();
        raw.execute_batch(
            "DROP TRIGGER ride_headers_import_provenance_insert;
             ALTER TABLE ride_headers DROP COLUMN import_source;
             ALTER TABLE ride_headers DROP COLUMN import_activity_id;
             ALTER TABLE ride_headers DROP COLUMN import_format;
             DROP TABLE import_audit;
             DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values;
             DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self;",
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 31).unwrap();
    }

    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let version: i64 = Connection::open(db_path(&dir))
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "the store migrated to migration 35");

    let old = store
        .read_record(&recorded.ride_id)
        .unwrap()
        .expect("the ride recorded before the upgrade still reads");
    assert_eq!(
        old.header.import_source, None,
        "no provenance is invented for a ride recorded before the migration"
    );
    assert_eq!(old.samples.len(), 1);

    let stored = store_activity(&mut store, &garmin_activity(ImportFormat::Fit));
    assert_eq!(
        stored.header.import_source.as_ref().unwrap().activity_id,
        ACTIVITY_ID
    );
}
