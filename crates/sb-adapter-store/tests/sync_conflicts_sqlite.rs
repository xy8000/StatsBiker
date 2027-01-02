//! BE-65 — the SQLite conflict record (SYNC-05, D-V4-11, ADR-0023, migration
//! 23): the `ride_sync_conflicts` row and the insert-only
//! `ride_sync_conflict_fields` evidence over a real database file.
//!
//! Covers migration 23 on a fresh store and on a store at 22, the typed
//! columns and CHECKs, the insert-only triggers of the field table, the
//! conflict round trip (`record_conflict`, `conflict`, `resolve_conflict_row`,
//! `conflict_count`, `synced_rides`), the open-conflict-stays rule and the
//! loud refusal of a second resolve.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{ConflictResolution, RideId, SyncConflictField, SyncConflictReason, SyncState};
use sb_ports::{PortError, SyncDestination, SyncQueuePort};

const DESTINATION: SyncDestination = SyncDestination::Intervals;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-sync-conflicts-{tag}-{}-{}",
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

fn ride(id: &str) -> RideId {
    RideId::new(id).unwrap()
}

fn field(name: &str, local: &str, remote: &str) -> SyncConflictField {
    SyncConflictField {
        field: name.to_string(),
        local_value: local.to_string(),
        remote_value: remote.to_string(),
    }
}

#[test]
fn a_fresh_store_has_no_conflict_rows_and_the_newest_schema_version() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(store.conflict(&ride("ride-a"), DESTINATION).unwrap(), None);
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 0);
    assert!(store.synced_rides(DESTINATION).unwrap().is_empty());

    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41, "migration 35 is recorded in user_version");
    let tables: Vec<String> = raw
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name IN ('ride_sync_conflicts', 'ride_sync_conflict_fields') \
             ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        tables,
        vec![
            "ride_sync_conflict_fields".to_string(),
            "ride_sync_conflicts".to_string()
        ]
    );
}

#[test]
fn migration_23_applies_on_a_store_at_22() {
    let dir = TempDir::new("mig23");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .record_conflict(
                &ride("ride-a"),
                DESTINATION,
                SyncConflictReason::RemoteEdited,
                &[field("name", "Sweet Spot 60", "Sweet Spot")],
                1_000,
            )
            .unwrap();
    }
    // Roll the file back to the shape a store at 22 has: the two migration 23
    // tables (and their triggers) gone, user_version 22.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch(
        "DROP TABLE ride_sync_conflict_fields;
         DROP TABLE ride_sync_conflicts;
         DROP TABLE sync_remote_checks;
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
         PRAGMA user_version = 22;",
    )
    .unwrap();
    drop(raw);

    // Opening the store at 22 applies migration 23 and the port works.
    let mut store = SqliteStore::open(&path).unwrap();
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41);
    let triggers: Vec<String> = raw
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'trigger' \
             AND tbl_name = 'ride_sync_conflict_fields' ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "ride_sync_conflict_fields_no_delete".to_string(),
            "ride_sync_conflict_fields_no_update".to_string()
        ]
    );
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 0);
    assert_eq!(store.conflict(&ride("ride-a"), DESTINATION).unwrap(), None);
    store
        .record_conflict(
            &ride("ride-b"),
            DESTINATION,
            SyncConflictReason::RemoteMissing,
            &[],
            2_000,
        )
        .unwrap();
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 1);
}

