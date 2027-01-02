//! Proves the schema version, the pre-migration backup, the migration journal
//! and the rollback (BE-69, PLT-09, NFR-24, D-V4-13).
//!
//! A store at the previous version opening on this build takes a byte copy of
//! its database into `<data-dir>/backups/` **before** the migration runs,
//! records the run in `schema_history` and ends at the new version; a fresh
//! store migrates with no backup and one row from 0; a failing migration rolls
//! back and leaves the backup; `rollback_pre_migration` puts the backup back
//! over the database with every ride intact and is refused, loudly, when no
//! backup exists.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sb_adapter_store::{BACKUPS_DIR_NAME, DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt, summarize_ride,
};
use sb_ports::{DeletionReason, PortError, RetentionPort, RideLogPort, SchemaPort};

/// The newest shipped migration this build carries (migration 41: drops the
/// replication meta rows of unfinished rides, issue #801 Card 1).
const CURRENT_VERSION: u32 = 41;
/// The version before it — the store an upgrade finds (migrations 1–27, no
/// `schema_history` table yet).
const PREVIOUS_VERSION: u32 = 27;

/// A wall-clock instant the fixtures are older than (2020-09-13) — the
/// journal instant must be a real one, never a placeholder zero.
const AFTER_2020_MS: i64 = 1_600_000_000_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-schema-{tag}-{}-{}",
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

    fn backups(&self) -> PathBuf {
        self.0.join(BACKUPS_DIR_NAME)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn db_path(dir: &TempDir) -> PathBuf {
    dir.dir().join(DATABASE_FILE_NAME)
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn header(ride: &str, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Kickr".to_string(),
        [DeviceRole::Control, DeviceRole::Power],
    )])
    .with_free_ride()
}

fn power_sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// One finalised free ride in the store, with a sample whose power makes the
/// ride's summary its own.
fn seed_free(store: &mut SqliteStore, ride: &str, started_at_epoch_ms: u64, power_w: u16) {
    let header = header(ride, started_at_epoch_ms);
    let id = ride_id(ride);
    store.open_ride(&header).expect("open the ride");
    store
        .append(&id, &[power_sample(1, 0, power_w)])
        .expect("append a sample");
    store
        .append_intervention(
            &id,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("end the ride");
    store.finalise(&id).expect("finalise the ride");
}

/// Rewind a store to the schema before migration 28: drop what migrations 28
/// and 29 created and record 27 in `user_version`, exactly the file a build
/// without migration 28 left behind.
fn rewind_to_previous_version(dir: &TempDir) {
    let raw = Connection::open(db_path(dir)).expect("the raw connection opens");
    raw.execute_batch(
        "DROP TRIGGER ride_headers_import_provenance_insert; ALTER TABLE ride_headers DROP COLUMN import_source; ALTER TABLE ride_headers DROP COLUMN import_activity_id; ALTER TABLE ride_headers DROP COLUMN import_format; DROP TABLE import_audit; DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; DROP TABLE schema_history; DROP TABLE setup_state; DROP TABLE sync_field_mapping; DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self; PRAGMA user_version = 27;",
    )
    .expect("the store rewinds to the previous schema");
}

/// The backup files under `<data-dir>/backups/`, in name order.
fn backup_files(dir: &TempDir) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.backups())
        .expect("the backup folder reads")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".db"))
        .collect();
    names.sort();
    names
}

/// BE-69, PLT-09: a fresh store (version 0) migrates with **no** backup and
/// one `schema_history` row from 0.
#[test]
fn a_fresh_store_migrates_with_no_backup_and_one_journal_row_from_zero() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the fresh store opens");

    assert!(
        !dir.backups().exists(),
        "a fresh store at version 0 takes no backup"
    );

    let status = store.schema_status().expect("the status reads");
    assert_eq!(status.version, CURRENT_VERSION);
    assert_eq!(status.backup, None, "no backup exists on a fresh store");
    assert_eq!(status.history.len(), 1, "one row for the one run");
    let run = &status.history[0];
    assert_eq!(run.from_version, 0, "a fresh store starts at version 0");
    assert_eq!(run.to_version, CURRENT_VERSION);
    assert_eq!(run.backup_file, None, "the fresh run took no backup");
    assert!(
        run.migrated_at_ms >= AFTER_2020_MS,
        "the run records a real instant: {}",
        run.migrated_at_ms
    );
}

