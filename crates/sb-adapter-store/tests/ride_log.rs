//! Proves the real SQLite ride record (BE-03, Q20, ADR-0004, ADR-0007)
//! against a real database file: the shared port contract, restart survival,
//! idempotent finalise, the insert-only triggers, the forward-version rule,
//! typed tables and crash rollback.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis,
    RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId,
    StartModeSource, Watt, ZONE_MODEL,
};
use sb_ports::{PortError, RideLogPort};
use sb_testkit::ride_log_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-ride-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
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

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

fn ride_id() -> RideId {
    RideId::new("ride-0001").unwrap()
}

fn sample(seq: u64) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(seq as i64 * 1_000),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(200 + seq as u16)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
    }
}

fn header() -> RideHeader {
    RideHeader::at_start(
        ride_id(),
        1_766_000_000_000,
        watts(250),
        5,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_devices(vec![
        RideDevice::new(
            DeviceId::new("kickr"),
            "Wahoo Kickr",
            [DeviceRole::Control, DeviceRole::Power],
        ),
        RideDevice::new(
            DeviceId::new("strap-a"),
            "Garmin HR strap",
            [DeviceRole::HeartRate],
        ),
    ])
}

#[test]
fn the_sqlite_store_passes_the_ride_log_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    ride_log_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database")) as Box<dyn RideLogPort>
    });
}

#[test]
fn the_header_interventions_and_samples_survive_reopening_the_database() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);
    let ride = ride_id();
    let pause = RideIntervention::new(Millis::from_millis(12_000), 0, InterventionKind::Pause);
    let resume = RideIntervention::new(
        Millis::from_millis(20_000),
        0,
        InterventionKind::Resume { lead_in_ms: 5_000 },
    );
    let ended = RideIntervention::new(
        Millis::from_millis(1_800_000),
        2,
        InterventionKind::EndedBy(EndedBy::WorkoutComplete),
    );

    let before_finalise = {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store.append(&ride, &[sample(1)]).unwrap();
        store.append_intervention(&ride, &pause).unwrap();
        store.append_intervention(&ride, &resume).unwrap();
        store.append(&ride, &[sample(2), sample(3)]).unwrap();
        assert_eq!(
            store.read(&ride).unwrap(),
            vec![sample(1), sample(2), sample(3)],
            "an intervention row never gaps the sample sequence"
        );
        let finalised = store.finalise(&ride).unwrap();
        assert_eq!(finalised.last_seq, 3);
        assert!(
            finalised.content_hash.starts_with("fnv1a64:"),
            "DATA-07: content hash over the stored record values"
        );
        finalised
    };

    // A new process would do exactly this: reopen the same database file.
    let mut reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(reopened.last_committed(&ride).unwrap(), Some(3));
    let record = reopened.read_record(&ride).unwrap().expect("stored ride");
    assert_eq!(record.header, header());
    assert_eq!(record.interventions, vec![pause.clone(), resume.clone()]);
    assert_eq!(record.samples, vec![sample(1), sample(2), sample(3)]);
    assert_eq!(
        reopened.finalise(&ride).unwrap(),
        before_finalise,
        "the content hash is over the stored record values, not the file or a row id"
    );

    reopened.append_intervention(&ride, &ended).unwrap();
    let record = reopened.read_record(&ride).unwrap().unwrap();
    assert_eq!(record.interventions, vec![pause, resume, ended]);
    let after = reopened.finalise(&ride).unwrap();
    assert_eq!(after.last_seq, 3);
    assert_ne!(
        after.content_hash, before_finalise.content_hash,
        "the hash covers the stored record values, so a new intervention changes it"
    );
}

#[test]
fn a_second_finalise_returns_the_same_finalised_after_reopen() {
    let dir = TempDir::new("finalise");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store.append(&ride, &[sample(1), sample(2)]).unwrap();
        let a = store.finalise(&ride).unwrap();
        let b = store.finalise(&ride).unwrap();
        assert_eq!(a, b, "DATA-02: finalising again returns the same value");
    }
    let mut reopened = SqliteStore::open(&path).unwrap();
    let a = reopened.finalise(&ride).unwrap();
    let b = reopened.finalise(&ride).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.last_seq, 2);
    assert!(a.content_hash.starts_with("fnv1a64:"));
}

#[test]
fn a_database_from_a_newer_schema_version_is_a_loud_error() {
    let dir = TempDir::new("db-newer");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());
    {
        let raw = Connection::open(&path).unwrap();
        raw.pragma_update(None, "user_version", 99).unwrap();
    }
    let err = match SqliteStore::open(&path) {
        Ok(_) => panic!("a newer user_version must not open silently"),
        Err(err) => err,
    };
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert!(err.to_string().contains("99"), "{err}");
}

#[test]
fn an_unknown_ride_header_schema_version_is_a_loud_error() {
    let dir = TempDir::new("header-newer");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
    }
    {
        // A record written by a future build that bumped the header's own
        // schema version: the store refuses to read it instead of guessing.
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("DROP TRIGGER ride_headers_no_update;")
            .unwrap();
        raw.execute(
            "UPDATE ride_headers SET schema_version = 99 WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .read_record(&ride)
        .expect_err("an unknown header schema version must be loud");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    let message = err.to_string();
    assert!(message.contains("99"), "{message}");
    assert!(message.contains("schema version"), "{message}");
}

#[test]
fn a_corrupt_header_value_is_a_loud_read_error_not_a_default() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("DROP TRIGGER ride_headers_no_update;")
            .unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE ride_headers SET start_mode = 'spin' WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .read_record(&ride)
        .expect_err("a corrupt start_mode must not default");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("start_mode"), "{err}");
}

