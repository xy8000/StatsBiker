//! Proves the SQLite planned-list adapter (WKT-20, §8.6, §8.10, BE-24)
//! against a real database file: the shared port contract passes, the planned
//! entries and the last-ridden value survive a reopen, the today-forward list
//! is ordered by date with a stable order inside one date, the tables are
//! typed STRICT tables, and a corrupt row is a loud error (PLT-09).

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{CalendarDate, WorkoutId};
use sb_ports::{PlannedEntry, PlannedEntryPort, PortError};
use sb_testkit::planned_entry_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-planned-{tag}-{}-{}",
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

fn id(value: &str) -> WorkoutId {
    WorkoutId::new(value).unwrap()
}

fn date(value: &str) -> CalendarDate {
    CalendarDate::parse(value).unwrap()
}

fn entry(workout: &str, day: &str) -> PlannedEntry {
    PlannedEntry::new(id(workout), date(day))
}

#[test]
fn sqlite_store_passes_the_planned_entry_port_contract() {
    let dir = TempDir::new("contract");
    let mut n = 0u32;
    planned_entry_port_contract(|| {
        n += 1;
        let path = dir.0.join(format!("contract-{n}.db"));
        Box::new(SqliteStore::open(path).expect("a fresh database opens"))
    });
}

#[test]
fn planned_entries_and_last_ridden_survive_a_reopen() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);

    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
        // Added out of date order on purpose: the adapter orders the list.
        store
            .add_planned_entry(&entry("later", "2026-12-20"))
            .unwrap();
        store
            .add_planned_entry(&entry("today", "2026-12-16"))
            .unwrap();
        store
            .add_planned_entry(&entry("past", "2026-12-15"))
            .unwrap();
        store
            .add_planned_entry(&entry("today", "2026-12-16"))
            .unwrap();
        store
            .set_last_ridden(&id("starter-sweet-spot-3x20"))
            .unwrap();

        // NFR-33/ADR-0007: the write is durable on return — an independent
        // connection reads the committed rows before any close.
        let reader = Connection::open(&path).unwrap();
        let planned: i64 = reader
            .query_row("SELECT COUNT(*) FROM planned_entries", [], |row| row.get(0))
            .unwrap();
        assert_eq!(planned, 4, "every added entry is committed on return");
        let last: String = reader
            .query_row(
                "SELECT workout_id FROM last_ridden WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(last, "starter-sweet-spot-3x20");
    }

    let mut reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let listed = reopened.planned_entries_from(&date("2026-12-16")).unwrap();
    assert_eq!(
        listed,
        vec![
            entry("today", "2026-12-16"),
            entry("today", "2026-12-16"),
            entry("later", "2026-12-20"),
        ],
        "§8.10: today forward, date ascending, stable order inside one date"
    );
    assert_eq!(
        reopened
            .last_ridden()
            .unwrap()
            .as_ref()
            .map(WorkoutId::as_str),
        Some("starter-sweet-spot-3x20")
    );
    reopened
        .set_last_ridden(&id("starter-vo2max-30-15"))
        .unwrap();
    assert_eq!(
        reopened
            .last_ridden()
            .unwrap()
            .as_ref()
            .map(WorkoutId::as_str),
        Some("starter-vo2max-30-15"),
        "the next start overwrites the one last-ridden row"
    );
}

/// Migration 11 creates typed STRICT tables with no JSON blob (Q20): one row
/// per planned entry and the one-row last-ridden value.
#[test]
fn the_planned_list_tables_are_typed_strict_columns_and_no_json_blob() {
    let dir = TempDir::new("table-info");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    drop(store);

    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        version, 40,
        "migrations 1 to 36 are recorded in user_version"
    );

    let columns = [
        (
            "planned_entries",
            vec![("workout_id", "TEXT"), ("planned_on", "TEXT")],
        ),
        ("last_ridden", vec![("workout_id", "TEXT")]),
    ];
    for (table, expected) in columns {
        let mut stmt = raw.prepare(&format!("PRAGMA table_info({table})")).unwrap();
        let cols: Vec<(String, String)> = stmt
            .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        for (name, kind) in expected {
            assert!(
                cols.iter().any(|(n, k)| n == name && k == kind),
                "{table} has no typed column {name} {kind}: {cols:?}"
            );
        }
        for (name, kind) in &cols {
            assert_ne!(kind, "BLOB", "no blob column is allowed: {table}.{name}");
            assert!(
                !name.to_ascii_lowercase().contains("json"),
                "no JSON column is allowed: {table}.{name}"
            );
        }
        let strict: String = raw
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            strict.contains("STRICT"),
            "{table} is a STRICT table (Q20): {strict}"
        );
    }
}