/// BE-69, PLT-09: a store at version N opening a build at N+1 takes a backup
/// file before the migration, writes one `schema_history` row and ends at
/// N+1. The backup is a whole copy of the pre-migration database: version 27,
/// no `schema_history` table, every ride.
#[test]
fn a_store_at_the_previous_version_takes_a_backup_and_one_journal_row_and_ends_at_the_new_version()
{
    let dir = TempDir::new("upgrade");
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
        seed_free(&mut store, "ride-b", 1_766_000_100_000, 230);
    }
    rewind_to_previous_version(&dir);
    assert!(
        !dir.backups().exists(),
        "no backup exists before the migration run"
    );

    let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store migrates to 30");

    let status = store.schema_status().expect("the status reads");
    assert_eq!(status.version, CURRENT_VERSION, "the store ends at N+1");
    assert_eq!(status.history.len(), 1, "one row for the one run");
    let run = &status.history[0];
    assert_eq!(run.from_version, PREVIOUS_VERSION);
    assert_eq!(run.to_version, CURRENT_VERSION);
    assert!(run.migrated_at_ms >= AFTER_2020_MS);
    let name = run
        .backup_file
        .clone()
        .expect("the run records the backup it took");
    assert!(
        name.starts_with(&format!("statsbiker-v{PREVIOUS_VERSION}-")),
        "the backup is named for the version the run started from: {name}"
    );
    assert!(name.ends_with(".db"), "{name}");
    assert_eq!(
        backup_files(&dir),
        vec![name.clone()],
        "exactly one backup file is in the folder"
    );

    // The backup file is the pre-migration store: version 27, no journal
    // table, both rides.
    let raw = Connection::open(dir.backups().join(&name)).expect("the backup opens as a database");
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version reads");
    assert_eq!(version, i64::from(PREVIOUS_VERSION));
    let rides: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .expect("the ride count reads");
    assert_eq!(rides, 2, "the backup carries every ride");
    let journal: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'schema_history'",
            [],
            |row| row.get(0),
        )
        .expect("the schema reads");
    assert_eq!(journal, 0, "the backup predates migration 28");
    drop(raw);

    // The status names the same backup: its version, its rides, its size.
    let backup = status.backup.expect("the status names the backup");
    assert_eq!(backup.file_name, name);
    assert_eq!(backup.version, PREVIOUS_VERSION);
    assert_eq!(backup.rides, 2);
    let byte_count = std::fs::metadata(dir.backups().join(&name))
        .expect("the backup file is there")
        .len();
    assert!(byte_count > 0, "the copy is not empty");
    assert_eq!(backup.byte_count, byte_count);
}

/// BE-69: the backup's ride count leaves out the rides a tombstone deleted —
/// the rides the restored store's history would list.
#[test]
fn the_backup_ride_count_leaves_out_a_tombstoned_ride() {
    let dir = TempDir::new("tombstone");
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-kept", 1_766_000_000_000, 210);
        seed_free(&mut store, "ride-deleted", 1_766_000_100_000, 230);
        store
            .delete_ride(
                &ride_id("ride-deleted"),
                true,
                DeletionReason::Athlete,
                1_766_000_200_000,
            )
            .expect("the confirmed delete writes the tombstone");
    }
    rewind_to_previous_version(&dir);

    let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store migrates to 30");
    let backup = store
        .schema_status()
        .expect("the status reads")
        .backup
        .expect("the run took a backup");
    assert_eq!(
        backup.rides, 1,
        "the tombstoned ride is not a ride of the backup"
    );
    // The damaged row is still a header row; only the count leaves it out.
    let raw = Connection::open(dir.backups().join(&backup.file_name)).unwrap();
    let headers: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .unwrap();
    let tombstones: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_deletions", [], |row| row.get(0))
        .unwrap();
    assert_eq!((headers, tombstones), (1, 1));
}

/// BE-69, PLT-09: a migration that fails rolls its transaction back and
/// leaves the backup of the pre-run store where it is. The store records the
/// old version, the journal has no row, and the rides are untouched.
#[test]
fn a_failed_migration_rolls_back_and_leaves_the_backup() {
    let dir = TempDir::new("failure");
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
    }
    // Rewind to 27 and leave a table in migration 28's way: its CREATE TABLE
    // fails, so its transaction — the journal row included — rolls back.
    {
        let raw = Connection::open(db_path(&dir)).expect("the raw connection opens");
        raw.execute_batch(
            "DROP TABLE schema_history;
             CREATE TABLE schema_history (blocked TEXT);
             PRAGMA user_version = 27;",
        )
        .expect("the store rewinds with a table in the way");
    }

    match SqliteStore::open_in_data_dir(dir.dir()) {
        Err(PortError::Store(message)) => {
            assert!(
                message.contains("migration 28"),
                "the refusal names the failed migration: {message}"
            );
        }
        Err(other) => panic!("expected a store error, got {other:?}"),
        Ok(_) => panic!("a failing migration must not open the store"),
    }

    // Rolled back: still 27, no journal row written, the ride still there.
    let raw = Connection::open(db_path(&dir)).expect("the raw connection opens");
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        version,
        i64::from(PREVIOUS_VERSION),
        "the failed step rolled back"
    );
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM schema_history", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 0, "no journal row survives a failed run");
    let rides: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rides, 1, "the ride is untouched");
    drop(raw);

    // The backup of the pre-run store stays, for the rollback.
    let names = backup_files(&dir);
    assert_eq!(names.len(), 1, "the backup stays: {names:?}");
    assert!(
        names[0].starts_with(&format!("statsbiker-v{PREVIOUS_VERSION}-")),
        "{names:?}"
    );
}

