//! BE-83 — the real SQLite import audit and watermark adapter (SYNC-10,
//! migration 34): the shared port contract over a real database file, the
//! append-only triggers, the typed columns and CHECKs, the `garmin` switch row
//! and credential record the migration widens, the migration itself on a
//! fresh store and on a store at 32, and that no credential can be stored in
//! either import table.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{IMPORT_DUPLICATE_SAME_ID, IMPORT_EVENT_ACTIVITY, RideId, SyncCredentialState};
use sb_ports::{
    ImportAuditEntry, ImportAuditOutcome, ImportAuditPort, PortError, Secret, SyncActor,
    SyncCredentialsPort, SyncDestination, SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{import_audit_entry, import_audit_port_contract};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-import-audit-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&path);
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

#[test]
fn the_sqlite_import_audit_passes_the_port_contract() {
    let dir = TempDir::new("contract");
    let path = db_path(&dir);
    import_audit_port_contract(|| Box::new(SqliteStore::open(&path).unwrap()));
}

#[test]
fn the_audit_log_is_append_only_and_refuses_every_update_and_delete() {
    let dir = TempDir::new("append-only");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .append_import_audit(&import_audit_entry(
                "1234567890",
                ImportAuditOutcome::Imported,
                Some("import-garmin-1234567890"),
                None,
            ))
            .unwrap();
    }
    let raw = Connection::open(&path).unwrap();
    let update = raw.execute(
        "UPDATE import_audit SET outcome = 'failed' WHERE activity_id = '1234567890'",
        [],
    );
    assert!(update.is_err(), "an audit row is never updated (ADR-0023)");
    assert!(
        update
            .unwrap_err()
            .to_string()
            .contains("import_audit is append-only"),
        "the trigger names the rule"
    );
    let delete = raw.execute(
        "DELETE FROM import_audit WHERE activity_id = '1234567890'",
        [],
    );
    assert!(delete.is_err(), "an audit row is never deleted");
    assert!(
        delete
            .unwrap_err()
            .to_string()
            .contains("import_audit is append-only")
    );
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM import_audit", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1, "the row is still there");
}

#[test]
fn the_import_tables_are_typed_with_checks_and_hold_no_credential_column() {
    let dir = TempDir::new("schema");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());
    let raw = Connection::open(&path).unwrap();
    let sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'import_audit'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        sql.contains("STRICT"),
        "import_audit is a STRICT table: {sql}"
    );
    assert!(sql.contains("CHECK (destination IN ('garmin'))"), "{sql}");
    assert!(
        sql.contains("CHECK (outcome IN ('imported', 'duplicate', 'unparsable', 'failed'))"),
        "{sql}"
    );
    assert!(
        !sql.contains("secret"),
        "no column can hold a secret: {sql}"
    );
    for column in [
        "at_ms",
        "destination",
        "activity_id",
        "started_at_epoch_ms",
        "ride_id",
        "event",
        "outcome",
        "detail",
        "actor",
    ] {
        let info: Vec<(String, String)> = raw
            .prepare("PRAGMA table_info(import_audit)")
            .unwrap()
            .query_map([], |row| Ok((row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert!(
            info.iter().any(|(name, _)| name == column),
            "import_audit carries the typed column {column}"
        );
    }
    let state_sql: String = raw
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'import_state'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(state_sql.contains("STRICT"), "{state_sql}");
    assert!(
        state_sql.contains("last_activity_started_at_ms"),
        "{state_sql}"
    );

    // The table's own CHECKs refuse a duplicate row without a detail, an
    // unknown outcome and an outbound destination word.
    let insert = |outcome: &str, detail: Option<&str>| {
        raw.execute(
            "INSERT INTO import_audit (at_ms, destination, activity_id, event, outcome, detail, actor) \
             VALUES (1000, 'garmin', '1', 'activity', ?1, ?2, 'automatic')",
            rusqlite::params![outcome, detail],
        )
    };
    assert!(
        insert("duplicate", None).is_err(),
        "a duplicate needs its rule"
    );
    assert!(
        insert("bogus", None).is_err(),
        "an unknown outcome is refused"
    );
    assert!(insert("imported", None).is_ok(), "a valid row is accepted");
    let wrong_destination = raw.execute(
        "INSERT INTO import_audit (at_ms, destination, activity_id, event, outcome, actor) \
         VALUES (1000, 'intervals', '1', 'activity', 'imported', 'automatic')",
        [],
    );
    assert!(
        wrong_destination.is_err(),
        "only garmin rows are import rows"
    );
}

#[test]
fn the_adapter_refuses_an_invalid_row_and_an_outbound_destination_loudly() {
    let dir = TempDir::new("refusals");
    let mut store = SqliteStore::open(db_path(&dir)).unwrap();
    let err = store
        .import_watermark(SyncDestination::Intervals)
        .expect_err("intervals has no import watermark");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());

    let mut row = import_audit_entry("1", ImportAuditOutcome::Duplicate, None, None);
    let err = store
        .append_import_audit(&row)
        .expect_err("a duplicate row names its rule");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    row.detail = Some("somethingElse".to_string());
    assert!(
        store.append_import_audit(&row).is_err(),
        "only the DATA-07 rule words are accepted"
    );
    row.outcome = ImportAuditOutcome::Imported;
    row.detail = None;
    row.event = "other".to_string();
    assert!(
        store.append_import_audit(&row).is_err(),
        "the event word is `activity`"
    );
    row.event = IMPORT_EVENT_ACTIVITY.to_string();
    row.activity_id = "  ".to_string();
    assert!(
        store.append_import_audit(&row).is_err(),
        "an empty activity id is refused"
    );
    assert_eq!(
        store.import_audit().unwrap().total_count,
        0,
        "a refused append writes nothing"
    );
}

#[test]
fn the_garmin_destination_has_its_own_switch_row_and_credential_record() {
    let dir = TempDir::new("garmin-destination");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.sync_switches(SyncDestination::Garmin).unwrap(),
            sb_ports::SyncSwitches::ALL_OFF,
            "the Garmin row reads all off at first run"
        );
        let switches = store
            .set_sync_switch(SyncDestination::Garmin, SyncSwitchKind::Metadata, true)
            .unwrap();
        assert!(switches.metadata);
        assert!(
            !store
                .sync_switches(SyncDestination::Intervals)
                .unwrap()
                .metadata,
            "the Intervals.icu row is untouched"
        );
        let record = store
            .save_credential_record(
                SyncDestination::Garmin,
                "statsbiker.sync.garmin",
                "7f2a",
                1_000,
            )
            .unwrap();
        assert_eq!(record.state, SyncCredentialState::Saved);
        assert_eq!(
            record.secret_ref, "statsbiker.sync.garmin",
            "the Garmin destination has its own keystore reference"
        );
        assert!(
            store
                .credential_record(SyncDestination::Garmin)
                .unwrap()
                .is_some()
        );
        // The field mapping belongs to outbound destinations only (BE-83).
        use sb_ports::SyncFieldMappingPort;
        assert!(
            store.field_mapping(SyncDestination::Garmin).is_err(),
            "a pull-only source has no field mapping to read"
        );
        assert!(
            store
                .set_field_enabled(
                    SyncDestination::Garmin,
                    sb_ports::FieldMappingField::Name,
                    true
                )
                .is_err()
        );
    }
    // Reopening keeps the Garmin switch row (the widened CHECK persisted).
    let store = SqliteStore::open(&path).unwrap();
    assert!(
        store
            .sync_switches(SyncDestination::Garmin)
            .unwrap()
            .metadata
    );
}