#[test]
fn the_conflict_tables_have_typed_columns_checks_and_an_insert_only_field_table() {
    let dir = TempDir::new("table-info");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());

    let raw = Connection::open(&path).unwrap();
    let columns = |table: &str| -> Vec<(String, String, i64)> {
        let mut stmt = raw.prepare(&format!("PRAGMA table_info({table})")).unwrap();
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(5)?,
                ))
            })
            .unwrap();
        rows.map(|row| row.unwrap()).collect()
    };
    let expected = |rows: &[(&str, &str, i64)]| -> Vec<(String, String, i64)> {
        rows.iter()
            .map(|(name, kind, pk)| (name.to_string(), kind.to_string(), *pk))
            .collect()
    };

    assert_eq!(
        columns("ride_sync_conflicts"),
        expected(&[
            ("ride_id", "TEXT", 1),
            ("destination", "TEXT", 2),
            ("reason", "TEXT", 0),
            ("detected_at_ms", "INTEGER", 0),
            ("resolved_at_ms", "INTEGER", 0),
            ("resolution", "TEXT", 0),
        ]),
        "ride_sync_conflicts: typed columns, (ride_id, destination) as the primary key"
    );
    assert_eq!(
        columns("ride_sync_conflict_fields"),
        expected(&[
            ("ride_id", "TEXT", 1),
            ("destination", "TEXT", 2),
            ("field", "TEXT", 3),
            ("local_value", "TEXT", 0),
            ("remote_value", "TEXT", 0),
        ]),
        "ride_sync_conflict_fields: typed columns, (ride_id, destination, field) as the primary key"
    );
    for table in ["ride_sync_conflicts", "ride_sync_conflict_fields"] {
        for (name, kind, _) in columns(table) {
            assert!(
                kind == "INTEGER" || kind == "TEXT",
                "every column is a typed column, got {table}.{name} {kind}"
            );
            assert!(
                !name.to_ascii_lowercase().contains("json"),
                "no JSON column is allowed: {table}.{name}"
            );
        }
    }

    // The CHECKs keep unknown words and half-resolved rows out.
    let err = raw
        .execute(
            "INSERT INTO ride_sync_conflicts \
             (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution) \
             VALUES ('ride-a', 'intervals', 'deleted', 1, NULL, NULL)",
            [],
        )
        .expect_err("an unknown reason is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_sync_conflicts \
             (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution) \
             VALUES ('ride-a', 'intervals', 'remoteEdited', 1, 2, 'ignore')",
            [],
        )
        .expect_err("an unknown resolution is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_sync_conflicts \
             (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution) \
             VALUES ('ride-a', 'intervals', 'remoteEdited', 1, 2, NULL)",
            [],
        )
        .expect_err("a resolved instant without the resolution word is refused");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_sync_conflicts \
             (ride_id, destination, reason, detected_at_ms, resolved_at_ms, resolution) \
             VALUES ('ride-a', 'garmin', 'remoteEdited', 1, NULL, NULL)",
            [],
        )
        .expect_err("an unknown destination is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_sync_conflict_fields \
             (ride_id, destination, field, local_value, remote_value) \
             VALUES ('ride-a', 'intervals', '', 'a', 'b')",
            [],
        )
        .expect_err("an empty field word is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");

    // The field rows are insert-only: every UPDATE and DELETE aborts.
    raw.execute(
        "INSERT INTO ride_sync_conflict_fields \
         (ride_id, destination, field, local_value, remote_value) \
         VALUES ('ride-a', 'intervals', 'name', 'local', 'remote')",
        [],
    )
    .unwrap();
    let update = raw
        .execute(
            "UPDATE ride_sync_conflict_fields SET remote_value = 'tampered' \
             WHERE ride_id = 'ride-a'",
            [],
        )
        .expect_err("a conflict field row is never updated");
    assert!(update.to_string().contains("insert-only"), "{update}");
    // SYNC-18: since migration 37 only a **finalised** ride's rows stay
    // immutable (a never-finalised ride's rows go through the discard); mark
    // the ride finalised so the insert-only field trigger is what refuses the
    // delete.
    raw.execute(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
         start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
         start_mode_source) \
         VALUES ('ride-a', 1, 1796000000000, 250, 0, 0, 250, 'coggan', NULL, 'erg', 'override')",
        [],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO ride_finalisations (ride_id, ended_at_ms, duration_ms, work_kj, \
         avg_power_w, finalised_seq, content_hash, finalised_at_ms) \
         VALUES ('ride-a', 1796000000000, 1000, NULL, NULL, 0, 'fnv1a64:test', 1796000000000)",
        [],
    )
    .unwrap();
    let delete = raw
        .execute(
            "DELETE FROM ride_sync_conflict_fields WHERE ride_id = 'ride-a'",
            [],
        )
        .expect_err("a conflict field row is never deleted");
    assert!(delete.to_string().contains("insert-only"), "{delete}");
    let count: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM ride_sync_conflict_fields",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "the field row is still there");
}