/// BE-69, PLT-09: `rollback_pre_migration` puts the backup back over the
/// database; the store then reads the old version with every ride intact —
/// the count and one summary compared — and the backup file stays for a
/// repeated rollback.
#[test]
fn rollback_restores_the_backup_and_the_store_reads_the_old_version_with_all_rides_intact() {
    let dir = TempDir::new("rollback");
    let summary_a;
    let summary_b;
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
        seed_free(&mut store, "ride-b", 1_766_000_100_000, 230);
        let record_a = store
            .read_record(&ride_id("ride-a"))
            .expect("ride a reads")
            .expect("ride a is stored");
        let record_b = store
            .read_record(&ride_id("ride-b"))
            .expect("ride b reads")
            .expect("ride b is stored");
        summary_a = summarize_ride(&record_a, None, true);
        summary_b = summarize_ride(&record_b, None, true);
    }
    rewind_to_previous_version(&dir);

    // Opening on this build migrates to 30 and keeps the pre-run copy.
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store migrates to 30");
    assert_eq!(
        store.schema_status().expect("the status reads").version,
        CURRENT_VERSION
    );

    store
        .rollback_pre_migration()
        .expect("the rollback restores the backup");

    let status = store.schema_status().expect("the status reads");
    assert_eq!(
        status.version, PREVIOUS_VERSION,
        "the store reads the old version"
    );
    assert!(
        status.history.is_empty(),
        "a v27 store has no schema_history table: {:?}",
        status.history
    );
    let backup = status.backup.expect("the backup file stays in place");
    assert_eq!(backup.version, PREVIOUS_VERSION);
    assert_eq!(backup.rides, 2);

    // Every ride is back: the count and the two summaries.
    let record_a = store
        .read_record(&ride_id("ride-a"))
        .expect("ride a reads")
        .expect("ride a is back");
    assert_eq!(
        summarize_ride(&record_a, None, true),
        summary_a,
        "ride a's summary is unchanged"
    );
    let record_b = store
        .read_record(&ride_id("ride-b"))
        .expect("ride b reads")
        .expect("ride b is back");
    assert_eq!(
        summarize_ride(&record_b, None, true),
        summary_b,
        "ride b's summary is unchanged"
    );
    let raw = Connection::open(db_path(&dir)).expect("the restored database opens");
    let rides: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rides, 2, "every ride of the backup is back");
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        version,
        i64::from(PREVIOUS_VERSION),
        "the file is the v27 backup"
    );
    drop(raw);

    // The backup stayed, so the rollback is repeatable.
    store
        .rollback_pre_migration()
        .expect("a repeated rollback restores the same store");
    let status = store.schema_status().expect("the status reads");
    assert_eq!(status.version, PREVIOUS_VERSION);
    assert_eq!(
        backup_files(&dir).len(),
        1,
        "the backup was copied, not moved"
    );
}

/// BE-69: a rollback without a backup is refused, loudly, and changes
/// nothing — the reason names what is missing.
#[test]
fn a_rollback_without_a_backup_is_refused_and_changes_nothing() {
    let dir = TempDir::new("refused");
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
    seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);

    match store.rollback_pre_migration() {
        Err(PortError::Store(message)) => {
            assert!(
                message.contains("refused") && message.contains("no pre-migration backup"),
                "the refusal names the reason: {message}"
            );
        }
        other => panic!("expected a loud refusal, got {other:?}"),
    }

    // Nothing changed: the fresh store stays at 30 with its ride and no backup.
    let status = store.schema_status().expect("the status reads");
    assert_eq!(status.version, CURRENT_VERSION);
    assert_eq!(status.backup, None);
    assert!(
        store
            .read_record(&ride_id("ride-a"))
            .expect("ride a reads")
            .is_some(),
        "the ride is still there"
    );
}

