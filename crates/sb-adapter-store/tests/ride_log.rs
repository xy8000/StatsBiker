//! Proves the real SQLite ride record (BE-03, Q20, ADR-0004, ADR-0007)
//! against a real database file: the shared port contract, restart survival,
//! idempotent finalise, the insert-only triggers, the forward-version rule,
//! typed tables and crash rollback.

use std::path::PathBuf;

use rusqlite::{Connection, params};
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    AttemptOutcome, ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, EndedBy, GapCause,
    HrZoneTime, InterventionKind, MaxHr, MaxHrSource, Metric, Millis, NoticeLogEntry,
    NoticeLogEvent, PlanChecksum, RIDE_RECORD_SCHEMA_VERSION, RideDevice, RideGap, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SetpointAttempt, SourceId, StartModeSource,
    Target, TargetSpec, Watt, ZONE_MODEL, build_plan, starter_templates, summarize_ride,
};
use sb_ports::{PortError, RideLogPort, SettingsPatch, SettingsPort};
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

/// Mark `ride` as finalised on the raw connection. Since migration 37 (SYNC-18)
/// the ride tables' `no_delete` trigger lets a never-finalised ride's rows go
/// (the `Discard` path); a finalised ride's rows stay immutable (ADR-0004), so
/// an immutability assertion writes this row first.
fn mark_finalised(raw: &Connection, ride: &RideId) {
    raw.execute(
        "INSERT INTO ride_finalisations (ride_id, ended_at_ms, duration_ms, work_kj, \
         avg_power_w, finalised_seq, content_hash, finalised_at_ms) \
         VALUES (?1, 1796000000000, 1000, NULL, NULL, 0, 'fnv1a64:test', 1796000000000)",
        [ride.as_str()],
    )
    .unwrap();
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
        speed_kmh: None,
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
    .with_plan_checksum(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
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
    // BE-32: the finalisation row is written once; a repeat call answers the
    // stored row and never re-hashes or inserts a second row.
    let after = reopened.finalise(&ride).unwrap();
    assert_eq!(
        after, before_finalise,
        "a second finalise returns the stored finalisation row byte for byte"
    );
}

/// A speed reading is stored with its value and survives a reopen; the rows
/// that carry power or heart rate leave `speed_kmh` NULL (DEV-02, DATA-01,
/// ADR-0009).
#[test]
fn a_speed_sample_round_trips_with_its_value_through_a_reopen() {
    let dir = TempDir::new("speed-sample");
    let path = db_path(&dir);
    let ride = ride_id();
    let speed = Sample {
        seq: 4,
        at: Millis::from_millis(4_000),
        source: SourceId::new(DeviceId::new("ble:csc-1"), Metric::Speed),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: Some(34),
    };
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store
            .append(&ride, &[sample(1), sample(2), sample(3)])
            .unwrap();
        store.append(&ride, std::slice::from_ref(&speed)).unwrap();
    }

    let reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let stored = reopened.read(&ride).unwrap();
    assert_eq!(stored, vec![sample(1), sample(2), sample(3), speed]);
    assert_eq!(
        stored[0].speed_kmh, None,
        "a power/cadence/heart-rate sample carries no speed"
    );
    let record = reopened.read_record(&ride).unwrap().expect("stored ride");
    assert_eq!(record.samples[3].source.metric, Metric::Speed);
    assert_eq!(record.samples[3].speed_kmh, Some(34));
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
    store
        .append_gap(
            &ride,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(1_000),
                Millis::from_millis(5_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .unwrap();
    store.finalise(&ride).unwrap();

    let raw = Connection::open(&path).unwrap();
    // Plant one plan row and one block row for ride-0001 so the insert-only
    // triggers of migrations 14/15 have a row to refuse an UPDATE/DELETE on.
    raw.execute(
        "INSERT INTO ride_plans (ride_id, workout_id, workout_name, repeat_count, \
         total_duration_s, plan_checksum) VALUES ('ride-0001', 'starter-test', 'Test', NULL, \
         60, 'fnv1a64:0123456789abcdef')",
        [],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO ride_plan_blocks (ride_id, ordinal, label, kind, duration_s, \
         target_kind, from_kind, from_value, to_kind, to_value, cadence_rpm) \
         VALUES ('ride-0001', 0, 'Warm-up', 'warmup', 60, 'power', 'percent_ftp', 50, NULL, NULL, NULL)",
        [],
    )
    .unwrap();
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
        "UPDATE ride_gaps SET cause = 'link_lost' WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_gaps WHERE ride_id = 'ride-0001'",
        "UPDATE ride_finalisations SET duration_ms = 9 WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_finalisations WHERE ride_id = 'ride-0001'",
        "UPDATE ride_plans SET workout_name = 'other' WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_plans WHERE ride_id = 'ride-0001'",
        "UPDATE ride_plan_blocks SET duration_s = 99 WHERE ride_id = 'ride-0001'",
        "DELETE FROM ride_plan_blocks WHERE ride_id = 'ride-0001'",
    ];
    for sql in mutations {
        let result = raw.execute(sql, []);
        assert!(
            result.is_err(),
            "{sql} must be refused by the insert-only trigger"
        );
        let message = result.unwrap_err().to_string();
        assert!(
            message.contains("ADR-0004"),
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
    assert_eq!(
        version, 40,
        "migrations 1 to 36 are recorded in user_version"
    );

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
        ("free_ride", "INTEGER"),
        ("plan_checksum", "TEXT"),
        ("max_hr_source", "TEXT"),
        ("import_source", "TEXT"),
        ("import_activity_id", "TEXT"),
        ("import_format", "TEXT"),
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
        ("speed_kmh", "INTEGER"),
    ];
    let expected_gaps = [
        ("id", "INTEGER"),
        ("ride_id", "TEXT"),
        ("source_device_id", "TEXT"),
        ("source_metric", "TEXT"),
        ("start_ms", "INTEGER"),
        ("end_ms", "INTEGER"),
        ("cause", "TEXT"),
        ("expected_period_ms", "INTEGER"),
    ];
    let expected_finalisations = [
        ("ride_id", "TEXT"),
        ("ended_at_ms", "INTEGER"),
        ("duration_ms", "INTEGER"),
        ("work_kj", "INTEGER"),
        ("avg_power_w", "INTEGER"),
        ("finalised_seq", "INTEGER"),
        ("content_hash", "TEXT"),
        ("finalised_at_ms", "INTEGER"),
    ];
    let expected_plans = [
        ("ride_id", "TEXT"),
        ("workout_id", "TEXT"),
        ("workout_name", "TEXT"),
        ("repeat_count", "INTEGER"),
        ("total_duration_s", "INTEGER"),
        ("plan_checksum", "TEXT"),
    ];
    let expected_plan_blocks = [
        ("ride_id", "TEXT"),
        ("ordinal", "INTEGER"),
        ("label", "TEXT"),
        ("kind", "TEXT"),
        ("duration_s", "INTEGER"),
        ("target_kind", "TEXT"),
        ("from_kind", "TEXT"),
        ("from_value", "INTEGER"),
        ("to_kind", "TEXT"),
        ("to_value", "INTEGER"),
        ("cadence_rpm", "INTEGER"),
    ];
    let expected_hr_zone_times = [
        ("ride_id", "TEXT"),
        ("zone_index", "INTEGER"),
        ("duration_ms", "INTEGER"),
    ];
    let expected_merges = [
        ("ride_id", "TEXT"),
        ("merged_into", "TEXT"),
        ("merged_at_ms", "INTEGER"),
    ];
    for (table, expected) in [
        ("ride_headers", &expected_headers[..]),
        ("ride_samples", &expected_samples[..]),
        ("ride_gaps", &expected_gaps[..]),
        ("ride_finalisations", &expected_finalisations[..]),
        ("ride_plans", &expected_plans[..]),
        ("ride_plan_blocks", &expected_plan_blocks[..]),
        ("ride_hr_zone_times", &expected_hr_zone_times[..]),
        ("ride_merges", &expected_merges[..]),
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

fn scale_step(at_ms: i64, step_count: i16, effective_w: u16) -> RideIntervention {
    RideIntervention::new(
        Millis::from_millis(at_ms),
        0,
        InterventionKind::ScaleStep {
            step_count,
            effective_ftp_w: watts(effective_w),
        },
    )
}

fn stored_step_counts(store: &SqliteStore, ride: &RideId) -> Vec<i16> {
    store
        .read_record(ride)
        .unwrap()
        .expect("the ride is stored")
        .interventions
        .iter()
        .filter_map(|row| match row.kind {
            InterventionKind::ScaleStep { step_count, .. } => Some(step_count),
            _ => None,
        })
        .collect()
}

/// WKT-19 / §8.9: a `ScaleStep` row carries the ride's own step count
/// `d = n - n0`, which spans -150..=150 across a non-default stored start
/// scale. The extremes survive a write and a reopen.
#[test]
fn a_scale_step_round_trips_the_rides_step_count_d_range() {
    let dir = TempDir::new("scale-step-d");
    let path = db_path(&dir);
    let ride = ride_id();
    let steps = [-150i16, -100, 0, 50, 150];
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        for (index, d) in steps.iter().enumerate() {
            store
                .append_intervention(&ride, &scale_step(index as i64 * 1_000, *d, 200))
                .unwrap();
        }
    }
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(stored_step_counts(&store, &ride), steps);
}

/// The widened bound is enforced: one step count beyond -150..=150 is refused
/// before the INSERT and writes no row.
#[test]
fn a_scale_step_outside_the_wide_d_bound_is_refused_and_writes_no_row() {
    for d in [-151i16, 151] {
        let dir = TempDir::new("scale-step-outside");
        let path = db_path(&dir);
        let ride = ride_id();
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        let err = store
            .append_intervention(&ride, &scale_step(1_000, d, 200))
            .expect_err("a step count outside -150..=150 must be refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(
            err.to_string().contains("step_count") && err.to_string().contains("150"),
            "{err}"
        );
        assert!(
            store
                .read_record(&ride)
                .unwrap()
                .unwrap()
                .interventions
                .is_empty(),
            "the refused row wrote nothing"
        );
    }
}

/// A stored row beyond the wide bound is corrupt on read, not clamped: the
/// intervention decode has its own -150..=150 bound instead of the header's
/// -50..=100 scale range.
#[test]
fn a_stored_scale_step_outside_the_wide_d_bound_is_a_loud_read_error() {
    for d in [-151i64, 151] {
        let dir = TempDir::new("scale-step-corrupt");
        let path = db_path(&dir);
        let ride = ride_id();
        {
            let mut store = SqliteStore::open(&path).unwrap();
            store.open_ride(&header()).unwrap();
        }
        {
            // Plant a row the schema CHECK would refuse, as bit rot or a
            // foreign build could leave behind.
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
                .unwrap();
            raw.execute(
                "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, \
                 step_count, effective_ftp_w) VALUES (?1, 1000, 0, 'scale_step', ?2, 200)",
                params![ride.as_str(), d],
            )
            .unwrap();
        }
        let store = SqliteStore::open(&path).unwrap();
        let err = store
            .read_record(&ride)
            .expect_err("a stored step count outside -150..=150 must be loud");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(
            err.to_string().contains("ride_interventions.step_count"),
            "{err}"
        );
    }
}

/// The SQL schema itself holds the widened intervention bound, while the
/// header's `step_count` stays on the scale offset range (-50..=100).
#[test]
fn the_schema_widens_only_the_intervention_step_count_check() {
    let dir = TempDir::new("scale-step-schema");
    let path = db_path(&dir);
    let ride = ride_id();
    let mut store = SqliteStore::open(&path).unwrap();
    store.open_ride(&header()).unwrap();

    let raw = Connection::open(&path).unwrap();
    // d = -150 and 150 are valid rows at the SQL level; 151 and -151 are not.
    raw.execute(
        "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, step_count, \
         effective_ftp_w) VALUES (?1, 1000, 0, 'scale_step', 150, 400)",
        [ride.as_str()],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, step_count, \
         effective_ftp_w) VALUES (?1, 2000, 0, 'scale_step', -150, 100)",
        [ride.as_str()],
    )
    .unwrap();
    for d in [151i64, -151] {
        let err = raw
            .execute(
                "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, \
                 step_count, effective_ftp_w) VALUES (?1, 3000, 0, 'scale_step', ?2, 200)",
                params![ride.as_str(), d],
            )
            .expect_err("the CHECK must refuse a step count outside -150..=150");
        assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    }

    // The ride header keeps the -50..=100 rule: 150 is refused there.
    let err = raw
        .execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES ('ride-0002', 1, 1766000000000, 250, 5, 150, 255, ?1, \
             NULL, 'sim', 'override')",
            [ZONE_MODEL],
        )
        .expect_err("the header step_count must stay on -50..=100");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
}

/// Upgrading a migration-2 database keeps every intervention row (and its id
/// order), the by-ride index and the insert-only triggers, and widens the
/// CHECK so a d = 150 row can be appended afterwards.
#[test]
fn migration_3_widens_the_check_and_preserves_rows_index_and_triggers() {
    let dir = TempDir::new("mig3");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override')",
            params![ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, step_count, \
             effective_ftp_w) VALUES (?1, 1000, 0, 'scale_step', 50, 300)",
            [ride.as_str()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind) \
             VALUES (?1, 2000, 0, 'pause')",
            [ride.as_str()],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 2).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(record.header.step_count, 0);
    assert_eq!(
        record.interventions,
        vec![
            scale_step(1_000, 50, 300),
            RideIntervention::new(Millis::from_millis(2_000), 0, InterventionKind::Pause),
        ],
        "rows survive the rebuild in their original id order"
    );
    // The widened bound is live on the migrated database (old bound refused
    // this row before migration 3).
    store
        .append_intervention(&ride, &scale_step(3_000, 150, 400))
        .unwrap();
    assert_eq!(stored_step_counts(&store, &ride), vec![50, 150]);

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        version, 40,
        "the migration-2 database was carried past 3 to the current schema"
    );
    let index: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' \
             AND name = 'ride_interventions_by_ride' AND tbl_name = 'ride_interventions'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1, "the by-ride index is recreated");
    let mut stmt = raw
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'trigger' \
             AND tbl_name = 'ride_interventions' ORDER BY name",
        )
        .unwrap();
    let triggers: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_interventions_no_delete".to_string(),
            "ride_interventions_no_update".to_string(),
        ],
        "the insert-only triggers are recreated"
    );
    mark_finalised(&raw, &ride);
    let err = raw
        .execute(
            "DELETE FROM ride_interventions WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("a finalised ride's rows still refuse the delete");
    assert!(err.to_string().contains("ADR-0004"), "{err}");
    // The next AUTOINCREMENT row continues past the copied ids.
    let next_id: i64 = raw
        .query_row(
            "SELECT seq FROM sqlite_sequence WHERE name = 'ride_interventions'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        next_id >= 3,
        "the id sequence survived the rebuild: {next_id}"
    );
}

