//! Proves the real SQLite sync-queue, per-ride sync-state and audit-log
//! adapter (BE-58, SYNC-02, SYNC-07, D-V4-11, ADR-0023) against a real
//! database file: the queue round-trip, `due` filtering and order, the
//! state transitions, the append-only triggers of the audit log, the redacted
//! error text, the typed columns and CHECKs, loud corrupt-data errors,
//! migration 21 on a fresh store and on a store at 20, and the shared port
//! contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{RideId, SyncConflictReason, SyncState};
use sb_ports::{PortError, SyncActor, SyncAuditEntry, SyncDestination, SyncFailure, SyncQueuePort};
use sb_testkit::sync_queue_port_contract;

const DESTINATION: SyncDestination = SyncDestination::Intervals;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-sync-queue-{tag}-{}-{}",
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

fn audit_entry(ride_id: Option<&RideId>, at_ms: i64, actor: SyncActor) -> SyncAuditEntry {
    SyncAuditEntry {
        ride_id: ride_id.cloned(),
        at_ms,
        destination: DESTINATION,
        category: "rideUpload".to_string(),
        event: "upload".to_string(),
        outcome: "uploaded".to_string(),
        http_status: Some(201),
        error_text: None,
        actor,
    }
}

#[test]
fn a_fresh_store_has_no_queue_state_or_audit_rows() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 0);
    assert!(store.due(DESTINATION, 1_000).unwrap().is_empty());
    assert_eq!(store.queue_row(&ride("ride-a"), DESTINATION).unwrap(), None);
    assert_eq!(
        store.ride_state(&ride("ride-a"), DESTINATION).unwrap(),
        None
    );
    let log = store.audit_read(None).unwrap();
    assert_eq!(log.total_count, 0);
    assert!(log.entries.is_empty());

    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "migration 35 is recorded in user_version");
}

#[test]
fn migration_21_applies_on_a_fresh_store_and_on_a_store_at_20() {
    let dir = TempDir::new("mig21");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .enqueue(&ride("ride-a"), DESTINATION, 1_000, "h")
            .unwrap();
        store
            .audit_append(&audit_entry(
                Some(&ride("ride-a")),
                1_000,
                SyncActor::Automatic,
            ))
            .unwrap();
    }
    // Roll the file back to the state a store at 20 has: the three migration
    // 21 tables, the migration 22 table and the migration 23 tables and their
    // triggers gone, user_version 20.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch(
        "DROP TABLE sync_queue;
         DROP TABLE ride_sync_state;
         DROP TABLE sync_audit_log;
         DROP TABLE sync_credentials;
         DROP TABLE ride_sync_conflict_fields;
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
         PRAGMA user_version = 20;",
    )
    .unwrap();
    drop(raw);

    // Opening the store at 20 applies migrations 21, 22 and 23 and the port
    // works.
    let mut store = SqliteStore::open(&path).unwrap();
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    let tables: Vec<String> = raw
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name IN ('sync_queue', 'ride_sync_state', 'sync_audit_log') ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        tables,
        vec![
            "ride_sync_state".to_string(),
            "sync_audit_log".to_string(),
            "sync_queue".to_string()
        ]
    );
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 0);
    store
        .enqueue(&ride("ride-b"), DESTINATION, 2_000, "h")
        .unwrap();
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 1);
}