/// BE-69: when several backup files exist the **newest** — the greatest
/// stamp of the file name — is the one the status names and the rollback
/// restores; files that are not backups this store wrote are ignored.
#[test]
fn the_newest_backup_is_the_one_the_status_names_and_the_rollback_restores() {
    let dir = TempDir::new("newest");
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
    }
    rewind_to_previous_version(&dir);
    drop(SqliteStore::open_in_data_dir(dir.dir()).expect("the store migrates to 30"));

    let taken = dir.backups().join(&backup_files(&dir)[0]);
    // A second backup of the same v27 store with a later stamp, and two files
    // that are not backups at all (a temp file, a note).
    let later = "statsbiker-v27-20991231-235959.db";
    std::fs::copy(&taken, dir.backups().join(later)).expect("the later backup is placed");
    std::fs::write(dir.backups().join(".statsbiker-backup-1-0.tmp"), b"partial").unwrap();
    std::fs::write(dir.backups().join("notes.txt"), b"not a backup").unwrap();

    let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store reopens at 30");
    let status = store.schema_status().expect("the status reads");
    assert_eq!(
        status.version, CURRENT_VERSION,
        "a store at the newest migration migrates nothing"
    );
    let backup = status.backup.expect("a backup is named");
    assert_eq!(backup.file_name, later, "the newest stamp wins");
    assert_eq!(backup.version, PREVIOUS_VERSION);
    assert_eq!(backup.rides, 1);

    store
        .rollback_pre_migration()
        .expect("the rollback restores the newest backup");
    assert_eq!(
        store.schema_status().expect("the status reads").version,
        PREVIOUS_VERSION
    );
}

/// BE-69: a newest backup that is not a readable database is refused loudly
/// with the file named, and the live store is left untouched — the rollback
/// never swaps a broken copy over a working store.
#[test]
fn a_corrupt_newest_backup_is_refused_and_the_live_store_is_untouched() {
    let dir = TempDir::new("corrupt");
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
    }
    rewind_to_previous_version(&dir);
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store migrates to 30");

    let broken = "statsbiker-v27-20991231-235959.db";
    std::fs::write(dir.backups().join(broken), b"not a sqlite database at all").unwrap();

    for outcome in [
        store.schema_status().map(|_| ()),
        store.rollback_pre_migration(),
    ] {
        match outcome {
            Err(PortError::Store(message)) => assert!(
                message.contains("unreadable") && message.contains(broken),
                "the refusal names the backup file: {message}"
            ),
            other => panic!("expected the corrupt backup refused, got {other:?}"),
        }
    }

    // The live database is untouched: still 30, the ride is there.
    assert!(
        store
            .read_record(&ride_id("ride-a"))
            .expect("ride a reads")
            .is_some(),
        "the live store still holds its ride"
    );
    let still_corrupt = store.schema_status();
    assert!(
        matches!(still_corrupt, Err(PortError::Store(_))),
        "the corrupt file is still named: {still_corrupt:?}"
    );
    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, i64::from(CURRENT_VERSION));
}

/// BE-69: a backup folder that cannot be used is a loud error, not a silent
/// migration without a copy — the store stays at the old version.
#[test]
fn an_unusable_backup_folder_stops_the_migration_loudly() {
    let dir = TempDir::new("nofolder");
    {
        let mut store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
    }
    rewind_to_previous_version(&dir);
    // Something else is sitting where the backup folder belongs.
    std::fs::write(dir.backups(), b"not a folder").expect("the file takes the folder's name");

    match SqliteStore::open_in_data_dir(dir.dir()) {
        Err(PortError::Store(message)) => assert!(
            message.contains("could not create the backup folder"),
            "the refusal names the backup folder: {message}"
        ),
        Err(other) => panic!("expected a store error, got {other:?}"),
        Ok(_) => panic!("a store whose backup cannot be taken must not migrate"),
    }

    // Nothing migrated: still 27, the ride is there.
    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, i64::from(PREVIOUS_VERSION));
    let rides: i64 = raw
        .query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rides, 1);
}

/// BE-69: a backup folder that cannot be read is a loud status error too —
/// the status never invents "no backup".
#[test]
fn a_backup_folder_that_cannot_be_read_is_a_loud_status_error() {
    let dir = TempDir::new("badfolder");
    let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
    std::fs::write(dir.backups(), b"not a folder").expect("the file takes the folder's name");

    match store.schema_status() {
        Err(PortError::Store(message)) => assert!(
            message.contains("could not read the backup folder"),
            "the refusal names the folder: {message}"
        ),
        other => panic!("expected a loud status error, got {other:?}"),
    }
}