/// Upgrading a migration-3 database adds `ride_samples.speed_kmh` in place:
/// the rows recorded before it read back with no speed, a speed reading
/// appended afterwards keeps its value, the column's CHECK refuses a value
/// outside 0..=255, and the insert-only trigger is still on the table
/// (ADR-0009, ADR-0004, DATA-01).
#[test]
fn migration_4_adds_the_speed_column_and_keeps_existing_rows() {
    let dir = TempDir::new("mig4");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override')",
            params![ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 200, 90, 150)",
            [ride.as_str()],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 3).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(record.samples.len(), 1);
    assert_eq!(
        record.samples[0].speed_kmh, None,
        "a row recorded before migration 4 reads back with no speed"
    );
    let speed = Sample {
        seq: 2,
        at: Millis::from_millis(1_000),
        source: SourceId::new(DeviceId::new("csc"), Metric::Speed),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: Some(34),
    };
    store.append(&ride, std::slice::from_ref(&speed)).unwrap();
    assert_eq!(
        store.read(&ride).unwrap(),
        vec![record.samples[0].clone(), speed]
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let err = raw
        .execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, speed_kmh) \
             VALUES (?1, 3, 2000, 'csc', 'speed', 300)",
            [ride.as_str()],
        )
        .expect_err("300 km/h is outside the column's 0..=255 bound");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    mark_finalised(&raw, &ride);
    let err = raw
        .execute(
            "DELETE FROM ride_samples WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("the insert-only trigger is still on the table");
    assert!(err.to_string().contains("ADR-0004"), "{err}");
}

/// BE-16: a `SourceSwitch` failover marker round-trips through the store with
/// its metric, old source, new source and ride-relative time, and an
/// inconsistent marker is refused without writing a row.
#[test]
fn a_source_switch_marker_round_trips_and_invalid_payloads_are_refused() {
    let dir = TempDir::new("source-switch");
    let path = db_path(&dir);
    let ride = ride_id();
    let mut store = SqliteStore::open(&path).unwrap();
    store.open_ride(&header()).unwrap();

    let marker = RideIntervention::new(
        Millis::from_millis(12_000),
        1,
        InterventionKind::SourceSwitch {
            metric: Metric::Power,
            from: Some(DeviceId::new("kickr")),
            to: Some(DeviceId::new("assioma")),
        },
    );
    store.append_intervention(&ride, &marker).unwrap();
    let cleared = RideIntervention::new(
        Millis::from_millis(13_000),
        1,
        InterventionKind::SourceSwitch {
            metric: Metric::HeartRate,
            from: Some(DeviceId::new("strap-a")),
            to: None,
        },
    );
    store.append_intervention(&ride, &cleared).unwrap();

    // Re-read the db: we opened the ride, so let the caller check the record.
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(Millis::from_millis(1_000), 0, InterventionKind::Pause),
        )
        .unwrap();

    drop(store);
    let store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(
        record.interventions,
        vec![
            marker,
            cleared,
            RideIntervention::new(Millis::from_millis(1_000), 0, InterventionKind::Pause),
        ],
        "the marker reads back in stored order with its payload"
    );

    // A marker naming neither a new nor an old source is refused and writes no
    // row; a marker with a foreign payload is refused too.
    let mut store = store;
    let empty = RideIntervention::new(
        Millis::from_millis(14_000),
        1,
        InterventionKind::SourceSwitch {
            metric: Metric::Power,
            from: None,
            to: None,
        },
    );
    let err = store
        .append_intervention(&ride, &empty)
        .expect_err("a marker with no source is refused");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert_eq!(
        store
            .read_record(&ride)
            .unwrap()
            .unwrap()
            .interventions
            .len(),
        3
    );

    let raw = Connection::open(&path).unwrap();
    let err = raw
        .execute(
            "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, source_metric) \
             VALUES (?1, 9000, 0, 'source_switch', 'power')",
            [ride.as_str()],
        )
        .expect_err("the CHECK refuses a source_switch without a source");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
}