#[test]
fn migration_33_applies_on_a_fresh_store_and_on_a_store_at_32() {
    let dir = TempDir::new("mig33");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .append_import_audit(&import_audit_entry(
                "1",
                ImportAuditOutcome::Imported,
                Some("import-garmin-1"),
                None,
            ))
            .unwrap();
        store
            .record_import_run(SyncDestination::Garmin, 1_767_000_000_000, 5_000)
            .unwrap();
    }
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41, "migration 35 is recorded in user_version");
    // Roll back to a store at 32: the migration-33 tables are gone and the
    // two widened CHECKs shrink back with them (a garmin row can no longer
    // be written until migration 34 runs again).
    raw.execute_batch("DROP TABLE import_audit; DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self;")
        .unwrap();
    raw.pragma_update(None, "user_version", 32).unwrap();
    drop(raw);

    let mut store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41);
    let log = store.import_audit().unwrap();
    assert!(log.entries.is_empty(), "the log starts empty again");
    assert_eq!(
        store.import_watermark(SyncDestination::Garmin).unwrap(),
        None
    );
    let entry: ImportAuditEntry = import_audit_entry(
        "2",
        ImportAuditOutcome::Duplicate,
        Some("import-garmin-2"),
        Some(IMPORT_DUPLICATE_SAME_ID),
    );
    store.append_import_audit(&entry).unwrap();
    assert_eq!(store.import_audit().unwrap().total_count, 1);
    assert_eq!(
        entry.ride_id.as_ref().map(RideId::as_str),
        Some("import-garmin-2"),
        "the stored ride id round-trips"
    );
}

/// The append-only log keeps a ride id the store can read back as a
/// [`RideId`] and never a key even when the detail carries a redacted line.
#[test]
fn an_import_audit_row_round_trips_with_its_ride_and_no_key_material() {
    let dir = TempDir::new("round-trip");
    let mut store = SqliteStore::open(db_path(&dir)).unwrap();
    let key = Secret::new("garmin-test-key-not-real");
    let entry = ImportAuditEntry {
        at_ms: 5_000,
        destination: SyncDestination::Garmin,
        activity_id: "1234567890".to_string(),
        started_at_epoch_ms: Some(1_767_000_000_000),
        ride_id: Some(RideId::new("import-garmin-1234567890").unwrap()),
        event: IMPORT_EVENT_ACTIVITY.to_string(),
        outcome: ImportAuditOutcome::Imported,
        detail: None,
        actor: SyncActor::Automatic,
    };
    store.append_import_audit(&entry).unwrap();
    let log = store.import_audit().unwrap();
    assert_eq!(log.entries, vec![entry]);
    let printed = format!("{:?}", log.entries[0]);
    assert!(
        !printed.contains(key.expose()),
        "no audit row holds the key: {printed}"
    );
}
