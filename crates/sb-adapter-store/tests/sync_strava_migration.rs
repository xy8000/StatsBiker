//! BE-80, SYNC-11 — migration 30 widens the sync tables' destination CHECK
//! with the `strava` word.
//!
//! A store at schema version 29 (the migrations 1–29 applied, a row in every
//! sync table) opens on this build: migration 30 rebuilds the eight sync
//! tables with `destination IN ('intervals', 'strava')`, keeps every row,
//! index and trigger, and leaves the append-only audit log and the
//! tombstone-conditioned conflict-field delete trigger exactly as they were.
//! A `strava` row then stores in every table; an unknown destination word is
//! still refused.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::Connection;
use sb_adapter_store::SqliteStore;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-store-strava-migration-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn db(&self) -> PathBuf {
        self.0.join("statsbiker.db")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Build a store at schema version 29: every shipped migration up to 29 is
/// executed in order on a raw connection (the Rust backfill steps of the
/// migration runner only fill derived ride tables, which are empty here).
fn build_store_at_29(path: &std::path::Path) {
    let migrations_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<PathBuf> = fs::read_dir(&migrations_dir)
        .expect("the migrations folder reads")
        .map(|entry| entry.expect("a dir entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sql"))
        .collect();
    files.sort();
    let conn = Connection::open(path).expect("the raw connection opens");
    for file in files {
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a utf-8 file name");
        let version: u32 = name[..4].parse().expect("a numbered migration");
        if version > 29 {
            continue;
        }
        let sql = fs::read_to_string(&file).expect("the migration reads");
        conn.execute_batch(&sql)
            .unwrap_or_else(|error| panic!("migration {name} applies at 29: {error}"));
    }
    conn.pragma_update(None, "user_version", 29_i64)
        .expect("user_version is 29");
    // One row per sync table at version 29, all for `intervals`.
    conn.execute_batch(
        "INSERT INTO sync_switches (destination, metadata, planned_workouts, template_library, ride_upload)
             VALUES ('intervals', 0, 0, 0, 1);
         INSERT INTO sync_queue (ride_id, destination, queued_at_ms, attempts, next_attempt_at_ms, state, content_hash)
             VALUES ('ride-1', 'intervals', 1000, 2, 5000, 'failed', 'fnv1a64:aaaa');
         INSERT INTO ride_sync_state (ride_id, destination, state, remote_id, uploaded_at_epoch_ms, content_hash, http_status, error_text, remote_missing, updated_at_ms)
             VALUES ('ride-2', 'intervals', 'synced', 'i55751783', 2000, 'fnv1a64:bbbb', 201, NULL, 0, 2000);
         INSERT INTO sync_audit_log (ride_id, at_ms, destination, category, event, outcome, http_status, error_text, actor)
             VALUES ('ride-1', 1000, 'intervals', 'rideUpload', 'queue', 'queued', NULL, NULL, 'automatic');
         INSERT INTO sync_credentials (destination, secret_ref, last_four, saved_at_ms, state)
             VALUES ('intervals', 'statsbiker.sync.intervals', 'real', 3000, 'saved');
         INSERT INTO ride_sync_conflicts (ride_id, destination, reason, detected_at_ms)
             VALUES ('ride-2', 'intervals', 'remoteEdited', 4000);
         INSERT INTO ride_sync_conflict_fields (ride_id, destination, field, local_value, remote_value)
             VALUES ('ride-2', 'intervals', 'name', 'Sweet Spot', 'Sweet Spot 60');
         INSERT INTO sync_remote_checks (destination, last_checked_at_ms)
             VALUES ('intervals', 6000);",
    )
    .expect("the version-29 sync rows insert");
}

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .expect("the count reads")
}