/// BE-16, migration 5: upgrading a migration-4 database keeps the existing
/// intervention rows, the by-ride index and the insert-only triggers, and
/// admits a `source_switch` row afterwards; the per-metric priority table is
/// created typed.
#[test]
fn migration_5_adds_source_priority_and_the_source_switch_kind() {
    let dir = TempDir::new("mig5");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override')",
            params![ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind) \
             VALUES (?1, 1000, 0, 'pause')",
            [ride.as_str()],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 4).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(
        record.interventions,
        vec![RideIntervention::new(
            Millis::from_millis(1_000),
            0,
            InterventionKind::Pause
        )],
        "existing rows survive the rebuild"
    );
    let marker = RideIntervention::new(
        Millis::from_millis(2_000),
        0,
        InterventionKind::SourceSwitch {
            metric: Metric::Power,
            from: Some(DeviceId::new("kickr")),
            to: Some(DeviceId::new("assioma")),
        },
    );
    store.append_intervention(&ride, &marker).unwrap();
    assert_eq!(
        store.read_record(&ride).unwrap().unwrap().interventions,
        vec![
            RideIntervention::new(Millis::from_millis(1_000), 0, InterventionKind::Pause),
            marker,
        ]
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let index: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' \
             AND name = 'ride_interventions_by_ride' AND tbl_name = 'ride_interventions'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1, "the by-ride index is recreated");
    let mut stmt = raw
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'trigger' \
             AND tbl_name = 'ride_interventions' ORDER BY name",
        )
        .unwrap();
    let triggers: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_interventions_no_delete".to_string(),
            "ride_interventions_no_update".to_string(),
        ],
        "the insert-only triggers are recreated"
    );
    let err = raw
        .execute(
            "UPDATE ride_interventions SET kind = 'next_block' WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("mutation is still refused after the rebuild");
    assert!(err.to_string().contains("insert-only"), "{err}");

    let mut stmt = raw.prepare("PRAGMA table_info(source_priority)").unwrap();
    let columns: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        columns,
        vec![
            ("metric".to_string(), "TEXT".to_string()),
            ("device_id".to_string(), "TEXT".to_string()),
            ("rank".to_string(), "INTEGER".to_string()),
        ],
        "the priority table is typed, no JSON blob"
    );
}

/// BE-19, DEV-06, NFR-06: a gap mark round-trips through the record with its
/// source, start, end, cause and expected period, the missed samples are
/// derived from the row, and the samples around it keep their sequence — a
/// gap never becomes a synthetic sample. A gap naming no missed sample is
/// refused and writes no row.
#[test]
fn a_gap_round_trips_through_the_record_and_never_touches_the_sample_sequence() {
    let dir = TempDir::new("gaps");
    let path = db_path(&dir);
    let ride = ride_id();
    let kickr = SourceId::new(DeviceId::new("kickr"), Metric::Power);
    let strap = SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate);
    let gaps = vec![
        RideGap::new(
            kickr.clone(),
            Millis::from_millis(2_000),
            Millis::from_millis(7_000),
            GapCause::NoSample,
            1_000,
        ),
        RideGap::new(
            kickr.clone(),
            Millis::from_millis(7_000),
            Millis::from_millis(20_000),
            GapCause::LinkLost,
            1_000,
        ),
        RideGap::new(
            strap.clone(),
            Millis::from_millis(2_000),
            Millis::from_millis(4_000),
            GapCause::OsSuspended,
            1_000,
        ),
    ];
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store.append(&ride, &[sample(1), sample(2)]).unwrap();
        for gap in &gaps {
            store.append_gap(&ride, gap).expect("a gap mark is written");
        }
        // The samples around the gap keep their sequence: no synthetic row.
        store.append(&ride, &[sample(3)]).unwrap();

        // A span that names no missed sample is refused and writes no row.
        let no_missed = RideGap::new(
            kickr.clone(),
            Millis::from_millis(10_000),
            Millis::from_millis(10_500),
            GapCause::NoSample,
            1_000,
        );
        let err = store
            .append_gap(&ride, &no_missed)
            .expect_err("a gap naming no missed sample is refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        // One that runs backwards is refused too.
        let backwards = RideGap::new(
            kickr,
            Millis::from_millis(30_000),
            Millis::from_millis(25_000),
            GapCause::NoSample,
            1_000,
        );
        assert!(store.append_gap(&ride, &backwards).is_err());
    }

    let mut reopened = SqliteStore::open(&path).unwrap();
    let record = reopened.read_record(&ride).unwrap().expect("stored ride");
    assert_eq!(
        record.gaps, gaps,
        "the gap list round-trips through a reopen"
    );
    assert_eq!(
        record.gaps[0].missed_samples(),
        vec![
            Millis::from_millis(3_000),
            Millis::from_millis(4_000),
            Millis::from_millis(5_000),
            Millis::from_millis(6_000)
        ],
        "the 5 s gap names exactly the four 1 Hz samples that did not arrive"
    );
    assert_eq!(
        record.samples.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "samples around the gap keep their sequence; nothing was inserted"
    );
    assert!(
        record.samples.iter().all(|s| s.power.is_some()
            && s.source == SourceId::new(DeviceId::new("kickr"), Metric::Power)),
        "no synthetic sample carries the gap's span"
    );

    // The finalisation row is written once (BE-32): appending a gap after the
    // finalise leaves the stored row intact, and a second finalise answers it
    // byte for byte instead of re-hashing the mutated record.
    let before = reopened.finalise(&ride).unwrap();
    reopened
        .append_gap(
            &ride,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(20_000),
                Millis::from_millis(24_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .unwrap();
    let after = reopened.finalise(&ride).unwrap();
    assert_eq!(
        after, before,
        "a repeat finalise returns the stored row; no second finalisation is written"
    );

    // A cause word outside the vocabulary is a loud read error, not a default.
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("DROP TRIGGER ride_gaps_no_update;")
            .unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE ride_gaps SET cause = 'cosmic_ray' WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .read_record(&ride)
        .expect_err("a stored cause outside the vocabulary must be loud");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("ride_gaps.cause"), "{err}");
}

/// BE-19, migration 7: upgrading a migration-6 database adds the typed,
/// insert-only `ride_gaps` table while keeping every ride row; a gap can be
/// appended afterwards and the CHECK refuses an inverted or empty span.
#[test]
fn migration_7_adds_the_insert_only_ride_gaps_table() {
    let dir = TempDir::new("mig7");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
            "\n",
            include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
            "\n",
            include_str!("../migrations/0006_remembered_devices.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override')",
            params![ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 200, 90, 150)",
            [ride.as_str()],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 6).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(record.samples.len(), 1);
    assert!(record.gaps.is_empty(), "an older ride has no gap rows");
    let gap = RideGap::new(
        SourceId::new(DeviceId::new("kickr"), Metric::Power),
        Millis::from_millis(0),
        Millis::from_millis(5_000),
        GapCause::LinkLost,
        1_000,
    );
    store.append_gap(&ride, &gap).unwrap();
    assert_eq!(
        store.read_record(&ride).unwrap().unwrap().gaps,
        vec![gap],
        "a gap appends after the migration"
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let index: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' \
             AND name = 'ride_gaps_by_ride' AND tbl_name = 'ride_gaps'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1, "the by-ride gap index exists");
    let mut stmt = raw
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'trigger' \
             AND tbl_name = 'ride_gaps' ORDER BY name",
        )
        .unwrap();
    let triggers: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_gaps_no_delete".to_string(),
            "ride_gaps_no_update".to_string(),
        ],
        "the gap marks are insert-only (ADR-0004)"
    );
    // The CHECK refuses a span that names no missed sample and an unknown
    // cause at the schema level.
    let err = raw
        .execute(
            "INSERT INTO ride_gaps (ride_id, source_device_id, source_metric, start_ms, end_ms, \
             cause, expected_period_ms) VALUES (?1, 'kickr', 'power', 1000, 1500, 'no_sample', 1000)",
            [ride.as_str()],
        )
        .expect_err("a span naming no missed sample is refused by the CHECK");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_gaps (ride_id, source_device_id, source_metric, start_ms, end_ms, \
             cause, expected_period_ms) VALUES (?1, 'kickr', 'power', 1000, 5000, 'cosmic', 1000)",
            [ride.as_str()],
        )
        .expect_err("an unknown cause is refused by the CHECK");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
}