#[test]
fn the_sync_tables_have_typed_columns_and_checks() {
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
        columns("sync_queue"),
        expected(&[
            ("ride_id", "TEXT", 1),
            ("destination", "TEXT", 2),
            ("queued_at_ms", "INTEGER", 0),
            ("attempts", "INTEGER", 0),
            ("next_attempt_at_ms", "INTEGER", 0),
            ("state", "TEXT", 0),
            ("content_hash", "TEXT", 0),
        ]),
        "sync_queue: typed columns, (ride_id, destination) as the primary key"
    );
    assert_eq!(
        columns("ride_sync_state"),
        expected(&[
            ("ride_id", "TEXT", 1),
            ("destination", "TEXT", 2),
            ("state", "TEXT", 0),
            ("remote_id", "TEXT", 0),
            ("uploaded_at_epoch_ms", "INTEGER", 0),
            ("content_hash", "TEXT", 0),
            ("http_status", "INTEGER", 0),
            ("error_text", "TEXT", 0),
            ("remote_missing", "INTEGER", 0),
            ("updated_at_ms", "INTEGER", 0),
        ]),
        "ride_sync_state: typed columns, (ride_id, destination) as the primary key"
    );
    assert_eq!(
        columns("sync_audit_log"),
        expected(&[
            ("id", "INTEGER", 1),
            ("ride_id", "TEXT", 0),
            ("at_ms", "INTEGER", 0),
            ("destination", "TEXT", 0),
            ("category", "TEXT", 0),
            ("event", "TEXT", 0),
            ("outcome", "TEXT", 0),
            ("http_status", "INTEGER", 0),
            ("error_text", "TEXT", 0),
            ("actor", "TEXT", 0),
        ]),
        "sync_audit_log: typed columns, the nullable ride_id for a per-ride audit"
    );
    for table in ["sync_queue", "ride_sync_state", "sync_audit_log"] {
        for (name, kind, _) in columns(table) {
            assert_ne!(kind, "BLOB", "no blob column is allowed: {table}.{name}");
            assert!(
                !name.to_ascii_lowercase().contains("json"),
                "no JSON column is allowed: {table}.{name}"
            );
            assert!(
                kind == "INTEGER" || kind == "TEXT",
                "every column is a typed column, got {table}.{name} {kind}"
            );
        }
    }

    // The two audit indexes the card names: at_ms and (ride_id, at_ms).
    let indexes: Vec<String> = raw
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'sync_audit_log'",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert!(
        indexes.contains(&"sync_audit_log_by_at".to_string()),
        "{indexes:?}"
    );
    assert!(
        indexes.contains(&"sync_audit_log_by_ride_and_at".to_string()),
        "{indexes:?}"
    );

    // The CHECKs keep unknown words out of the tables.
    let err = raw
        .execute(
            "INSERT INTO sync_queue (ride_id, destination, queued_at_ms, attempts, \
             next_attempt_at_ms, state, content_hash) \
             VALUES ('ride-a', 'garmin', 1, 0, NULL, 'queued', 'h')",
            [],
        )
        .expect_err("an unknown destination is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_queue (ride_id, destination, queued_at_ms, attempts, \
             next_attempt_at_ms, state, content_hash) \
             VALUES ('ride-a', 'intervals', 1, 0, NULL, 'bogus', 'h')",
            [],
        )
        .expect_err("an unknown state word is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO ride_sync_state (ride_id, destination, state, remote_missing, \
             updated_at_ms) VALUES ('ride-a', 'intervals', 'synced', 2, 1)",
            [],
        )
        .expect_err("a remote_missing flag other than 0/1 is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_audit_log (ride_id, at_ms, destination, category, event, \
             outcome, http_status, error_text, actor) \
             VALUES (NULL, 1, 'intervals', 'rideUpload', 'upload', 'uploaded', 999, NULL, 'automatic')",
            [],
        )
        .expect_err("an impossible HTTP status is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_audit_log (ride_id, at_ms, destination, category, event, \
             outcome, http_status, error_text, actor) \
             VALUES (NULL, 1, 'intervals', 'rideUpload', 'upload', 'uploaded', 201, NULL, 'robot')",
            [],
        )
        .expect_err("an unknown actor is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
}