#[test]
fn migration_30_widens_the_destination_check_keeps_every_row_index_and_trigger() {
    let dir = TempDir::new("widen");
    build_store_at_29(&dir.db());

    // Opening the store on this build runs migration 30 (with its
    // pre-migration backup of the version-29 file).
    let store = SqliteStore::open(dir.db()).expect("the version-29 store migrates forward");
    drop(store);

    let conn = Connection::open(dir.db()).expect("the verifying connection opens");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 39, "the store is at schema version 35");

    // Every version-29 row survived the table rebuilds unchanged.
    for table in [
        "sync_switches",
        "sync_queue",
        "ride_sync_state",
        "sync_audit_log",
        "sync_credentials",
        "ride_sync_conflicts",
        "ride_sync_conflict_fields",
        "sync_remote_checks",
    ] {
        assert_eq!(count(&conn, table), 1, "{table} kept its row");
    }
    let switches: (i64, i64, i64, i64) = conn
        .query_row(
            "SELECT metadata, planned_workouts, template_library, ride_upload FROM sync_switches WHERE destination = 'intervals'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(switches, (0, 0, 0, 1));
    let queue: (i64, i64, String) = conn
        .query_row(
            "SELECT attempts, next_attempt_at_ms, state FROM sync_queue WHERE ride_id = 'ride-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(queue, (2, 5000, "failed".to_string()));
    let audit_id: (i64, String) = conn
        .query_row("SELECT id, destination FROM sync_audit_log", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!(audit_id, (1, "intervals".to_string()));

    // Every table's index and trigger catalogue is intact.
    for index in [
        "sync_queue_by_destination",
        "ride_sync_state_by_content_hash",
        "sync_audit_log_by_at",
        "sync_audit_log_by_ride_and_at",
        "ride_sync_conflicts_by_destination",
    ] {
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                [index],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(found, 1, "the index {index} exists after the rebuild");
    }
    for trigger in [
        "sync_audit_log_no_update",
        "sync_audit_log_no_delete",
        "ride_sync_conflict_fields_no_update",
        "ride_sync_conflict_fields_no_delete",
    ] {
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND name = ?1",
                [trigger],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(found, 1, "the trigger {trigger} exists after the rebuild");
    }

    // The `strava` destination is now accepted by every sync table.
    conn.execute_batch(
        "INSERT INTO sync_switches (destination, ride_upload) VALUES ('strava', 1);
         INSERT INTO sync_queue (ride_id, destination, queued_at_ms, state, content_hash)
             VALUES ('ride-3', 'strava', 1000, 'queued', 'fnv1a64:cccc');
         INSERT INTO ride_sync_state (ride_id, destination, state, remote_id, uploaded_at_epoch_ms, updated_at_ms)
             VALUES ('ride-3', 'strava', 'synced', '2847193642', 2000, 2000);
         INSERT INTO sync_audit_log (ride_id, at_ms, destination, category, event, outcome, actor)
             VALUES ('ride-3', 1000, 'strava', 'rideUpload', 'queue', 'queued', 'automatic');
         INSERT INTO sync_credentials (destination, secret_ref, last_four, saved_at_ms)
             VALUES ('strava', 'statsbiker.sync.strava', 'real', 3000);
         INSERT INTO ride_sync_conflicts (ride_id, destination, reason, detected_at_ms)
             VALUES ('ride-3', 'strava', 'remoteMissing', 4000);
         INSERT INTO ride_sync_conflict_fields (ride_id, destination, field, local_value, remote_value)
             VALUES ('ride-3', 'strava', 'duration', '00:42:10', '00:45:00');
         INSERT INTO sync_remote_checks (destination, last_checked_at_ms)
             VALUES ('strava', 6000);",
    )
    .expect("the strava rows store in every sync table");
    assert_eq!(count(&conn, "sync_queue"), 2);
    assert_eq!(count(&conn, "sync_audit_log"), 2);

    // An unknown destination word is still refused everywhere. (The `garmin`
    // word is a destination of its own since BE-83, but only of the two tables
    // every destination has — the switches and the credential record — so it
    // is still refused by the queue, the per-ride state, the audit log, the
    // conflict tables and the remote-check stamps.)
    for sql in [
        "INSERT INTO sync_switches (destination) VALUES ('zwift')",
        "INSERT INTO sync_queue (ride_id, destination, queued_at_ms, state, content_hash) VALUES ('ride-x', 'zwift', 1, 'queued', 'h')",
        "INSERT INTO ride_sync_state (ride_id, destination, state, updated_at_ms) VALUES ('ride-x', 'zwift', 'queued', 1)",
        "INSERT INTO sync_audit_log (ride_id, at_ms, destination, category, event, outcome, actor) VALUES ('ride-x', 1, 'zwift', 'c', 'e', 'o', 'automatic')",
        "INSERT INTO sync_credentials (destination, secret_ref, last_four, saved_at_ms) VALUES ('zwift', 'r', 'real', 1)",
        "INSERT INTO ride_sync_conflicts (ride_id, destination, reason, detected_at_ms) VALUES ('ride-x', 'zwift', 'remoteEdited', 1)",
        "INSERT INTO ride_sync_conflict_fields (ride_id, destination, field, local_value, remote_value) VALUES ('ride-x', 'zwift', 'f', 'l', 'r')",
        "INSERT INTO sync_remote_checks (destination, last_checked_at_ms) VALUES ('zwift', 1)",
    ] {
        assert!(
            conn.execute(sql, []).is_err(),
            "an unknown destination is refused: {sql}"
        );
    }
    // The pull-only Garmin destination stores no queue row, no per-ride state
    // and no remote check (BE-83: it never uploads).
    for sql in [
        "INSERT INTO sync_queue (ride_id, destination, queued_at_ms, state, content_hash) VALUES ('ride-x', 'garmin', 1, 'queued', 'h')",
        "INSERT INTO ride_sync_state (ride_id, destination, state, updated_at_ms) VALUES ('ride-x', 'garmin', 'queued', 1)",
        "INSERT INTO sync_remote_checks (destination, last_checked_at_ms) VALUES ('garmin', 1)",
    ] {
        assert!(
            conn.execute(sql, []).is_err(),
            "garmin has no upload table row: {sql}"
        );
    }

    // The append-only audit log still refuses UPDATE and DELETE.
    assert!(
        conn.execute("UPDATE sync_audit_log SET outcome = 'x' WHERE id = 1", [])
            .is_err(),
        "the audit log stays append-only"
    );
    assert!(
        conn.execute("DELETE FROM sync_audit_log WHERE id = 1", [])
            .is_err(),
        "the audit log stays append-only"
    );
    // The conflict-field evidence is insert-only; a delete without a tombstone
    // is refused, and so is an update.
    assert!(
        conn.execute(
            "UPDATE ride_sync_conflict_fields SET local_value = 'x' WHERE ride_id = 'ride-2'",
            []
        )
        .is_err(),
        "the conflict-field evidence stays insert-only"
    );
    // SYNC-18 (migration 37): only a **finalised** ride's conflict fields stay
    // immutable — a never-finalised ride's rows go through the discard; mark
    // ride-2 finalised so the insert-only trigger is what refuses the delete.
    conn.execute_batch(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
            start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
            start_mode_source) \
            VALUES ('ride-2', 1, 1796000000000, 250, 0, 0, 250, 'coggan', NULL, 'erg', 'override');\
         INSERT INTO ride_finalisations (ride_id, ended_at_ms, duration_ms, work_kj, \
            avg_power_w, finalised_seq, content_hash, finalised_at_ms) \
            VALUES ('ride-2', 1796000000000, 1000, NULL, NULL, 0, 'fnv1a64:test', 1796000000000);",
    )
    .expect("a finalised ride-2 header");
    assert!(
        conn.execute(
            "DELETE FROM ride_sync_conflict_fields WHERE ride_id = 'ride-2'",
            []
        )
        .is_err(),
        "a delete without a tombstone is refused"
    );
}

#[test]
fn a_fresh_store_applies_migration_30_with_the_strava_destination_ready() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the fresh store opens");
    drop(store);

    let conn = Connection::open(dir.db()).expect("the verifying connection opens");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 39);
    conn.execute(
        "INSERT INTO sync_switches (destination) VALUES ('strava')",
        [],
    )
    .expect("a fresh store accepts the strava switches row");
    conn.execute(
        "INSERT INTO sync_remote_checks (destination, last_checked_at_ms) VALUES ('strava', 1)",
        [],
    )
    .expect("a fresh store accepts the strava remote-check row");
    assert!(
        conn.execute(
            "INSERT INTO sync_switches (destination) VALUES ('bogus')",
            []
        )
        .is_err()
    );
}