/// BE-20: migration 8 adds the insert-only `ride_connection_log` table; a
/// database written before it keeps its ride record and gains an empty log,
/// and the new rows round-trip through a reopen.
#[test]
fn migration_8_adds_the_insert_only_ride_connection_log_table() {
    let dir = TempDir::new("mig8");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
            "\n",
            include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
            "\n",
            include_str!("../migrations/0006_remembered_devices.sql"),
            "\n",
            include_str!("../migrations/0007_ride_gaps.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override')",
            params![ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 200, 90, 150)",
            [ride.as_str()],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 7).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert!(
        record.connection_log.is_empty(),
        "an older ride has no connection-log rows"
    );
    let entry = ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
        at: Millis::from_millis(1_000),
        target: watts(200),
        write: 1,
        outcome: AttemptOutcome::Refused {
            code: Some(4),
            permanent: true,
        },
    });
    store.append_connection_entry(&ride, &entry).unwrap();
    // A reopen reads the same typed row back.
    drop(store);
    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(
        store.read_record(&ride).unwrap().unwrap().connection_log,
        vec![entry],
        "a connection-log row appends after the migration and survives a reopen"
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let index: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' \
             AND name = 'ride_connection_log_by_ride' AND tbl_name = 'ride_connection_log'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1, "the by-ride connection-log index exists");
    let mut stmt = raw
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'trigger' \
             AND tbl_name = 'ride_connection_log' ORDER BY name",
        )
        .unwrap();
    let triggers: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_connection_log_no_delete".to_string(),
            "ride_connection_log_no_update".to_string(),
        ],
        "the connection log is insert-only (ADR-0004)"
    );
    // The schema refuses an unknown kind at the CHECK level.
    let err = raw
        .execute(
            "INSERT INTO ride_connection_log (ride_id, at_ms, kind, fields) \
             VALUES (?1, 1000, 'cosmic', 'x=y')",
            [ride.as_str()],
        )
        .expect_err("an unknown kind is refused by the CHECK");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    // And the triggers refuse UPDATE and DELETE.
    let err = raw
        .execute(
            "UPDATE ride_connection_log SET at_ms = 2000 WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("an update is refused by the trigger");
    assert!(err.to_string().contains("insert-only"), "{err}");
    mark_finalised(&raw, &ride);
    let err = raw
        .execute(
            "DELETE FROM ride_connection_log WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("a delete is refused by the trigger");
    assert!(err.to_string().contains("ADR-0004"), "{err}");
}

/// Migration 9 / BE-22: the header's `free_ride` flag round-trips through the
/// store, defaults to a planned ride (0) for rows written before it, and the
/// CHECK refuses anything but 0 or 1.
#[test]
fn the_free_ride_flag_round_trips_and_defaults_to_a_planned_ride() {
    let dir = TempDir::new("free-ride");
    let path = db_path(&dir);
    let free = RideHeader::at_start(
        RideId::new("ride-free-0001").unwrap(),
        1_766_000_000_000,
        watts(250),
        0,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_free_ride();
    let planned = header();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&planned).unwrap();
        store.open_ride(&free).unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let read_planned = store.read_record(&planned.ride_id).unwrap().unwrap();
    assert!(
        !read_planned.header.free_ride,
        "a planned ride keeps free_ride = false"
    );
    let read_free = store.read_record(&free.ride_id).unwrap().unwrap();
    assert!(
        read_free.header.free_ride,
        "the free ride's flag survives a reopen"
    );
    assert_eq!(read_free.header.start_mode, ControlMode::Sim);

    // The column is a typed flag, not a free integer: 2 is refused.
    let raw = Connection::open(&path).unwrap();
    let err = raw
        .execute(
            "UPDATE ride_headers SET free_ride = 2 WHERE ride_id = ?1",
            [planned.ride_id.as_str()],
        )
        .expect_err("ride headers stay insert-only");
    assert!(
        err.to_string().contains("insert-only") || err.to_string().contains("CHECK"),
        "{err}"
    );
}

/// Migration 12 / BE-25 (WKT-10): the header's plan checksum round-trips,
/// a planned header without one is refused at the port, a free ride may not
/// carry one, and the column's CHECK refuses malformed text.
#[test]
fn the_plan_checksum_round_trips_and_is_validated_in_the_header() {
    let dir = TempDir::new("plan-checksum");
    let path = db_path(&dir);
    let checksum = PlanChecksum::parse("fnv1a64:fedcba9876543210").unwrap();
    let planned = header().with_plan_checksum(checksum);
    let free = RideHeader::at_start(
        RideId::new("ride-free-0002").unwrap(),
        1_766_000_000_000,
        watts(250),
        0,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_free_ride();
    let without = RideHeader::at_start(
        RideId::new("ride-no-checksum").unwrap(),
        1_766_000_000_000,
        watts(250),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    );
    let contradictory = RideHeader::at_start(
        RideId::new("ride-free-with-checksum").unwrap(),
        1_766_000_000_000,
        watts(250),
        0,
        ControlMode::Sim,
        StartModeSource::Override,
    )
    .with_free_ride()
    .with_plan_checksum(checksum);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&planned).unwrap();
        store.open_ride(&free).unwrap();
        let err = store.open_ride(&without).unwrap_err();
        assert!(
            matches!(err, PortError::Store(_)),
            "a planned header without a checksum is refused: {err:?}"
        );
        let err = store.open_ride(&contradictory).unwrap_err();
        assert!(
            matches!(err, PortError::Store(_)),
            "a free ride with a checksum is refused: {err:?}"
        );
    }
    let store = SqliteStore::open(&path).unwrap();
    let read_planned = store.read_record(&planned.ride_id).unwrap().unwrap();
    assert_eq!(read_planned.header.plan_checksum, Some(checksum));
    let read_free = store.read_record(&free.ride_id).unwrap().unwrap();
    assert_eq!(
        read_free.header.plan_checksum, None,
        "a free ride has no plan checksum"
    );

    // Malformed text never enters the table: the column CHECK refuses it.
    let raw = Connection::open(&path).unwrap();
    let err = raw
        .execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source, free_ride, plan_checksum) VALUES \
             ('ride-bad-checksum', 1, 1766000000000, 250, 0, 0, 250, ?1, NULL, 'erg', 'carried', \
             0, 'fnv1a64:not-hex-at-all')",
            params![ZONE_MODEL],
        )
        .expect_err("the column CHECK refuses a malformed checksum");
    assert!(err.to_string().contains("CHECK"), "{err}");
}

