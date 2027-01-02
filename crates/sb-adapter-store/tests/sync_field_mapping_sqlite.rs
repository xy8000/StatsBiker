//! Proves the real SQLite field-mapping adapter (BE-81, SYNC-12) against a
//! real database file: the drawn defaults of a fresh store (Description off),
//! each opt-out persists across reopen independently, a missing row reads as
//! the defaults, the typed columns and CHECKs, loud corrupt-data errors,
//! migration 31 on a fresh store and on a store at 30, and the shared port
//! contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_ports::{FieldMapping, FieldMappingField, PortError, SyncDestination, SyncFieldMappingPort};
use sb_testkit::field_mapping_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-field-mapping-{tag}-{}-{}",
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
fn a_fresh_store_reads_the_drawn_defaults_and_has_no_row() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    for destination in SyncDestination::ALL {
        let mapping = store.field_mapping(destination).unwrap();
        assert_eq!(mapping, FieldMapping::defaults(destination));
        assert!(
            !mapping.is_enabled(FieldMappingField::Description),
            "Description is off by default"
        );
        assert_eq!(mapping.enabled_count(), 3);
    }
    let raw = Connection::open(db_path(&dir)).unwrap();
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_field_mapping", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 0, "a fresh store carries no sync_field_mapping row");
}

#[test]
fn each_opt_out_persists_across_reopen_independently() {
    for field in FieldMappingField::ALL {
        let dir = TempDir::new(&format!("reopen-{}", field.word()));
        let path = db_path(&dir);
        let mut expected = FieldMapping::defaults(SyncDestination::Strava);
        let target = !expected.is_enabled(field);
        {
            let mut store = SqliteStore::open(&path).unwrap();
            let saved = store
                .set_field_enabled(SyncDestination::Strava, field, target)
                .unwrap();
            expected.set_enabled(field, target);
            assert_eq!(saved, expected);
        }
        let mut reopened = SqliteStore::open(&path).unwrap();
        let loaded = reopened.field_mapping(SyncDestination::Strava).unwrap();
        assert_eq!(
            loaded,
            expected,
            "only {} changes and survives the reopen",
            field.word()
        );
        assert_eq!(
            reopened.field_mapping(SyncDestination::Intervals).unwrap(),
            FieldMapping::defaults(SyncDestination::Intervals),
            "the other destination keeps its defaults"
        );
        // Flip it back: the write lands and survives another reopen.
        let restored = reopened
            .set_field_enabled(SyncDestination::Strava, field, !target)
            .unwrap();
        assert_eq!(restored, FieldMapping::defaults(SyncDestination::Strava));
        drop(reopened);
        let again = SqliteStore::open(&path).unwrap();
        assert_eq!(
            again.field_mapping(SyncDestination::Strava).unwrap(),
            FieldMapping::defaults(SyncDestination::Strava)
        );
    }
}

#[test]
fn a_missing_row_reads_as_the_defaults_and_the_first_write_creates_it() {
    let dir = TempDir::new("missing-row");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .set_field_enabled(
            SyncDestination::Intervals,
            FieldMappingField::Description,
            true,
        )
        .unwrap();
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute("DELETE FROM sync_field_mapping", []).unwrap();
    }
    assert_eq!(
        store.field_mapping(SyncDestination::Intervals).unwrap(),
        FieldMapping::defaults(SyncDestination::Intervals),
        "a missing row reads as the drawn defaults"
    );
    let saved = store
        .set_field_enabled(SyncDestination::Intervals, FieldMappingField::Name, false)
        .unwrap();
    let mut expected = FieldMapping::defaults(SyncDestination::Intervals);
    expected.set_enabled(FieldMappingField::Name, false);
    assert_eq!(saved, expected);
    let raw = Connection::open(&path).unwrap();
    let row = raw
        .query_row(
            "SELECT destination, name_source, name_enabled, description_source, \
                    description_enabled, privacy_source, privacy_enabled, sport_type_source, \
                    sport_type_enabled FROM sync_field_mapping",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, i64>(8)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        row,
        (
            "intervals".to_string(),
            "Ride title".to_string(),
            0,
            "Ride notes".to_string(),
            0,
            "Private".to_string(),
            1,
            "Ride".to_string(),
            1,
        ),
        "the row is created with the value written and the drawn defaults for the rest"
    );
}