#[test]
fn the_conflict_record_round_trips_through_the_store() {
    let dir = TempDir::new("roundtrip");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let ride_a = ride("ride-a");
    let edited = [
        field("name", "Sweet Spot 60", "Sweet Spot"),
        field("startTime", "2026-12-16T18:00:00Z", "2026-12-16T18:01:30Z"),
        field("duration", "00:42:10", "00:45:00"),
    ];
    store.enqueue(&ride_a, DESTINATION, 1_000, "h").unwrap();
    store
        .record_uploaded(&ride_a, DESTINATION, "i55751783", 1_100)
        .unwrap();
    store
        .record_conflict(
            &ride_a,
            DESTINATION,
            SyncConflictReason::RemoteEdited,
            &edited,
            5_000,
        )
        .unwrap();

    let state = store.ride_state(&ride_a, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Conflict);
    assert_eq!(state.remote_id.as_deref(), Some("i55751783"));
    assert!(!state.remote_missing);
    assert_eq!(store.queue_row(&ride_a, DESTINATION).unwrap(), None);
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 1);

    let conflict = store
        .conflict(&ride_a, DESTINATION)
        .unwrap()
        .expect("the conflict row");
    assert_eq!(conflict.ride_id, ride_a);
    assert_eq!(conflict.destination, DESTINATION);
    assert_eq!(conflict.reason, SyncConflictReason::RemoteEdited);
    assert_eq!(conflict.fields, edited.to_vec(), "fields in recorded order");
    assert_eq!(conflict.detected_at_ms, 5_000);
    assert_eq!(conflict.resolved_at_ms, None);
    assert_eq!(conflict.resolution, None);
    assert!(conflict.is_open());

    // The row is written once per detection: a second call while it is open
    // changes nothing — no duplicate fields, the first instant stands.
    store
        .record_conflict(
            &ride_a,
            DESTINATION,
            SyncConflictReason::RemoteMissing,
            &[field("name", "other", "other")],
            6_000,
        )
        .unwrap();
    assert_eq!(
        store.conflict(&ride_a, DESTINATION).unwrap().unwrap(),
        conflict
    );
    let state = store.ride_state(&ride_a, DESTINATION).unwrap().unwrap();
    assert_eq!(state.updated_at_ms, 5_000);
    assert!(!state.remote_missing);

    // Resolve once with the choice; a second resolve is a loud refusal.
    store
        .resolve_conflict_row(
            &ride_a,
            DESTINATION,
            ConflictResolution::KeepRemoteMetadata,
            7_000,
        )
        .unwrap();
    let closed = store.conflict(&ride_a, DESTINATION).unwrap().unwrap();
    assert_eq!(closed.resolved_at_ms, Some(7_000));
    assert_eq!(
        closed.resolution,
        Some(ConflictResolution::KeepRemoteMetadata)
    );
    assert_eq!(closed.fields, edited.to_vec(), "the evidence stays");
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 0);
    let refused = store
        .resolve_conflict_row(&ride_a, DESTINATION, ConflictResolution::Detach, 7_500)
        .expect_err("a resolved conflict is resolved once");
    assert!(matches!(refused, PortError::Store(_)), "got {refused:?}");
    assert!(refused.is_permanent());
    let unknown = store
        .resolve_conflict_row(
            &ride("ride-never"),
            DESTINATION,
            ConflictResolution::KeepLocal,
            7_600,
        )
        .expect_err("no conflict row, nothing to resolve");
    assert!(matches!(unknown, PortError::Store(_)), "got {unknown:?}");

    // A fresh detection after the resolution replaces the row (new reason and
    // instant, resolution cleared); the field table is insert-only, so the
    // recorded fields keep their first values and a new field follows.
    let later = [
        field("name", "changed", "changed"),
        field("duration", "00:42:10", "00:50:00"),
    ];
    store
        .record_conflict(
            &ride_a,
            DESTINATION,
            SyncConflictReason::RemoteMissing,
            &later,
            8_000,
        )
        .unwrap();
    let reopened = store.conflict(&ride_a, DESTINATION).unwrap().unwrap();
    assert_eq!(reopened.reason, SyncConflictReason::RemoteMissing);
    assert_eq!(reopened.detected_at_ms, 8_000);
    assert_eq!(reopened.resolved_at_ms, None);
    assert_eq!(reopened.resolution, None);
    assert_eq!(
        reopened.fields,
        vec![
            field("name", "Sweet Spot 60", "Sweet Spot"),
            field("startTime", "2026-12-16T18:00:00Z", "2026-12-16T18:01:30Z"),
            field("duration", "00:42:10", "00:45:00"),
        ],
        "insert-only evidence: the first values stay"
    );
    assert_eq!(store.conflict_count(DESTINATION).unwrap(), 1);
    let state = store.ride_state(&ride_a, DESTINATION).unwrap().unwrap();
    assert!(
        state.remote_missing,
        "the new remoteMissing reason sets the flag"
    );
    assert_eq!(state.updated_at_ms, 8_000);
}

#[test]
fn synced_rides_lists_only_the_synced_rides_with_a_remote_id_in_ride_id_order() {
    let dir = TempDir::new("synced-rides");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    for id in ["ride-c", "ride-a", "ride-b"] {
        store
            .record_uploaded(&ride(id), DESTINATION, &format!("i-{id}"), 1_000)
            .unwrap();
    }
    let queued = ride("ride-queued");
    store.enqueue(&queued, DESTINATION, 1_000, "h").unwrap();
    let conflicted = ride("ride-conflicted");
    store
        .record_uploaded(&conflicted, DESTINATION, "i-conflicted", 1_000)
        .unwrap();
    store
        .record_conflict(
            &conflicted,
            DESTINATION,
            SyncConflictReason::RemoteMissing,
            &[],
            2_000,
        )
        .unwrap();

    let synced: Vec<String> = store
        .synced_rides(DESTINATION)
        .unwrap()
        .into_iter()
        .map(|record| record.ride_id.as_str().to_owned())
        .collect();
    assert_eq!(synced, vec!["ride-a", "ride-b", "ride-c"]);
    assert_eq!(store.conflict(&ride("ride-a"), DESTINATION).unwrap(), None);
}