/// BE-27 + BE-32, DATA-01: migration 13 adds the insert-only finalisation
/// marker and widens the gap cause CHECK with `app_restart`; migration 15
/// turns the marker into the finalisation index and backfills only the rides
/// that carry an `ended_by` intervention — a ride without one stays offered as
/// unfinished. The rebuilt `ride_gaps` keeps its index and triggers, and an
/// `app_restart` gap is admitted afterwards.
#[test]
fn migration_13_adds_the_finalisation_marker_and_the_app_restart_cause() {
    let dir = TempDir::new("mig13");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
            "\n",
            include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
            "\n",
            include_str!("../migrations/0006_remembered_devices.sql"),
            "\n",
            include_str!("../migrations/0007_ride_gaps.sql"),
            "\n",
            include_str!("../migrations/0008_ride_connection_log.sql"),
            "\n",
            include_str!("../migrations/0009_ride_header_free_ride.sql"),
            "\n",
            include_str!("../migrations/0010_library_seed.sql"),
            "\n",
            include_str!("../migrations/0011_planned_entries.sql"),
            "\n",
            include_str!("../migrations/0012_ride_header_plan_checksum.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source, plan_checksum) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override', 'fnv1a64:0123456789abcdef')",
            params![ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 200, 90, 150)",
            [ride.as_str()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_gaps (ride_id, source_device_id, source_metric, start_ms, end_ms, \
             cause, expected_period_ms) VALUES (?1, 'kickr', 'power', 0, 3000, 'no_sample', 1000)",
            [ride.as_str()],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 12).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(record.samples.len(), 1);
    assert_eq!(record.gaps.len(), 1, "the existing gap row survives");
    assert_eq!(record.gaps[0].cause, GapCause::NoSample);
    assert_eq!(
        store.unfinished_ride().unwrap(),
        Some(ride.clone()),
        "a ride without an ended_by intervention is unfinished and stays offered for Resume"
    );
    // Finalising it writes the full index row once (BE-32).
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    let finalised = store.finalise(&ride).unwrap();
    assert_eq!(finalised.last_seq, 1);
    assert_eq!(
        store.unfinished_ride().unwrap(),
        None,
        "the finalised ride is no longer offered"
    );

    // An app_restart gap is admitted after the rebuild and round-trips.
    let restart = RideGap::new(
        SourceId::new(DeviceId::new("kickr"), Metric::Power),
        Millis::from_millis(1_000),
        Millis::from_millis(6_000),
        GapCause::AppRestart,
        1_000,
    );
    store.append_gap(&ride, &restart).unwrap();
    assert_eq!(
        store.read_record(&ride).unwrap().unwrap().gaps,
        vec![record.gaps[0].clone(), restart],
        "a restart gap appends after the migration"
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let index: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'index' \
             AND name = 'ride_gaps_by_ride' AND tbl_name = 'ride_gaps'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1, "the by-ride gap index is recreated");
    let mut stmt = raw
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type = 'trigger' \
             AND tbl_name = 'ride_gaps' ORDER BY name",
        )
        .unwrap();
    let triggers: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_gaps_no_delete".to_string(),
            "ride_gaps_no_update".to_string(),
        ],
        "the gap marks stay insert-only after the rebuild"
    );
    let mut stmt = raw
        .prepare("PRAGMA table_info(ride_finalisations)")
        .unwrap();
    let columns: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        columns,
        vec![
            ("ride_id".to_string(), "TEXT".to_string()),
            ("ended_at_ms".to_string(), "INTEGER".to_string()),
            ("duration_ms".to_string(), "INTEGER".to_string()),
            ("work_kj".to_string(), "INTEGER".to_string()),
            ("avg_power_w".to_string(), "INTEGER".to_string()),
            ("finalised_seq".to_string(), "INTEGER".to_string()),
            ("content_hash".to_string(), "TEXT".to_string()),
            ("finalised_at_ms".to_string(), "INTEGER".to_string()),
        ],
        "the finalisation index is typed, no JSON blob"
    );
    let seeded: i64 = raw
        .query_row(
            "SELECT finalised_seq FROM ride_finalisations WHERE ride_id = ?1",
            [ride.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(seeded, 1, "the stored row records the ride's last seq");

    // The rewritten CHECK still refuses an unknown cause and a span naming no
    // missed sample.
    let err = raw
        .execute(
            "INSERT INTO ride_gaps (ride_id, source_device_id, source_metric, start_ms, end_ms, \
             cause, expected_period_ms) VALUES (?1, 'kickr', 'power', 1000, 5000, 'cosmic', 1000)",
            [ride.as_str()],
        )
        .expect_err("an unknown cause is refused by the CHECK");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_gaps (ride_id, source_device_id, source_metric, start_ms, end_ms, \
             cause, expected_period_ms) VALUES (?1, 'kickr', 'power', 1000, 1500, 'app_restart', 1000)",
            [ride.as_str()],
        )
        .expect_err("a span naming no missed sample is refused by the CHECK");
    assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    let err = raw
        .execute(
            "DELETE FROM ride_finalisations WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("a finalisation row is insert-only");
    assert!(err.to_string().contains("ADR-0004"), "{err}");
}

/// BE-27, DATA-01: an opened ride is offered as the unfinished ride until it
/// is finalised — across a reopen, with the finalisation durable and
/// idempotent, and with a later ride taking the offer over.
#[test]
fn an_unfinished_ride_survives_a_reopen_until_it_is_finalised() {
    let dir = TempDir::new("unfinished");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        assert_eq!(store.unfinished_ride().unwrap(), None);
        store.open_ride(&header()).unwrap();
        store.append(&ride, &[sample(1), sample(2)]).unwrap();
        assert_eq!(
            store.unfinished_ride().unwrap(),
            Some(ride.clone()),
            "an opened, unfinalised ride is the unfinished ride"
        );
    }

    // A restart: the same ride is still offered, no second ride exists.
    let mut reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(reopened.unfinished_ride().unwrap(), Some(ride.clone()));
    assert_eq!(
        reopened.read(&ride).unwrap(),
        vec![sample(1), sample(2)],
        "the last committed batch is what survives the restart"
    );
    let first = reopened.finalise(&ride).unwrap();
    assert_eq!(first.last_seq, 2);
    assert_eq!(
        reopened.unfinished_ride().unwrap(),
        None,
        "a finalised ride is no longer offered"
    );
    assert_eq!(
        reopened.finalise(&ride).unwrap(),
        first,
        "the recovered ride finalises once; a repeat returns the same value"
    );

    // A ride opened after that is the unfinished one instead.
    let second = RideId::new("ride-0002").unwrap();
    let mut second_header = header();
    second_header.ride_id = second.clone();
    second_header.started_at_epoch_ms += 60_000;
    reopened.open_ride(&second_header).unwrap();
    reopened.append(&second, &[sample(1)]).unwrap();
    assert_eq!(reopened.unfinished_ride().unwrap(), Some(second.clone()));
    reopened.finalise(&second).unwrap();
    assert_eq!(reopened.unfinished_ride().unwrap(), None);
}

/// BE-27, DATA-01, NFR-02: a crashed writer reopens unfinished to its last
/// committed batch — the uncommitted transaction is rolled back, the ride
/// reads back with header and samples, and its recovered finalise is
/// idempotent.
#[test]
fn a_crashed_ride_reopens_unfinished_to_its_last_committed_batch() {
    let dir = TempDir::new("crash");
    let path = db_path(&dir);
    let ride = ride_id();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store.append(&ride, &[sample(1), sample(2)]).unwrap();
    }
    // A writer inserts a third sample and dies before committing.
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("BEGIN IMMEDIATE;").unwrap();
    writer
        .execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 3, 3000, 'kickr', 'power', 203, 90, 150)",
            [ride.as_str()],
        )
        .unwrap();
    drop(writer);

    // The restarted process opens the same database.
    let mut reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(
        reopened.unfinished_ride().unwrap(),
        Some(ride.clone()),
        "the crashed ride is the unfinished ride"
    );
    let record = reopened.read_record(&ride).unwrap().expect("header back");
    assert_eq!(record.header, header());
    assert_eq!(
        record.samples,
        vec![sample(1), sample(2)],
        "the uncommitted batch rolled back: no partial ride"
    );
    assert_eq!(reopened.last_committed(&ride).unwrap(), Some(2));
    let first = reopened.finalise(&ride).unwrap();
    assert_eq!(first.last_seq, 2);
    let second = reopened.finalise(&ride).unwrap();
    assert_eq!(second, first, "the recovered ride's finalise is idempotent");
    assert_eq!(reopened.unfinished_ride().unwrap(), None);
}