/// BE-69, PLT-09: a corrupt journal row (a version no schema version can be)
/// is a loud error, never a silent wrap.
#[test]
fn a_corrupt_journal_row_is_a_loud_error() {
    let dir = TempDir::new("corrupt-row");
    {
        let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
        drop(store);
        let raw = Connection::open(db_path(&dir)).unwrap();
        raw.execute(
            "INSERT INTO schema_history (from_version, to_version, migrated_at_ms) \
             VALUES (5000000000, 5000000001, 1)",
            [],
        )
        .expect("the corrupt row is inserted past the CHECKs");
    }
    let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");

    match store.schema_status() {
        Err(PortError::Store(message)) => assert!(
            message.contains("schema_history.from_version") && message.contains("5000000000"),
            "the refusal names the corrupt column: {message}"
        ),
        other => panic!("expected a loud corrupt-row error, got {other:?}"),
    }
}

/// BE-69: a negative `user_version` in the file is a loud error on the status
/// read, never a silent zero.
#[test]
fn a_negative_schema_version_is_reported_loudly() {
    let dir = TempDir::new("negative");
    let store = SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens");
    let raw = Connection::open(db_path(&dir)).unwrap();
    raw.pragma_update(None, "user_version", -1).unwrap();

    match store.schema_status() {
        Err(PortError::Store(message)) => assert!(
            message.contains("schema version -1 is invalid"),
            "the refusal names the version: {message}"
        ),
        other => panic!("expected a loud invalid-version error, got {other:?}"),
    }
}

/// BE-69: `schema_history` is a typed STRICT table — integer columns, a text
/// backup name, no JSON or blob column — and its CHECKs refuse a negative
/// version, an empty run and a negative instant.
#[test]
fn the_schema_history_table_has_typed_columns_and_checks() {
    let dir = TempDir::new("typed");
    drop(SqliteStore::open_in_data_dir(dir.dir()).expect("the store opens"));
    let raw = Connection::open(db_path(&dir)).unwrap();

    let mut statement = raw
        .prepare("PRAGMA table_info(schema_history)")
        .expect("pragma table_info prepares");
    let columns: Vec<(String, String, i64, i64)> = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .expect("table_info queries")
        .map(|row| row.unwrap())
        .collect();
    let expected = [
        ("id", "INTEGER", 0, 1),
        ("from_version", "INTEGER", 1, 0),
        ("to_version", "INTEGER", 1, 0),
        ("migrated_at_ms", "INTEGER", 1, 0),
        ("backup_file", "TEXT", 0, 0),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, notnull, pk)| {
                (name.to_string(), kind.to_string(), *notnull, *pk)
            })
            .collect::<Vec<_>>(),
        "typed columns, the id as primary key (name, type, notnull, pk)"
    );
    for (name, kind, _, _) in &columns {
        assert_ne!(kind, "BLOB", "no blob column is allowed: {name}");
        assert!(
            !name.to_ascii_lowercase().contains("json"),
            "no JSON column is allowed: {name}"
        );
    }
    let sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'schema_history'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(sql.contains("STRICT"), "the table is STRICT: {sql}");
    assert!(sql.contains("AUTOINCREMENT"), "the id counts up: {sql}");

    // The CHECKs refuse a negative version, a run that goes nowhere and a
    // negative instant; a strict type refuses a text version.
    for (sql, why) in [
        (
            "INSERT INTO schema_history (from_version, to_version, migrated_at_ms) \
             VALUES (-1, 28, 1)",
            "a negative from_version",
        ),
        (
            "INSERT INTO schema_history (from_version, to_version, migrated_at_ms) \
             VALUES (27, 27, 1)",
            "a run that ends where it started",
        ),
        (
            "INSERT INTO schema_history (from_version, to_version, migrated_at_ms) \
             VALUES (27, 28, -1)",
            "a negative instant",
        ),
        (
            "INSERT INTO schema_history (from_version, to_version, migrated_at_ms) \
             VALUES ('twenty-seven', 28, 1)",
            "a text version in an INTEGER column",
        ),
    ] {
        assert!(raw.execute(sql, []).is_err(), "the table must refuse {why}");
    }

    // A NULL backup_file is a fresh store's row and is allowed.
    raw.execute(
        "INSERT INTO schema_history (from_version, to_version, migrated_at_ms) \
         VALUES (0, 1, 1)",
        [],
    )
    .expect("a fresh store's row carries no backup file");
}