#[test]
fn the_audit_log_is_append_only_update_and_delete_abort() {
    let dir = TempDir::new("audit-append-only");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .audit_append(&audit_entry(
                Some(&ride("ride-a")),
                1_000,
                SyncActor::Automatic,
            ))
            .unwrap();
        store
            .audit_append(&audit_entry(None, 1_100, SyncActor::Manual))
            .unwrap();
        let log = store.audit_read(None).unwrap();
        assert_eq!(log.total_count, 2);
        assert_eq!(log.entries.len(), 2);
    }
    let raw = Connection::open(&path).unwrap();
    let triggers: Vec<String> = raw
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'trigger' \
             AND tbl_name = 'sync_audit_log' ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect();
    assert_eq!(
        triggers,
        vec![
            "sync_audit_log_no_delete".to_string(),
            "sync_audit_log_no_update".to_string()
        ]
    );

    let update = raw
        .execute(
            "UPDATE sync_audit_log SET outcome = 'tampered' WHERE id = 1",
            [],
        )
        .expect_err("an audit row is never updated");
    assert!(update.to_string().contains("append-only"), "{update}");
    let delete = raw
        .execute("DELETE FROM sync_audit_log WHERE id = 1", [])
        .expect_err("an audit row is never deleted");
    assert!(delete.to_string().contains("append-only"), "{delete}");
    let count: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_audit_log", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2, "the two rows are still there");
}

#[test]
fn a_key_in_an_error_text_never_reaches_the_stored_columns() {
    let dir = TempDir::new("redact");
    let path = db_path(&dir);
    let key = "test-key-not-real";
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .enqueue(&ride("ride-a"), DESTINATION, 1_000, "h")
            .unwrap();
        store
            .mark_uploading(&ride("ride-a"), DESTINATION, 1, 1_100)
            .unwrap();
        store
            .record_failure(
                &ride("ride-a"),
                DESTINATION,
                &SyncFailure {
                    attempt: 1,
                    next_attempt_at_ms: Some(2_000),
                    http_status: Some(401),
                    error_text: Some(&format!(
                        "401 Unauthorized: Authorization: Basic *** (API_KEY:{key})"
                    )),
                    at_ms: 1_200,
                },
            )
            .unwrap();
        let mut entry = audit_entry(Some(&ride("ride-a")), 1_200, SyncActor::Automatic);
        entry.http_status = Some(401);
        entry.outcome = "authRejected".to_string();
        entry.error_text = Some(format!("401 Unauthorized: api_key={key}"));
        store.audit_append(&entry).unwrap();

        let state = store
            .ride_state(&ride("ride-a"), DESTINATION)
            .unwrap()
            .unwrap();
        let stored = state.error_text.expect("the error line is stored");
        assert!(!stored.contains(key), "{stored}");
        assert!(stored.contains("••••"), "{stored}");
    }
    // The raw columns carry no key either.
    let raw = Connection::open(&path).unwrap();
    let state_error: String = raw
        .query_row(
            "SELECT error_text FROM ride_sync_state WHERE ride_id = 'ride-a'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        !state_error.contains(key),
        "ride_sync_state.error_text: {state_error}"
    );
    let audit_error: String = raw
        .query_row("SELECT error_text FROM sync_audit_log", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(
        !audit_error.contains(key),
        "sync_audit_log.error_text: {audit_error}"
    );
}

#[test]
fn record_uploaded_writes_the_remote_id_and_time_once_in_the_database() {
    let dir = TempDir::new("uploaded-once");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    let ride_a = ride("ride-a");
    store.enqueue(&ride_a, DESTINATION, 1_000, "h").unwrap();
    store
        .mark_uploading(&ride_a, DESTINATION, 1, 1_100)
        .unwrap();
    store
        .record_uploaded(&ride_a, DESTINATION, "i55751783", 1_200)
        .unwrap();
    store
        .record_uploaded(&ride_a, DESTINATION, "i-other", 1_300)
        .unwrap();
    drop(store);

    let raw = Connection::open(&path).unwrap();
    let row = raw
        .query_row(
            "SELECT state, remote_id, uploaded_at_epoch_ms, updated_at_ms \
             FROM ride_sync_state WHERE ride_id = 'ride-a' AND destination = 'intervals'",
            [],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        row,
        ("synced".to_string(), "i55751783".to_string(), 1_200, 1_200),
        "the remote id and the time are written once"
    );
    let queued: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_queue", [], |row| row.get(0))
        .unwrap();
    assert_eq!(queued, 0, "the queue row is dropped on success");
}