/// BE-32, DATA-02, DATA-05, DATA-06, DATA-13: the executed plan round-trips
/// through the store with its own checksum, and after a reopen the summary —
/// interval table and workout name included — is computed from the stored
/// record with no in-memory plan.
#[test]
fn a_planned_ride_stores_its_plan_and_summarizes_from_the_record_after_reopen() {
    let dir = TempDir::new("stored-plan");
    let path = db_path(&dir);
    let templates = starter_templates();
    let plan = build_plan(&templates[0], None).expect("a starter plan builds");
    let planned = header().with_plan_checksum(plan.checksum());
    let ride = planned.ride_id.clone();
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .open_planned_ride(&planned, &RidePlanSnapshot::from_plan(&plan))
            .unwrap();
        store
            .append(&ride, &[sample(1), sample(2), sample(3)])
            .unwrap();
        let record = store.read_record(&ride).unwrap().expect("stored record");
        assert_eq!(
            record.plan.as_ref(),
            Some(&RidePlanSnapshot::from_plan(&plan)),
            "every block field survives the store"
        );
        let summary = summarize_ride(&record, None, false);
        assert_eq!(
            summary.workout_name,
            Some(plan.name.clone()),
            "the workout name comes from the stored plan"
        );
        assert_eq!(
            summary.intervals.len(),
            plan.blocks.len(),
            "the interval table rows equal the stored plan's blocks"
        );
    }

    let reopened = SqliteStore::open(&path).unwrap();
    let record = reopened.read_record(&ride).unwrap().expect("stored record");
    assert_eq!(
        record.plan.as_ref(),
        Some(&RidePlanSnapshot::from_plan(&plan)),
        "the stored plan survives a reopen unchanged"
    );
    let summary = summarize_ride(&record, None, false);
    assert!(!summary.intervals.is_empty());
    assert_eq!(summary.workout_name, Some(plan.name.clone()));
    assert_eq!(
        summary,
        summarize_ride(&record, Some(&plan), false),
        "the stored snapshot and the in-memory plan summarize identically"
    );

    let raw = Connection::open(&path).unwrap();
    let (name, checksum): (String, String) = raw
        .query_row(
            "SELECT workout_name, plan_checksum FROM ride_plans WHERE ride_id = ?1",
            [ride.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(name, plan.name);
    assert_eq!(checksum, plan.checksum().to_string());
}

/// BE-32, DATA-02, DATA-03: `finalise` writes the finalisation index row from
/// the same `summarize_ride` the summary uses; a second call returns the
/// stored row byte for byte and inserts no second row.
#[test]
fn finalise_writes_the_finalisation_index_row_once_and_returns_it_again() {
    let dir = TempDir::new("finalisation-index");
    let path = db_path(&dir);
    let ride = ride_id();
    let mut store = SqliteStore::open(&path).unwrap();
    store.open_ride(&header()).unwrap();
    store.append(&ride, &[sample(1), sample(2)]).unwrap();
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(10_000),
                0,
                InterventionKind::EndedBy(EndedBy::WorkoutComplete),
            ),
        )
        .unwrap();
    let finalised = store.finalise(&ride).unwrap();
    let record = store.read_record(&ride).unwrap().unwrap();
    let summary = summarize_ride(&record, None, true);
    assert_eq!(finalised.last_seq, 2);
    assert_eq!(finalised.ended_at_ms, summary.ended_at_epoch_ms);
    assert_eq!(finalised.duration_ms, summary.duration_ms as u64);
    assert_eq!(finalised.work_kj, summary.work_kj);
    assert_eq!(finalised.avg_power_w, summary.avg_power_w);
    assert!(finalised.content_hash.starts_with("fnv1a64:"));

    let raw = Connection::open(&path).unwrap();
    let count: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_finalisations WHERE ride_id = ?1",
            [ride.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "one finalisation row is written");
    let (ended, duration, seq, hash): (i64, i64, i64, String) = raw
        .query_row(
            "SELECT ended_at_ms, duration_ms, finalised_seq, content_hash \
             FROM ride_finalisations WHERE ride_id = ?1",
            [ride.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(ended as u64, finalised.ended_at_ms);
    assert_eq!(duration as u64, finalised.duration_ms);
    assert_eq!(seq as u64, finalised.last_seq);
    assert_eq!(hash, finalised.content_hash);

    let again = store.finalise(&ride).unwrap();
    assert_eq!(again, finalised, "a second finalise returns the stored row");
    drop(store);
    let mut reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(
        reopened.finalise(&ride).unwrap(),
        finalised,
        "the stored row survives a reopen"
    );
    let count: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_finalisations WHERE ride_id = ?1",
            [ride.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "no second finalisation row is written");
}

/// BE-32, DATA-07: the content hash is over the stored record values,
/// including its interventions and gap marks.
#[test]
fn the_content_hash_covers_interventions_and_gaps() {
    let dir_a = TempDir::new("hash-plain");
    let dir_b = TempDir::new("hash-gap");
    let ride = ride_id();
    let mut plain = SqliteStore::open(db_path(&dir_a)).unwrap();
    plain.open_ride(&header()).unwrap();
    plain.append(&ride, &[sample(1), sample(2)]).unwrap();
    let hash_plain = plain.finalise(&ride).unwrap().content_hash;

    let mut with_gap = SqliteStore::open(db_path(&dir_b)).unwrap();
    with_gap.open_ride(&header()).unwrap();
    with_gap.append(&ride, &[sample(1), sample(2)]).unwrap();
    with_gap
        .append_gap(
            &ride,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(2_000),
                Millis::from_millis(6_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .unwrap();
    let hash_gap = with_gap.finalise(&ride).unwrap().content_hash;
    assert_ne!(
        hash_plain, hash_gap,
        "the content hash covers the stored gap marks"
    );

    let dir_c = TempDir::new("hash-intervention");
    let mut with_pause = SqliteStore::open(db_path(&dir_c)).unwrap();
    with_pause.open_ride(&header()).unwrap();
    with_pause.append(&ride, &[sample(1), sample(2)]).unwrap();
    with_pause
        .append_intervention(
            &ride,
            &RideIntervention::new(Millis::from_millis(1_500), 0, InterventionKind::Pause),
        )
        .unwrap();
    let hash_pause = with_pause.finalise(&ride).unwrap().content_hash;
    assert_ne!(
        hash_plain, hash_pause,
        "the content hash covers the stored interventions"
    );
}

/// BE-32, NFR-02: an interrupted plan writer rolls back — the header and the
/// plan row it wrote without the blocks never become visible.
#[test]
fn an_interrupted_plan_writer_leaves_no_half_plan() {
    let dir = TempDir::new("half-plan");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());
    let ride = ride_id();
    let checksum = PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
    {
        let writer = Connection::open(&path).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE;").unwrap();
        writer
            .execute(
                "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
                 start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
                 start_mode_source, free_ride, plan_checksum) VALUES (?1, 1, 1766000000000, 250, \
                 5, 0, 255, ?2, NULL, 'sim', 'override', 0, ?3)",
                params![ride.as_str(), ZONE_MODEL, checksum.to_string()],
            )
            .unwrap();
        writer
            .execute(
                "INSERT INTO ride_plans (ride_id, workout_id, workout_name, repeat_count, \
                 total_duration_s, plan_checksum) VALUES (?1, 'starter-test', 'Test', NULL, 60, ?2)",
                params![ride.as_str(), checksum.to_string()],
            )
            .unwrap();
        // The writer dies here, before its block rows and commit.
    }
    let store = SqliteStore::open(&path).unwrap();
    assert!(
        store.read_record(&ride).unwrap().is_none(),
        "the uncommitted header and plan row rolled back"
    );
    let raw = Connection::open(&path).unwrap();
    let plans: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_plans", [], |row| row.get(0))
        .unwrap();
    let headers: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(plans, 0, "no half-written plan row becomes visible");
    assert_eq!(headers, 0, "no half-written header becomes visible");
}

/// BE-32, DATA-02, DATA-03: migration 15 rebuilds the stored plan record and
/// the finalisation index on a pre-v0.2 database: exactly the ride with an
/// `ended_by` intervention is backfilled (computed from its stored record),
/// the unfinished ride is left out and stays offered, and the existing plan
/// rows survive with their checksum, workout name and block ordinals.
#[test]
fn migration_15_backfills_ended_rides_and_rebuilds_the_plan_record() {
    let dir = TempDir::new("mig15");
    let path = db_path(&dir);
    let templates = starter_templates();
    let plan = build_plan(&templates[0], None).expect("a starter plan builds");
    let ended_ride = RideId::new("ride-0001").unwrap();
    let unfinished_ride = RideId::new("ride-0002").unwrap();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
            "\n",
            include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
            "\n",
            include_str!("../migrations/0006_remembered_devices.sql"),
            "\n",
            include_str!("../migrations/0007_ride_gaps.sql"),
            "\n",
            include_str!("../migrations/0008_ride_connection_log.sql"),
            "\n",
            include_str!("../migrations/0009_ride_header_free_ride.sql"),
            "\n",
            include_str!("../migrations/0010_library_seed.sql"),
            "\n",
            include_str!("../migrations/0011_planned_entries.sql"),
            "\n",
            include_str!("../migrations/0012_ride_header_plan_checksum.sql"),
            "\n",
            include_str!("../migrations/0013_ride_finalisation_and_restart_gap.sql"),
            "\n",
            include_str!("../migrations/0014_ride_plan.sql"),
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source, free_ride, plan_checksum) VALUES (?1, 1, 1766000000000, 250, \
             5, 0, 255, ?2, NULL, 'sim', 'override', 0, ?3)",
            params![ended_ride.as_str(), ZONE_MODEL, plan.checksum().to_string()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source, free_ride, plan_checksum) VALUES (?1, 1, 1766000060000, 250, \
             0, 0, 250, ?2, NULL, 'sim', 'override', 1, NULL)",
            params![unfinished_ride.as_str(), ZONE_MODEL],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 200, 90, 150)",
            [ended_ride.as_str()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 2, 1000, 'kickr', 'power', 220, 90, 150)",
            [ended_ride.as_str()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_interventions (ride_id, at_ms, block_index, kind, ended_by) \
             VALUES (?1, 2000, 0, 'ended_by', 'athlete')",
            [ended_ride.as_str()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, power_w, \
             cadence_rpm, heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 200, 90, 150)",
            [unfinished_ride.as_str()],
        )
        .unwrap();
        // The v14 marker marked both rides (the old upgrade could not tell a
        // crashed ride from a finished one); migration 15 recomputes it.
        raw.execute(
            "INSERT INTO ride_finalisations (ride_id, last_seq) VALUES (?1, 2), (?2, 1)",
            params![ended_ride.as_str(), unfinished_ride.as_str()],
        )
        .unwrap();
        // The plan row in the migration-14 shape (plan_name / block_index).
        raw.execute(
            "INSERT INTO ride_plans (ride_id, workout_id, plan_name, repeat_count, \
             total_duration_s) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ended_ride.as_str(),
                plan.workout_id.as_str(),
                plan.name.as_str(),
                plan.repeat_count.map(i64::from),
                i64::from(plan.total_duration_s),
            ],
        )
        .unwrap();
        for block in &plan.blocks {
            let (target_kind, from_kind, from_value, to_kind, to_value) = match &block.target {
                TargetSpec::Power(target) => {
                    let (kind, value) = target_parts(*target);
                    ("power", kind, value, None, None)
                }
                TargetSpec::Ramp { from, to } => {
                    let (from_kind, from_value) = target_parts(*from);
                    let (to_kind, to_value) = target_parts(*to);
                    ("ramp", from_kind, from_value, Some(to_kind), Some(to_value))
                }
            };
            raw.execute(
                "INSERT INTO ride_plan_blocks (ride_id, block_index, label, kind, duration_s, \
                 target_kind, from_kind, from_value, to_kind, to_value, cadence_rpm) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    ended_ride.as_str(),
                    block.index as i64,
                    block.label.as_str(),
                    block.kind.as_str(),
                    i64::from(block.duration_s),
                    target_kind,
                    from_kind,
                    from_value,
                    to_kind,
                    to_value,
                    block.cadence_rpm.map(i64::from),
                ],
            )
            .unwrap();
        }
        raw.pragma_update(None, "user_version", 14).unwrap();
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ended_ride).unwrap().expect("ride kept");
    assert_eq!(
        record.plan.as_ref(),
        Some(&RidePlanSnapshot::from_plan(&plan)),
        "migration 15 keeps the stored plan with its checksum, name and ordinals"
    );
    let summary = summarize_ride(&record, None, true);
    assert_eq!(
        store.unfinished_ride().unwrap(),
        Some(unfinished_ride.clone()),
        "the unfinished ride is left out of the finalisation index"
    );

    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let rows: Vec<String> = raw
        .prepare("SELECT ride_id FROM ride_finalisations ORDER BY ride_id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        rows,
        vec![ended_ride.as_str().to_string()],
        "exactly the ended ride is backfilled"
    );
    let (ended, duration, work, avg_power, seq, hash, at): (
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        i64,
        String,
        i64,
    ) = raw
        .query_row(
            "SELECT ended_at_ms, duration_ms, work_kj, avg_power_w, finalised_seq, \
             content_hash, finalised_at_ms FROM ride_finalisations WHERE ride_id = ?1",
            [ended_ride.as_str()],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(ended as u64, summary.ended_at_epoch_ms);
    assert_eq!(duration as u64, summary.duration_ms as u64);
    assert_eq!(work.map(|v| v as u32), summary.work_kj);
    assert_eq!(avg_power.map(|v| watts(v as u16)), summary.avg_power_w);
    assert_eq!(seq, 2);
    assert!(hash.starts_with("fnv1a64:"));
    assert_eq!(at as u64, summary.ended_at_epoch_ms);
    let name: String = raw
        .query_row(
            "SELECT workout_name FROM ride_plans WHERE ride_id = ?1",
            [ended_ride.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, plan.name);

    let err = raw
        .execute(
            "DELETE FROM ride_finalisations WHERE ride_id = ?1",
            [ended_ride.as_str()],
        )
        .expect_err("the finalisation index stays insert-only");
    assert!(err.to_string().contains("ADR-0004"), "{err}");
    // A repeat finalise on the backfilled ride answers the stored row.
    let stored = store.finalise(&ended_ride).unwrap();
    assert_eq!(stored.last_seq, 2);
    assert_eq!(stored.duration_ms, summary.duration_ms as u64);
}

fn target_parts(target: Target) -> (&'static str, i64) {
    match target {
        Target::Absolute(watts) => ("absolute", i64::from(watts.value())),
        Target::PercentFtp(percent) => ("percent_ftp", i64::from(percent)),
    }
}

/// ANA-12 / BE-39: the ride header copies the stored max HR and its source at
/// Start; a ride opened without a max HR stores nulls; changing the athlete's
/// max HR after the ride leaves that ride's header untouched; an invalid bpm
/// and a half-set pair are loud store errors.
#[test]
fn the_ride_header_carries_max_hr_and_source_immutably() {
    let dir = TempDir::new("header-max-hr");
    let path = db_path(&dir);
    let with_hr = RideId::new("ride-0101").unwrap();
    let without_hr = RideId::new("ride-0102").unwrap();
    let invalid = RideId::new("ride-0103").unwrap();

    {
        let mut store = SqliteStore::open(&path).unwrap();
        let mut measured = header();
        measured.ride_id = with_hr.clone();
        measured.started_at_epoch_ms += 1_000;
        let measured = measured.with_max_hr(Some(MaxHr::measured(185).unwrap()));
        store.open_ride(&measured).unwrap();

        let mut plain = header();
        plain.ride_id = without_hr.clone();
        plain.started_at_epoch_ms += 2_000;
        store.open_ride(&plain).unwrap();

        // 0 bpm is outside 1…=255: refused before any row is written.
        let mut bad = header();
        bad.ride_id = invalid.clone();
        bad.started_at_epoch_ms += 3_000;
        bad.max_hr_bpm = Some(0);
        bad.max_hr_source = Some(MaxHrSource::Measured);
        let err = store
            .open_ride(&bad)
            .expect_err("a 0 bpm max HR must be refused");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(
            store.read_record(&invalid).unwrap().is_none(),
            "the refused header wrote no ride"
        );
    }

    let mut store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&with_hr).unwrap().expect("ride kept");
    assert_eq!(record.header.max_hr_bpm, Some(185));
    assert_eq!(record.header.max_hr_source, Some(MaxHrSource::Measured));
    let plain = store.read_record(&without_hr).unwrap().expect("ride kept");
    assert_eq!(plain.header.max_hr_bpm, None);
    assert_eq!(plain.header.max_hr_source, None);

    // Changing the athlete's max HR afterwards touches no ride header.
    store
        .save(&SettingsPatch {
            max_hr: Some(MaxHr::estimated(200).unwrap()),
            ..SettingsPatch::default()
        })
        .unwrap();
    let after = store.read_record(&with_hr).unwrap().expect("ride kept");
    assert_eq!(after.header.max_hr_bpm, Some(185));
    assert_eq!(after.header.max_hr_source, Some(MaxHrSource::Measured));
    assert_eq!(
        after.header, record.header,
        "the finished ride's header is immutable"
    );

    // A corrupt source word in the stored header is a loud read error.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("DROP TRIGGER ride_headers_no_update; PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    raw.execute_batch(&format!(
        "UPDATE ride_headers SET max_hr_source = 'auto' WHERE ride_id = '{}';",
        with_hr.as_str()
    ))
    .unwrap();
    let err = store
        .read_record(&with_hr)
        .expect_err("a corrupt max_hr_source word must be a loud error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("max_hr_source"), "{err}");

    // The schema's insert trigger refuses a half-set max-HR pair on a new
    // header even when a raw INSERT bypasses the adapter.
    let refused = raw.execute(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
         start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, max_hr_source, \
         start_mode, start_mode_source, free_ride, plan_checksum) VALUES \
         ('ride-raw', 1, 1766000000000, 250, 5, 0, 255, ?1, 185, NULL, 'sim', 'override', \
         0, 'fnv1a64:0123456789abcdef')",
        [ZONE_MODEL],
    );
    let err = refused.expect_err("a half-set max-HR pair must be refused");
    assert!(err.to_string().contains("together"), "{err}");
}

