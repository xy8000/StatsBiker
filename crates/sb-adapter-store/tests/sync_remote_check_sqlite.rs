//! Proves the real SQLite remote-check cadence stamp adapter (BE-65
//! follow-up, SYNC-05): a fresh store reads `None` for every destination, a
//! recorded instant persists across reopen and is replaced by a later pass,
//! the typed column and destination CHECK, migration 25 on a fresh store and
//! on a store at 24, and the shared port contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_ports::{SyncDestination, SyncRemoteCheckPort};
use sb_testkit::sync_remote_check_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-sync-remote-check-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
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

#[test]
fn a_fresh_store_reads_no_pass_and_has_no_row() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(
        store
            .remote_check_last_checked_at(SyncDestination::Intervals)
            .unwrap(),
        None,
        "a fresh store has no pass yet, so the first run checks"
    );
    let raw = Connection::open(db_path(&dir)).unwrap();
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_remote_checks", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(
        rows, 0,
        "a fresh store carries no sync_remote_checks row yet"
    );
}

#[test]
fn the_recorded_instant_persists_across_reopen_and_is_replaced() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        let stored = store
            .record_remote_check(SyncDestination::Intervals, 1_797_444_000_000)
            .unwrap();
        assert_eq!(stored, 1_797_444_000_000);
    }
    let mut reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(
        reopened
            .remote_check_last_checked_at(SyncDestination::Intervals)
            .unwrap(),
        Some(1_797_444_000_000),
        "the pass instant survives the reopen"
    );
    let replaced = reopened
        .record_remote_check(SyncDestination::Intervals, 1_797_447_600_000)
        .unwrap();
    assert_eq!(replaced, 1_797_447_600_000);
    assert_eq!(
        reopened
            .remote_check_last_checked_at(SyncDestination::Intervals)
            .unwrap(),
        Some(1_797_447_600_000),
        "a later pass replaces the stored instant"
    );
}

#[test]
fn the_sync_remote_checks_table_has_typed_columns_and_checks() {
    let dir = TempDir::new("table-info");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .record_remote_check(SyncDestination::Intervals, 1_000)
            .unwrap();
    }
    let raw = Connection::open(&path).unwrap();
    let mut stmt = raw
        .prepare("PRAGMA table_info(sync_remote_checks)")
        .unwrap();
    let columns: Vec<(String, String, i64)> = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    let expected = [
        ("destination", "TEXT", 1),
        ("last_checked_at_ms", "INTEGER", 0),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, pk)| (name.to_string(), kind.to_string(), *pk))
            .collect::<Vec<_>>(),
        "typed columns, destination as the primary key"
    );
    for (name, kind, _) in &columns {
        assert_ne!(kind, "BLOB", "no blob column is allowed: {name}");
        assert!(
            !name.to_ascii_lowercase().contains("json"),
            "no JSON column is allowed: {name}"
        );
        assert!(
            kind == "INTEGER" || kind == "TEXT",
            "every column is a typed column, got {name} {kind}"
        );
    }
    // One row per destination: the CHECK keeps an unknown destination out and
    // the primary key refuses a second row for the interval.
    let err = raw
        .execute(
            "INSERT INTO sync_remote_checks (destination, last_checked_at_ms) \
             VALUES ('garmin', 1)",
            [],
        )
        .expect_err("an unknown destination is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_remote_checks (destination, last_checked_at_ms) \
             VALUES ('intervals', 2)",
            [],
        )
        .expect_err("a second row for the destination is refused");
    assert!(
        err.to_string().contains("UNIQUE") || err.to_string().contains("PRIMARY"),
        "{err}"
    );
}

#[test]
fn migration_25_applies_on_a_fresh_store_and_on_a_store_at_24() {
    let dir = TempDir::new("mig25");
    let path = db_path(&dir);
    {
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store
                .remote_check_last_checked_at(SyncDestination::Intervals)
                .unwrap(),
            None
        );
    }
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "the newest shipped migration is recorded");
    // Roll back to a store at 24: the migration-25 table is gone.
    raw.execute_batch(
        "DROP TABLE sync_remote_checks;
         DROP TABLE sync_field_mapping;
         DROP TABLE import_audit;
         DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values;
         DROP TABLE trainer_gear_watts;
         DROP TABLE library_seed_starters;
         DROP TABLE schema_history;
         DROP TRIGGER ride_headers_import_provenance_insert;
         ALTER TABLE ride_headers DROP COLUMN import_source;
         ALTER TABLE ride_headers DROP COLUMN import_activity_id;
         ALTER TABLE ride_headers DROP COLUMN import_format;
         DROP TABLE setup_state;
         DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers;
         DROP TABLE cluster_self;
         PRAGMA user_version = 24;",
    )
    .unwrap();
    drop(raw);

    // Opening the store at 24 applies migration 25 and reads no pass yet.
    let mut store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    assert_eq!(
        store
            .remote_check_last_checked_at(SyncDestination::Intervals)
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .record_remote_check(SyncDestination::Intervals, 4_000)
            .unwrap(),
        4_000
    );
}

#[test]
fn the_sqlite_adapter_passes_the_sync_remote_check_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    sync_remote_check_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("sync-remote-check-contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database"))
            as Box<dyn SyncRemoteCheckPort>
    });
}
