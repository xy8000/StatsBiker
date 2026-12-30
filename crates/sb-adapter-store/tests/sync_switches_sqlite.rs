//! Proves the real SQLite sync-switch adapter (BE-53, SYNC-16, D-V4-8,
//! PLT-11) against a real database file: all four switches off at first run,
//! each switch persists across reopen independently, a missing row reads as
//! all off, the typed columns and CHECKs, loud corrupt-data errors, migration
//! 20 on a fresh store and on a store at 19, and the shared port contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_ports::{PortError, SyncDestination, SyncSwitchKind, SyncSwitches, SyncSwitchesPort};
use sb_testkit::sync_switches_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-sync-switches-{tag}-{}-{}",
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
fn a_fresh_store_reads_all_four_switches_off_and_has_no_row() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let switches = store.sync_switches(SyncDestination::Intervals).unwrap();
    assert_eq!(switches, SyncSwitches::ALL_OFF);
    for kind in SyncSwitchKind::ALL {
        assert!(
            !switches.is_on(kind),
            "{} must be off at first run",
            kind.word()
        );
    }
    let raw = Connection::open(db_path(&dir)).unwrap();
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_switches", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 0, "a fresh store carries no sync_switches row yet");
}

#[test]
fn each_switch_persists_across_reopen_independently() {
    for kind in SyncSwitchKind::ALL {
        let dir = TempDir::new(&format!("reopen-{}", kind.word()));
        let path = db_path(&dir);
        {
            let mut store = SqliteStore::open(&path).unwrap();
            let saved = store
                .set_sync_switch(SyncDestination::Intervals, kind, true)
                .unwrap();
            assert_eq!(saved, SyncSwitches::ALL_OFF.with(kind, true));
        }
        let mut reopened = SqliteStore::open(&path).unwrap();
        let loaded = reopened.sync_switches(SyncDestination::Intervals).unwrap();
        assert_eq!(
            loaded,
            SyncSwitches::ALL_OFF.with(kind, true),
            "only {} survives the reopen",
            kind.word()
        );
        for other in SyncSwitchKind::ALL {
            assert_eq!(loaded.is_on(other), other == kind, "{}", other.word());
        }
        // Turning it off again is written and survives another reopen.
        let cleared = reopened
            .set_sync_switch(SyncDestination::Intervals, kind, false)
            .unwrap();
        assert_eq!(cleared, SyncSwitches::ALL_OFF);
        drop(reopened);
        let again = SqliteStore::open(&path).unwrap();
        assert_eq!(
            again.sync_switches(SyncDestination::Intervals).unwrap(),
            SyncSwitches::ALL_OFF
        );
    }
}

#[test]
fn a_missing_row_reads_as_all_off_and_the_first_write_creates_it() {
    let dir = TempDir::new("missing-row");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    // Plant a row and delete it: a missing row must read as all off.
    store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::Metadata, true)
        .unwrap();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute("DELETE FROM sync_switches", []).unwrap();
    }
    assert_eq!(
        store.sync_switches(SyncDestination::Intervals).unwrap(),
        SyncSwitches::ALL_OFF,
        "a missing row reads as all off, never an invented on"
    );

    let saved = store
        .set_sync_switch(
            SyncDestination::Intervals,
            SyncSwitchKind::TemplateLibrary,
            true,
        )
        .unwrap();
    assert_eq!(
        saved,
        SyncSwitches::ALL_OFF.with(SyncSwitchKind::TemplateLibrary, true)
    );
    let raw = Connection::open(&path).unwrap();
    let row = raw
        .query_row(
            "SELECT destination, metadata, planned_workouts, template_library, ride_upload \
             FROM sync_switches",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        row,
        ("intervals".to_string(), 0, 0, 1, 0),
        "the row is created with the value written and the others off"
    );
}