#[test]
fn the_sync_field_mapping_table_has_typed_columns_and_checks() {
    let dir = TempDir::new("table-info");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());

    let raw = Connection::open(&path).unwrap();
    let mut stmt = raw
        .prepare("PRAGMA table_info(sync_field_mapping)")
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
        ("name_source", "TEXT", 0),
        ("name_enabled", "INTEGER", 0),
        ("description_source", "TEXT", 0),
        ("description_enabled", "INTEGER", 0),
        ("privacy_source", "TEXT", 0),
        ("privacy_enabled", "INTEGER", 0),
        ("sport_type_source", "TEXT", 0),
        ("sport_type_enabled", "INTEGER", 0),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, pk)| (name.to_string(), kind.to_string(), *pk))
            .collect::<Vec<_>>(),
        "typed columns, one source and one flag per field, destination as the key"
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

    let insert = "INSERT INTO sync_field_mapping (destination, name_source, name_enabled, \
         description_source, description_enabled, privacy_source, privacy_enabled, \
         sport_type_source, sport_type_enabled) VALUES ";
    let err = raw
        .execute(
            &format!(
                "{insert}('garmin', 'Ride title', 1, 'Ride notes', 0, 'Private', 1, 'Ride', 1)"
            ),
            [],
        )
        .expect_err("an unknown destination is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    raw.execute(
        &format!("{insert}('strava', 'Ride title', 1, 'Ride notes', 0, 'Private', 1, 'Ride', 1)"),
        [],
    )
    .expect("the strava destination word stores its own mapping row");
    let err = raw
        .execute(
            &format!(
                "{insert}('intervals', 'Ride title', 2, 'Ride notes', 0, 'Private', 1, 'Ride', 1)"
            ),
            [],
        )
        .expect_err("a flag other than 0/1 is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            &format!("{insert}('intervals', '', 1, 'Ride notes', 0, 'Private', 1, 'Ride', 1)"),
            [],
        )
        .expect_err("an empty source value is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
}

#[test]
fn a_corrupt_stored_flag_is_a_loud_read_error_not_a_default() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .set_field_enabled(
                SyncDestination::Intervals,
                FieldMappingField::Description,
                true,
            )
            .unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_field_mapping SET description_enabled = 7 WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
    }
    let mut store = SqliteStore::open(&path).unwrap();
    let err = store
        .field_mapping(SyncDestination::Intervals)
        .expect_err("a corrupt flag must be a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent(), "a corrupt read is not retryable");
    assert!(
        err.to_string().contains("description_enabled"),
        "the error names the column: {err}"
    );
    // A write on a corrupt row is refused before the transaction, so the row
    // is not silently repaired into a default.
    let err = store
        .set_field_enabled(SyncDestination::Intervals, FieldMappingField::Name, true)
        .expect_err("a corrupt row refuses a write too");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
}

#[test]
fn a_corrupt_empty_source_value_is_a_loud_read_error_not_a_default() {
    let dir = TempDir::new("corrupt-source");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .set_field_enabled(SyncDestination::Intervals, FieldMappingField::Privacy, true)
            .unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_field_mapping SET privacy_source = '' WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .field_mapping(SyncDestination::Intervals)
        .expect_err("an empty stored source value must be a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert!(
        err.to_string().contains("privacy_source"),
        "the error names the column: {err}"
    );
}

#[test]
fn migration_31_applies_on_a_fresh_store_and_on_a_store_at_30() {
    // Fresh store: user_version is 31 and the table exists.
    let dir = TempDir::new("mig31");
    let path = db_path(&dir);
    {
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.field_mapping(SyncDestination::Intervals).unwrap(),
            FieldMapping::defaults(SyncDestination::Intervals)
        );
    }
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41, "migration 35 is recorded in user_version");
    // Roll back to a store at 30: only the migration-31 table is gone.
    raw.execute("DROP TABLE sync_field_mapping", []).unwrap();
    raw.execute("DROP TABLE cluster_replication_cursors", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_replication_tombstones", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_replication_meta", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_peers", []).unwrap();
    raw.execute("DROP TABLE cluster_self", []).unwrap();
    raw.execute("DROP TABLE cluster_session_permits", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_session_members", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_session_meta", []).unwrap();
    raw.execute("DROP TABLE cluster_link_state", []).unwrap();
    undo_import_provenance(&raw);
    raw.pragma_update(None, "user_version", 30).unwrap();
    drop(raw);

    let mut store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41);
    assert_eq!(
        store.field_mapping(SyncDestination::Intervals).unwrap(),
        FieldMapping::defaults(SyncDestination::Intervals)
    );
    let mut expected = FieldMapping::defaults(SyncDestination::Strava);
    expected.set_enabled(FieldMappingField::Description, true);
    assert_eq!(
        store
            .set_field_enabled(
                SyncDestination::Strava,
                FieldMappingField::Description,
                true
            )
            .unwrap(),
        expected
    );
}

#[test]
fn the_sqlite_adapter_passes_the_field_mapping_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    field_mapping_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("field-mapping-contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database"))
            as Box<dyn SyncFieldMappingPort>
    });
}

/// Migration 32 added the three import-provenance columns to `ride_headers`
/// and the trigger that keeps them whole (BE-82). A rewind that re-runs the
/// pending migrations undoes them first: `ADD COLUMN` has no `IF NOT EXISTS`
/// and the column drop needs the trigger gone.
fn undo_import_provenance(raw: &rusqlite::Connection) {
    raw.execute_batch(
        "DROP TRIGGER ride_headers_import_provenance_insert;
         ALTER TABLE ride_headers DROP COLUMN import_source;
         ALTER TABLE ride_headers DROP COLUMN import_activity_id;
         ALTER TABLE ride_headers DROP COLUMN import_format;
         DROP TABLE import_audit;
         DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values;",
    )
    .unwrap();
}