/// ANA-12 / Q35 = b (BE-39): a ride finalised with max HR 185 stores five
/// `ride_hr_zone_times` rows whose durations equal BE-30's computation over
/// the resolved heart-rate series; the values survive a reopen; a second
/// finalise writes no second set; UPDATE and DELETE abort by trigger.
#[test]
fn finalise_stores_five_hr_zone_time_rows_for_a_ride_with_max_hr() {
    let dir = TempDir::new("hr-zone-times");
    let path = db_path(&dir);
    let ride = RideId::new("ride-0201").unwrap();
    let no_hr = RideId::new("ride-0202").unwrap();
    let hr_sample = |seq: u64, at_ms: i64, bpm: u8| Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("strap-a"), Metric::HeartRate),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(bpm),
        speed_kmh: None,
    };

    {
        let mut store = SqliteStore::open(&path).unwrap();
        let mut with_hr = header();
        with_hr.ride_id = ride.clone();
        with_hr.started_at_epoch_ms += 10_000;
        let with_hr = with_hr.with_max_hr(Some(MaxHr::measured(185).unwrap()));
        store.open_ride(&with_hr).unwrap();
        // At 185 bpm the bands are 93–111 / 111–130 / 130–148 / 148–167 / 167–185.
        store
            .append(
                &ride,
                &[
                    hr_sample(1, 0, 100),
                    hr_sample(2, 1_000, 100),
                    hr_sample(3, 2_000, 120),
                    hr_sample(4, 3_000, 140),
                    hr_sample(5, 4_000, 170),
                    hr_sample(6, 5_000, 170),
                ],
            )
            .unwrap();
        assert!(
            store.hr_zone_times(&ride).unwrap().is_empty(),
            "no HR-zone rows before finalise"
        );

        let finalised = store.finalise(&ride).unwrap();
        let expected = vec![
            HrZoneTime {
                index: 1,
                duration_ms: 2_000,
            },
            HrZoneTime {
                index: 2,
                duration_ms: 1_000,
            },
            HrZoneTime {
                index: 3,
                duration_ms: 1_000,
            },
            HrZoneTime {
                index: 4,
                duration_ms: 0,
            },
            HrZoneTime {
                index: 5,
                duration_ms: 1_000,
            },
        ];
        assert_eq!(store.hr_zone_times(&ride).unwrap(), expected);
        assert_eq!(
            store
                .hr_zone_times(&ride)
                .unwrap()
                .iter()
                .map(|row| row.duration_ms)
                .sum::<i64>(),
            5_000,
            "the 1 Hz series' five one-second intervals are all attributed"
        );

        // A second finalise returns the same index row and adds no second set.
        assert_eq!(store.finalise(&ride).unwrap(), finalised);
        assert_eq!(store.hr_zone_times(&ride).unwrap(), expected);

        // A ride finalised without a max HR stores zero rows.
        let mut plain = header();
        plain.ride_id = no_hr.clone();
        plain.started_at_epoch_ms += 20_000;
        store.open_ride(&plain).unwrap();
        store
            .append(&no_hr, &[hr_sample(1, 0, 100), hr_sample(2, 1_000, 100)])
            .unwrap();
        store.finalise(&no_hr).unwrap();
        assert!(store.hr_zone_times(&no_hr).unwrap().is_empty());
    }

    let store = SqliteStore::open(&path).unwrap();
    assert_eq!(
        store.hr_zone_times(&ride).unwrap(),
        vec![
            HrZoneTime {
                index: 1,
                duration_ms: 2_000,
            },
            HrZoneTime {
                index: 2,
                duration_ms: 1_000,
            },
            HrZoneTime {
                index: 3,
                duration_ms: 1_000,
            },
            HrZoneTime {
                index: 4,
                duration_ms: 0,
            },
            HrZoneTime {
                index: 5,
                duration_ms: 1_000,
            },
        ],
        "the five band times survive a reopen unchanged"
    );

    let raw = Connection::open(&path).unwrap();
    let count: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_hr_zone_times WHERE ride_id = ?1",
            [ride.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 5, "exactly five rows, one per band (no second set)");
    let other: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_hr_zone_times WHERE ride_id = ?1",
            [no_hr.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(other, 0, "no zone rows for a ride without a max HR");

    let err = raw
        .execute(
            "UPDATE ride_hr_zone_times SET duration_ms = 0 WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("UPDATE on ride_hr_zone_times must abort");
    assert!(err.to_string().contains("insert-only"), "{err}");
    let err = raw
        .execute(
            "DELETE FROM ride_hr_zone_times WHERE ride_id = ?1",
            [ride.as_str()],
        )
        .expect_err("DELETE on ride_hr_zone_times must abort");
    assert!(err.to_string().contains("ADR-0004"), "{err}");
}

/// Q35 = b / BE-39: migration 16 backfills the five `ride_hr_zone_times` rows
/// for a ride already in the finalisation index whose header carries a stored
/// `max_hr_bpm`, and writes none for a finalised ride whose header has none.
#[test]
fn migration_16_backfills_hr_zone_times_for_finalised_rides_with_max_hr() {
    let dir = TempDir::new("migration-16-backfill");
    let path = db_path(&dir);
    let with_hr = RideId::new("ride-0301").unwrap();
    let without_hr = RideId::new("ride-0302").unwrap();
    let unfinished = RideId::new("ride-0303").unwrap();

    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
            "\n",
            include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
            "\n",
            include_str!("../migrations/0006_remembered_devices.sql"),
            "\n",
            include_str!("../migrations/0007_ride_gaps.sql"),
            "\n",
            include_str!("../migrations/0008_ride_connection_log.sql"),
            "\n",
            include_str!("../migrations/0009_ride_header_free_ride.sql"),
            "\n",
            include_str!("../migrations/0010_library_seed.sql"),
            "\n",
            include_str!("../migrations/0011_planned_entries.sql"),
            "\n",
            include_str!("../migrations/0012_ride_header_plan_checksum.sql"),
            "\n",
            include_str!("../migrations/0013_ride_finalisation_and_restart_gap.sql"),
            "\n",
            include_str!("../migrations/0014_ride_plan.sql"),
            "\n",
            include_str!("../migrations/0015_ride_plan_and_finalisation_index.sql"),
        ))
        .unwrap();

        let insert_header = |ride: &RideId, started_ms: i64, max_hr: Option<i64>| {
            raw.execute(
                "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
                 start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
                 start_mode_source, free_ride, plan_checksum) VALUES (?1, 1, ?2, 250, 0, 0, 250, \
                 ?3, ?4, 'sim', 'override', 1, NULL)",
                params![ride.as_str(), started_ms, ZONE_MODEL, max_hr],
            )
            .unwrap();
        };
        insert_header(&with_hr, 1_766_000_000_000, Some(185));
        insert_header(&without_hr, 1_766_000_060_000, None);
        insert_header(&unfinished, 1_766_000_120_000, Some(190));

        // The resolved heart-rate source of the ride with a max HR: one strap
        // holding the heart_rate role, five 1 Hz readings.
        raw.execute(
            "INSERT INTO ride_devices (ride_id, ordinal, device_id, device_name) \
             VALUES (?1, 0, 'strap-a', 'Garmin HR strap')",
            [with_hr.as_str()],
        )
        .unwrap();
        raw.execute(
            "INSERT INTO ride_device_roles (ride_id, device_id, ordinal, role) \
             VALUES (?1, 'strap-a', 0, 'heart_rate')",
            [with_hr.as_str()],
        )
        .unwrap();
        for (seq, at_ms, bpm) in [
            (1, 0, 100),
            (2, 1_000, 100),
            (3, 2_000, 120),
            (4, 3_000, 140),
            (5, 4_000, 140),
        ] {
            raw.execute(
                "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, \
                 heart_rate_bpm) VALUES (?1, ?2, ?3, 'strap-a', 'heart_rate', ?4)",
                params![with_hr.as_str(), seq, at_ms, bpm],
            )
            .unwrap();
        }
        raw.execute(
            "INSERT INTO ride_samples (ride_id, seq, at_ms, device_id, metric, \
             heart_rate_bpm) VALUES (?1, 1, 0, 'kickr', 'power', 150)",
            [without_hr.as_str()],
        )
        .unwrap();

        let insert_finalisation = |ride: &RideId, at_ms: i64| {
            raw.execute(
                "INSERT INTO ride_finalisations (ride_id, ended_at_ms, duration_ms, work_kj, \
                 avg_power_w, finalised_seq, content_hash, finalised_at_ms) \
                 VALUES (?1, ?2, 3000, NULL, NULL, 5, 'fnv1a64:0123456789abcdef', ?2)",
                params![ride.as_str(), at_ms],
            )
            .unwrap();
        };
        insert_finalisation(&with_hr, 1_766_000_003_000);
        insert_finalisation(&without_hr, 1_766_000_061_000);

        raw.pragma_update(None, "user_version", 15).unwrap();
    }

    let store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);

    let rows = store.hr_zone_times(&with_hr).unwrap();
    assert_eq!(
        rows,
        vec![
            HrZoneTime {
                index: 1,
                duration_ms: 2_000,
            },
            HrZoneTime {
                index: 2,
                duration_ms: 1_000,
            },
            HrZoneTime {
                index: 3,
                duration_ms: 1_000,
            },
            HrZoneTime {
                index: 4,
                duration_ms: 0,
            },
            HrZoneTime {
                index: 5,
                duration_ms: 0,
            },
        ],
        "the backfill writes the five band times for a finalised ride with max HR 185"
    );
    assert!(
        store.hr_zone_times(&without_hr).unwrap().is_empty(),
        "a finalised ride without a max HR gets no zone rows"
    );
    assert!(
        store.hr_zone_times(&unfinished).unwrap().is_empty(),
        "an unfinalised ride gets no zone rows"
    );
}