#[test]
fn recorded_rides_refuse_update_and_delete() {
    let dir = TempDir::new("insert-only");
    let path = db_path(&dir);
    let ride = ride_id();
    let mut store = SqliteStore::open(&path).unwrap();
    store.open_ride(&header()).unwrap();
    store.append(&ride, &[sample(1)]).unwrap();
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(Millis::ZERO, 0, InterventionKind::Pause),
        )
        .unwrap();

    let raw = Connection::open(&path).unwrap();
    let mutations = [
        "UPDATE ride_headers SET base_ftp_w = 300 WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_headers WHERE ride_id = 'ride-0001'",
        "UPDATE ride_devices SET device_name = 'other' WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_devices WHERE ride_id = 'ride-0001'",
        "UPDATE ride_device_roles SET role = 'speed' WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_device_roles WHERE ride_id = 'ride-0001'",
        "UPDATE ride_interventions SET kind = 'next_block' WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_interventions WHERE ride_id = 'ride-0001'",
        "UPDATE ride_samples SET power_w = 999 WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_samples WHERE ride_id = 'ride-0001'",
    ];
    for sql in mutations {
        let result = raw.execute(sql, []);
        assert!(
            result.is_err(),
            "{sql} must be refused by the insert-only trigger"
        );
        let message = result.unwrap_err().to_string();
        assert!(
            message.contains("insert-only"),
            "{sql}: the error names the append-only rule: {message}"
        );
    }
}

#[test]
fn a_copy_with_an_uncommitted_writer_reopens_to_the_last_committed_batch() {
    let dir = TempDir::new("rollback");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store.append(&ride, &[sample(1), sample(2)]).unwrap();
    }

    // A writer starts a transaction and inserts a third sample without
    // committing: the interrupted transaction must never become visible.
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("BEGIN IMMEDIATE;").unwrap();
    writer
        .execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 3, 3000, 'kickr', 'power', 203, 90, 150)",
            [ride.as_str()],
        )
        .unwrap();

    // Take a copy of the database as a consistent SQLite snapshot while the
    // writer is still inside its uncommitted transaction.
    let copy = dir.0.join("copy.db");
    {
        let reader = Connection::open(&path).unwrap();
        reader
            .execute(&format!("VACUUM INTO '{}'", copy.display()), [])
            .unwrap();
    }
    let copied = SqliteStore::open(&copy).unwrap();
    assert_eq!(
        copied.read(&ride).unwrap(),
        vec![sample(1), sample(2)],
        "the copy holds the committed batch and none of the uncommitted row"
    );
    assert_eq!(copied.last_committed(&ride).unwrap(), Some(2));
    assert_eq!(
        copied
            .read_record(&ride)
            .unwrap()
            .expect("header in copy")
            .header,
        header()
    );

    // Simulate the writer dying without a commit: SQLite rolls the open
    // transaction back when the connection closes.
    drop(writer);
    let reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(
        reopened.read(&ride).unwrap(),
        vec![sample(1), sample(2)],
        "the interrupted writer rolled back; no half-written ride"
    );
}

#[test]
fn the_ride_tables_are_typed_strict_columns_and_no_json_blob() {
    let dir = TempDir::new("schema");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2, "migration 2 is recorded in user_version");

    let expected_headers = [
        ("ride_id", "TEXT"),
        ("schema_version", "INTEGER"),
        ("started_at_ms", "INTEGER"),
        ("base_ftp_w", "INTEGER"),
        ("start_scale_n", "INTEGER"),
        ("step_count", "INTEGER"),
        ("effective_ftp_w", "INTEGER"),
        ("zone_model", "TEXT"),
        ("max_hr_bpm", "INTEGER"),
        ("start_mode", "TEXT"),
        ("start_mode_source", "TEXT"),
    ];
    let expected_samples = [
        ("ride_id", "TEXT"),
        ("seq", "INTEGER"),
        ("at_ms", "INTEGER"),
        ("device_id", "TEXT"),
        ("metric", "TEXT"),
        ("power_w", "INTEGER"),
        ("cadence_rpm", "INTEGER"),
        ("heart_rate_bpm", "INTEGER"),
    ];
    for (table, expected) in [
        ("ride_headers", &expected_headers[..]),
        ("ride_samples", &expected_samples[..]),
    ] {
        let mut stmt = raw.prepare(&format!("PRAGMA table_info({table})")).unwrap();
        let columns: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(
            columns,
            expected
                .iter()
                .map(|(name, kind)| (name.to_string(), kind.to_string()))
                .collect::<Vec<_>>(),
            "Q20: {table} has typed columns, one per field"
        );
        for (name, kind) in &columns {
            assert_ne!(kind, "BLOB", "no blob column is allowed: {name}");
            assert!(
                !name.to_ascii_lowercase().contains("json"),
                "no JSON column is allowed: {name}"
            );
            assert!(
                kind == "INTEGER" || kind == "TEXT",
                "every column is typed, got {name} {kind}"
            );
        }
    }
    // The fixed v1 zone model string is the documented DATA-13 value.
    assert_eq!(ZONE_MODEL, "zone model Z1–Z7 v1");
    assert_eq!(RIDE_RECORD_SCHEMA_VERSION, 1);
}