#[test]
fn the_sync_switches_table_has_typed_columns_and_checks() {
    let dir = TempDir::new("table-info");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());

    let raw = Connection::open(&path).unwrap();
    let mut stmt = raw.prepare("PRAGMA table_info(sync_switches)").unwrap();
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
        ("metadata", "INTEGER", 0),
        ("planned_workouts", "INTEGER", 0),
        ("template_library", "INTEGER", 0),
        ("ride_upload", "INTEGER", 0),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, pk)| (name.to_string(), kind.to_string(), *pk))
            .collect::<Vec<_>>(),
        "typed columns, one per switch, destination as the primary key"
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

    // The CHECKs keep an unknown destination and a flag other than 0/1 out;
    // the `strava` destination word is accepted beside `intervals` (BE-80) and
    // the pull-only `garmin` one beside both (BE-83).
    raw.execute(
        "INSERT INTO sync_switches (destination, metadata, planned_workouts, \
         template_library, ride_upload) VALUES ('garmin', 0, 0, 0, 0)",
        [],
    )
    .expect("the garmin destination word stores its own switches row");
    let err = raw
        .execute(
            "INSERT INTO sync_switches (destination, metadata, planned_workouts, \
             template_library, ride_upload) VALUES ('zwift', 0, 0, 0, 0)",
            [],
        )
        .expect_err("an unknown destination is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    raw.execute(
        "INSERT INTO sync_switches (destination, metadata, planned_workouts, \
         template_library, ride_upload) VALUES ('strava', 0, 0, 0, 1)",
        [],
    )
    .expect("the strava destination word stores its own switches row");
    let err = raw
        .execute(
            "INSERT INTO sync_switches (destination, metadata, planned_workouts, \
             template_library, ride_upload) VALUES ('intervals', 0, 0, 0, 2)",
            [],
        )
        .expect_err("a flag other than 0/1 is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
}

#[test]
fn a_corrupt_stored_flag_is_a_loud_read_error_not_a_default() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
            .unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_switches SET ride_upload = 7 WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
    }
    let mut store = SqliteStore::open(&path).unwrap();
    let err = store
        .sync_switches(SyncDestination::Intervals)
        .expect_err("a corrupt flag must be a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent(), "a corrupt read is not retryable");
    assert!(
        err.to_string().contains("ride_upload"),
        "the error names the column: {err}"
    );
    // A write on a corrupt row is refused before the transaction, so the row
    // is not silently repaired into a default on.
    let err = store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::Metadata, true)
        .expect_err("a corrupt row refuses a write too");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
}

#[test]
fn migration_20_applies_on_a_fresh_store_and_on_a_store_at_19() {
    // Fresh store: user_version is the newest migration and sync_switches
    // exists.
    let dir = TempDir::new("mig20");
    let path = db_path(&dir);
    {
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.sync_switches(SyncDestination::Intervals).unwrap(),
            SyncSwitches::ALL_OFF
        );
    }
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "migration 35 is recorded in user_version");
    // Roll back to a store at 19: the migration-20 table and the tables of
    // the later migrations 21 (BE-58), 22 (BE-61) and 23 (BE-65) are gone.
    raw.execute_batch(
        "DROP TABLE sync_switches;
         DROP TABLE sync_field_mapping;
         DROP TABLE import_audit;
         DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values;
         DROP TABLE sync_queue;
         DROP TABLE ride_sync_state;
         DROP TABLE sync_audit_log;
         DROP TABLE sync_credentials;
         DROP TABLE ride_sync_conflict_fields;
         DROP TABLE ride_sync_conflicts;
         DROP TABLE sync_remote_checks;
         DROP TABLE trainer_gear_watts;
         DROP TABLE library_seed_starters;
         DROP TABLE schema_history;
         DROP TABLE setup_state;
         DROP TRIGGER ride_headers_import_provenance_insert;
         ALTER TABLE ride_headers DROP COLUMN import_source;
         ALTER TABLE ride_headers DROP COLUMN import_activity_id;
         ALTER TABLE ride_headers DROP COLUMN import_format;
         DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers;
         DROP TABLE cluster_self;",
    )
    .unwrap();
    raw.pragma_update(None, "user_version", 19).unwrap();
    drop(raw);

    // Opening the store at 19 applies migration 20 (and then 21, 22 and 23)
    // and reads all off.
    let mut store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    assert_eq!(
        store.sync_switches(SyncDestination::Intervals).unwrap(),
        SyncSwitches::ALL_OFF
    );
    assert_eq!(
        store
            .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
            .unwrap(),
        SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true)
    );
}

#[test]
fn the_sqlite_adapter_passes_the_sync_switches_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    sync_switches_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("sync-switches-contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database"))
            as Box<dyn SyncSwitchesPort>
    });
}