/// Operator 2026-12-27: a stored connection-log row whose event or field word
/// is unknown is skipped when the log is read — the ride record stays readable
/// and the rows on both sides of the corrupt one come back in stored order (no
/// abort of the load, no default).
#[test]
fn a_connection_log_row_with_an_unknown_word_is_skipped_on_read() {
    let dir = TempDir::new("connection-log-skip");
    let path = db_path(&dir);
    let ride = ride_id();
    let before = ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
        at: Millis::from_millis(1_000),
        target: watts(200),
        write: 1,
        outcome: AttemptOutcome::Acknowledged,
    });
    let after = ConnectionLogEntry::from_notice_log_entry(&NoticeLogEntry {
        at: Millis::from_millis(2_000),
        notice_id: "erg-deviation-1".to_owned(),
        event: NoticeLogEvent::Reopened,
    });
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store.open_ride(&header()).unwrap();
        store.append_connection_entry(&ride, &before).unwrap();
    }
    {
        // A row a later version could have written: the column checks pass
        // (a known kind, a non-empty payload) but the state word is not in
        // this build's vocabulary.
        let raw = Connection::open(&path).unwrap();
        raw.execute(
            "INSERT INTO ride_connection_log (ride_id, at_ms, kind, fields) \
             VALUES (?1, 1500, 'device', 'device=kickr\tfrom=ready\tto=teleported')",
            [ride.as_str()],
        )
        .unwrap();
    }
    let mut store = SqliteStore::open(&path).unwrap();
    store.append_connection_entry(&ride, &after).unwrap();
    drop(store);

    let store = SqliteStore::open(&path).unwrap();
    let record = store.read_record(&ride).unwrap().expect("ride kept");
    assert_eq!(
        record.connection_log,
        vec![before, after],
        "the unreadable row is skipped, the readable ones survive in stored order"
    );
}