#[test]
fn a_corrupt_stored_word_is_a_loud_error_not_a_default() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        let ride_a = ride("ride-a");
        store.enqueue(&ride_a, DESTINATION, 1_000, "h").unwrap();
        store
            .enqueue(&ride("ride-b"), DESTINATION, 1_100, "h")
            .unwrap();
        store
            .audit_append(&audit_entry(Some(&ride_a), 1_000, SyncActor::Automatic))
            .unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        // The state table is mutable working state, so an UPDATE can plant a
        // corrupt word there.
        raw.execute(
            "UPDATE ride_sync_state SET state = 'bogus' WHERE ride_id = 'ride-a'",
            [],
        )
        .unwrap();
        raw.execute(
            "UPDATE ride_sync_state SET http_status = 999 WHERE ride_id = 'ride-b'",
            [],
        )
        .unwrap();
        // The audit log refuses UPDATE and DELETE (append-only), so the
        // corrupt actor is planted with an INSERT under the disabled CHECK.
        raw.execute(
            "INSERT INTO sync_audit_log (ride_id, at_ms, destination, category, event, \
             outcome, http_status, error_text, actor) \
             VALUES (NULL, 1_100, 'intervals', 'rideUpload', 'auth', 'authRejected', 401, \
             NULL, 'robot')",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .ride_state(&ride("ride-a"), DESTINATION)
        .expect_err("a corrupt state word is a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert!(err.to_string().contains("state"), "{err}");

    let err = store
        .ride_state(&ride("ride-b"), DESTINATION)
        .expect_err("an impossible stored HTTP status is a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert!(err.to_string().contains("http_status"), "{err}");

    let err = store
        .audit_read(None)
        .expect_err("a corrupt actor word is a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert!(err.to_string().contains("robot"), "{err}");
}

#[test]
fn a_ride_that_is_not_queued_is_a_loud_store_error() {
    let dir = TempDir::new("not-queued");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let stray = ride("ride-stray");
    for err in [
        store
            .mark_uploading(&stray, DESTINATION, 1, 1_000)
            .expect_err("no queue row"),
        store
            .record_failure(
                &stray,
                DESTINATION,
                &SyncFailure {
                    attempt: 1,
                    next_attempt_at_ms: None,
                    http_status: None,
                    error_text: None,
                    at_ms: 1_000,
                },
            )
            .expect_err("no queue row"),
    ] {
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("ride-stray"), "{err}");
    }
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 0);
}

#[test]
fn due_breaks_a_queued_at_tie_by_ride_id() {
    let dir = TempDir::new("due-tie");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    for id in ["ride-c", "ride-a", "ride-b"] {
        store.enqueue(&ride(id), DESTINATION, 5_000, "h").unwrap();
    }
    let order: Vec<String> = store
        .due(DESTINATION, 5_000)
        .unwrap()
        .into_iter()
        .map(|job| job.ride_id.as_str().to_string())
        .collect();
    assert_eq!(order, vec!["ride-a", "ride-b", "ride-c"]);
}

#[test]
fn the_sqlite_adapter_passes_the_sync_queue_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    sync_queue_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("sync-queue-contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database")) as Box<dyn SyncQueuePort>
    });
}

#[test]
fn the_sync_state_starts_queued_and_a_conflict_keeps_the_remote_id() {
    let dir = TempDir::new("conflict-keeps-id");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let ride_a = ride("ride-a");
    store.enqueue(&ride_a, DESTINATION, 1_000, "h").unwrap();
    store
        .mark_uploading(&ride_a, DESTINATION, 1, 1_100)
        .unwrap();
    store
        .record_uploaded(&ride_a, DESTINATION, "i55751783", 1_200)
        .unwrap();
    store
        .record_conflict(
            &ride_a,
            DESTINATION,
            SyncConflictReason::RemoteEdited,
            &[],
            1_300,
        )
        .unwrap();
    let state = store.ride_state(&ride_a, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Conflict);
    assert_eq!(state.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(1_200));
    assert!(!state.remote_missing);
}