/// A stored date that has the `YYYY-MM-DD` shape but is not a day the calendar
/// has (`2026-12-99`) and an empty template id are loud errors, never a
/// silently skipped entry (PLT-09).
#[test]
fn a_corrupt_planned_row_is_a_loud_store_error() {
    let dir = TempDir::new("corrupt-date");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
        store.add_planned_entry(&entry("ok", "2026-12-16")).unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute(
            "INSERT INTO planned_entries (workout_id, planned_on) VALUES ('bad-date', '2026-12-99')",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let err = store
        .planned_entries_from(&date("2026-12-16"))
        .expect_err("an impossible date must not be guessed at");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent(), "PLT-09: a corrupt row is not retryable");
    assert!(err.to_string().contains("planned_on"), "{err}");

    // A calendar-impossible day inside a requested window (`2026-02-30`) is
    // caught the same way, not sorted as February.
    let raw = Connection::open(&path).unwrap();
    raw.execute(
        "DELETE FROM planned_entries WHERE planned_on = '2026-12-99'",
        [],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO planned_entries (workout_id, planned_on) VALUES ('feb-30', '2026-02-30')",
        [],
    )
    .unwrap();
    let err = store
        .planned_entries_from(&date("2026-01-01"))
        .expect_err("2026-02-30 is not a date");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("2026-02-30"), "{err}");
    drop(store);

    // The CHECK refuses an empty template id at the database boundary.
    let dir = TempDir::new("empty-id");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    drop(store);
    let raw = Connection::open(db_path(&dir)).unwrap();
    let refused = raw.execute(
        "INSERT INTO planned_entries (workout_id, planned_on) VALUES ('   ', '2026-12-16')",
        [],
    );
    assert!(
        refused.is_err(),
        "an empty template id is refused by the table's CHECK"
    );
    let refused = raw.execute(
        "INSERT INTO planned_entries (workout_id, planned_on) VALUES ('x', 'tomorrow')",
        [],
    );
    assert!(
        refused.is_err(),
        "a planned_on that is not YYYY-MM-DD is refused by the table's CHECK"
    );
}

/// The migration 10 -> 16 upgrade adds the planned-list tables, the plan
/// checksum column, the finalisation marker, the stored executed plan, the
/// finalisation index and the max-HR columns with the HR-zone times table to
/// an existing store (a database that stopped at user_version 10 opens at the
/// current schema: migration 11 planned entries, migration 12 plan checksum,
/// migration 13 restart recovery, migration 14 the stored plan, migration 15
/// the finalisation index, migration 16 the max-HR pair and HR-zone times).
#[test]
fn opening_a_migration_10_database_adds_the_planned_list() {
    let dir = TempDir::new("upgrade");
    let path = db_path(&dir);
    {
        let _store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        // Rewind to a database written before BE-24, BE-25, BE-27, the
        // BE-27 follow-up, BE-39 and BE-41: none of migrations 11 to 17 has
        // run.
        raw.execute_batch(
            "DROP TRIGGER IF EXISTS ride_headers_no_delete; \
             DROP TRIGGER IF EXISTS ride_devices_no_delete; \
             DROP TRIGGER IF EXISTS ride_device_roles_no_delete; \
             DROP TRIGGER IF EXISTS ride_interventions_no_delete; \
             DROP TRIGGER IF EXISTS ride_samples_no_delete; \
             DROP TRIGGER IF EXISTS ride_gaps_no_delete; \
             DROP TRIGGER IF EXISTS ride_connection_log_no_delete; \
             DROP TRIGGER IF EXISTS ride_finalisations_no_delete; \
             DROP TRIGGER IF EXISTS ride_plans_no_delete; \
             DROP TRIGGER IF EXISTS ride_plan_blocks_no_delete; \
             DROP TRIGGER IF EXISTS ride_hr_zone_times_no_delete; \
             DROP TRIGGER IF EXISTS ride_merges_no_delete; \
             DROP TRIGGER IF EXISTS ride_headers_not_deleted_insert; \
             DROP TABLE ride_merges; \
             DROP TABLE ride_deletions; \
             DROP TABLE sync_switches; \
             DROP TABLE sync_queue; \
             DROP TABLE ride_sync_state; \
             DROP TABLE sync_audit_log; \
             DROP TABLE sync_credentials; \
             DROP TABLE ride_sync_conflict_fields; \
             DROP TABLE ride_sync_conflicts; \
             DROP TABLE sync_remote_checks; \
             DROP TABLE trainer_gear_watts; \
             DROP TABLE library_seed_starters; \
             DROP TABLE schema_history; \
             DROP TABLE setup_state; \
             DROP TABLE sync_field_mapping; \
             DROP TABLE import_audit; DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; \
             DROP TABLE last_ridden; DROP TABLE planned_entries; \
             DROP TABLE ride_plan_blocks; DROP TABLE ride_plans; \
             DROP TABLE ride_hr_zone_times; \
             DROP TRIGGER ride_headers_max_hr_pair_insert; \
             ALTER TABLE ride_headers DROP COLUMN max_hr_source; \
             DROP TABLE ride_finalisations; \
             ALTER TABLE ride_headers DROP COLUMN plan_checksum; \
             DROP TRIGGER ride_headers_import_provenance_insert; \
             ALTER TABLE ride_headers DROP COLUMN import_source; \
             ALTER TABLE ride_headers DROP COLUMN import_activity_id; \
             ALTER TABLE ride_headers DROP COLUMN import_format; \
             ALTER TABLE settings DROP COLUMN retention_policy; \
             DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self;",
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 10).unwrap();
    }

    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert!(
        store
            .planned_entries_from(&date("2026-12-16"))
            .unwrap()
            .is_empty()
    );
    store
        .add_planned_entry(&entry("kept", "2026-12-16"))
        .unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
}
