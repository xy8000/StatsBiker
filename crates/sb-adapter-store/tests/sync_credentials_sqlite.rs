//! Proves the real SQLite credential-record adapter (BE-61, SYNC-09,
//! D-V4-12, Q41 = a, Q42 = a) against a real database file: a fresh store
//! reads no credential, save / rotation / rejection / clear round-trip across
//! a reopen, the typed columns hold no key and no JSON blob, the CHECKs refuse
//! bad words and lengths, a corrupt row is a loud error, migration 22 applies
//! on a fresh store and on a store at 21, clearing the record leaves the queue
//! rows and the switches alone, the shared port contract passes, and no dump
//! of the table, the database file or the full store carries the key.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, FullStoreExport, SqliteStore, TemplateFolder};
use sb_domain::RideId;
use sb_ports::{
    PortError, Secret, SecretPort, StoreExportPort, SyncCredentialRecord, SyncCredentialState,
    SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitches,
    SyncSwitchesPort,
};
use sb_testkit::{InMemorySecrets, secret_port_contract, sync_credentials_port_contract};

const DESTINATION: SyncDestination = SyncDestination::Intervals;
const REFERENCE: &str = "statsbiker.sync.intervals";
const DUMMY_KEY: &str = "test-key-not-real";

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-sync-credentials-{tag}-{}-{}",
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
fn a_fresh_store_reads_no_credential_and_has_no_row() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(store.credential_record(DESTINATION).unwrap(), None);

    let raw = Connection::open(db_path(&dir)).unwrap();
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_credentials", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 0, "a fresh store carries no credential record");
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41, "migration 35 is recorded in user_version");
}

#[test]
fn migration_22_applies_on_a_fresh_store_and_on_a_store_at_21() {
    let dir = TempDir::new("mig22");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .save_credential_record(DESTINATION, REFERENCE, "7f2a", 1_000)
            .unwrap();
    }
    // Roll the file back to a store at 21: the migration-22 and migration-23
    // tables are gone.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch(
        "DROP TABLE sync_credentials;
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
         PRAGMA user_version = 21;",
    )
    .unwrap();
    drop(raw);

    // Opening the store at 21 applies migration 22 (and then 23) and the port
    // works.
    let mut store = SqliteStore::open(&path).unwrap();
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41);
    assert_eq!(store.credential_record(DESTINATION).unwrap(), None);
    let saved = store
        .save_credential_record(DESTINATION, REFERENCE, "7f2a", 1_000)
        .unwrap();
    assert_eq!(saved.state, SyncCredentialState::Saved);
}

#[test]
fn a_saved_record_survives_a_reopen_and_rotation_replaces_it() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        let saved = store
            .save_credential_record(DESTINATION, REFERENCE, "7f2a", 1_000)
            .unwrap();
        assert_eq!(
            saved,
            SyncCredentialRecord {
                destination: DESTINATION,
                secret_ref: REFERENCE.to_string(),
                last_four: "7f2a".to_string(),
                saved_at_ms: 1_000,
                state: SyncCredentialState::Saved,
            }
        );
    }
    let mut reopened = SqliteStore::open(&path).unwrap();
    let loaded = reopened
        .credential_record(DESTINATION)
        .unwrap()
        .expect("the record survives the reopen");
    assert_eq!(loaded.last_four, "7f2a");
    assert_eq!(loaded.saved_at_ms, 1_000);
    assert_eq!(loaded.state, SyncCredentialState::Saved);

    // Rotation: the same destination's row is replaced, state `saved`.
    let rotated = reopened
        .save_credential_record(DESTINATION, REFERENCE, "9f3c", 2_000)
        .unwrap();
    assert_eq!(rotated.last_four, "9f3c");
    assert_eq!(rotated.saved_at_ms, 2_000);
    assert_eq!(rotated.state, SyncCredentialState::Saved);
    assert_eq!(
        reopened.credential_record(DESTINATION).unwrap(),
        Some(rotated)
    );
    let raw = Connection::open(&path).unwrap();
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM sync_credentials", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 1, "one row per destination");
}

#[test]
fn mark_rejected_and_clear_round_trip_in_the_database() {
    let dir = TempDir::new("rejected");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .save_credential_record(DESTINATION, REFERENCE, "7f2a", 1_000)
        .unwrap();
    let rejected = store.mark_rejected(DESTINATION).unwrap();
    assert_eq!(rejected.state, SyncCredentialState::Rejected);
    assert_eq!(rejected.secret_ref, REFERENCE);
    assert_eq!(rejected.last_four, "7f2a");
    assert_eq!(rejected.saved_at_ms, 1_000);
    drop(store);

    let raw = Connection::open(&path).unwrap();
    let state: String = raw
        .query_row(
            "SELECT state FROM sync_credentials WHERE destination = 'intervals'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "rejected");
    drop(raw);

    let mut reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(
        reopened
            .credential_record(DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncCredentialState::Rejected
    );
    // A missing record cannot turn rejected.
    reopened.clear_credential_record(DESTINATION).unwrap();
    assert_eq!(reopened.credential_record(DESTINATION).unwrap(), None);
    reopened.clear_credential_record(DESTINATION).unwrap();
    let err = reopened
        .mark_rejected(DESTINATION)
        .expect_err("no record to reject");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
}

#[test]
fn clearing_the_record_leaves_the_queue_rows_and_the_switches_alone() {
    let dir = TempDir::new("clear-keeps-queue");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let ride = RideId::new("ride-a").unwrap();
    store
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .unwrap();
    store.enqueue(&ride, DESTINATION, 1_000, "h").unwrap();
    store
        .save_credential_record(DESTINATION, REFERENCE, "7f2a", 1_100)
        .unwrap();

    store.clear_credential_record(DESTINATION).unwrap();

    assert_eq!(store.credential_record(DESTINATION).unwrap(), None);
    assert_eq!(
        store.sync_switches(DESTINATION).unwrap(),
        SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true),
        "the switches are the Disconnect path's own call, not the record clear"
    );
    let row = store
        .queue_row(&ride, DESTINATION)
        .unwrap()
        .expect("the queue row stays");
    assert_eq!(row.queued_at_ms, 1_000);
    assert_eq!(store.pending_count(DESTINATION).unwrap(), 1);
    assert_eq!(
        store
            .ride_state(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .content_hash
            .as_deref(),
        Some("h")
    );
}

#[test]
fn the_sync_credentials_table_has_typed_columns_and_checks_and_no_key_column() {
    let dir = TempDir::new("table-info");
    let path = db_path(&dir);
    drop(SqliteStore::open(&path).unwrap());

    let raw = Connection::open(&path).unwrap();
    let mut stmt = raw.prepare("PRAGMA table_info(sync_credentials)").unwrap();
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
        ("secret_ref", "TEXT", 0),
        ("last_four", "TEXT", 0),
        ("saved_at_ms", "INTEGER", 0),
        ("state", "TEXT", 0),
    ];
    assert_eq!(
        columns,
        expected
            .iter()
            .map(|(name, kind, pk)| (name.to_string(), kind.to_string(), *pk))
            .collect::<Vec<_>>(),
        "exactly five typed columns: the reference, the last four, the instant and the state"
    );
    for (name, kind, _) in &columns {
        assert_ne!(kind, "BLOB", "no blob column is allowed: {name}");
        assert!(
            kind == "INTEGER" || kind == "TEXT",
            "every column is a typed column, got {name} {kind}"
        );
        let lower = name.to_ascii_lowercase();
        assert!(
            !lower.contains("secret") || lower == "secret_ref",
            "no column can hold the key: {name}"
        );
        assert!(
            !lower.contains("key") && !lower.contains("api") && !lower.contains("json"),
            "no key or JSON column is allowed: {name}"
        );
    }

    // The CHECKs keep an unknown destination, a last_four that is not four
    // characters and an unknown state word out of the table. The `garmin`
    // destination word is accepted beside `intervals` and `strava` (BE-83).
    raw.execute(
        "INSERT INTO sync_credentials (destination, secret_ref, last_four, \
         saved_at_ms, state) VALUES ('garmin', 'statsbiker.sync.garmin', '7f2a', 1, 'saved')",
        [],
    )
    .expect("the garmin destination word stores its own credential record");
    let err = raw
        .execute(
            "INSERT INTO sync_credentials (destination, secret_ref, last_four, \
             saved_at_ms, state) VALUES ('zwift', 'statsbiker.sync.zwift', '7f2a', 1, 'saved')",
            [],
        )
        .expect_err("an unknown destination is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_credentials (destination, secret_ref, last_four, \
             saved_at_ms, state) VALUES ('intervals', 'statsbiker.sync.intervals', '7f2', 1, 'saved')",
            [],
        )
        .expect_err("a last_four shorter than four characters is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_credentials (destination, secret_ref, last_four, \
             saved_at_ms, state) VALUES ('intervals', 'statsbiker.sync.intervals', '7f2a5', 1, 'saved')",
            [],
        )
        .expect_err("a last_four longer than four characters is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_credentials (destination, secret_ref, last_four, \
             saved_at_ms, state) VALUES ('intervals', 'statsbiker.sync.intervals', '7f2a', 1, 'none')",
            [],
        )
        .expect_err("the state word none is the absent row, never a stored value");
    assert!(err.to_string().contains("CHECK"), "{err}");
    let err = raw
        .execute(
            "INSERT INTO sync_credentials (destination, secret_ref, last_four, \
             saved_at_ms, state) VALUES ('intervals', '', '7f2a', 1, 'saved')",
            [],
        )
        .expect_err("an empty reference is refused by the CHECK");
    assert!(err.to_string().contains("CHECK"), "{err}");

    // The state column defaults to `saved`.
    raw.execute(
        "INSERT INTO sync_credentials (destination, secret_ref, last_four, saved_at_ms) \
         VALUES ('intervals', 'statsbiker.sync.intervals', '7f2a', 1)",
        [],
    )
    .unwrap();
    let state: String = raw
        .query_row("SELECT state FROM sync_credentials", [], |row| row.get(0))
        .unwrap();
    assert_eq!(state, "saved");
}

#[test]
fn a_corrupt_stored_word_or_length_is_a_loud_error_not_a_default() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .save_credential_record(DESTINATION, REFERENCE, "7f2a", 1_000)
            .unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_credentials SET state = 'bogus' WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
    }
    let mut store = SqliteStore::open(&path).unwrap();
    let err = store
        .credential_record(DESTINATION)
        .expect_err("a corrupt state word is a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert!(err.to_string().contains("state"), "{err}");
    // A corrupt row refuses a write too: it is not quietly repaired.
    let err = store
        .save_credential_record(DESTINATION, REFERENCE, "7f2a", 2_000)
        .expect_err("a corrupt row refuses a write");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    let err = store
        .mark_rejected(DESTINATION)
        .expect_err("a corrupt row refuses mark_rejected");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    drop(store);

    // A corrupt last_four (forced past the CHECK) is a loud read error too.
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_credentials SET state = 'saved', last_four = '7f2' \
             WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .credential_record(DESTINATION)
        .expect_err("a corrupt last_four is a loud read error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("last_four"), "{err}");
}

#[test]
fn invalid_arguments_are_refused_loudly_and_change_nothing() {
    let dir = TempDir::new("invalid");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    for last_four in ["abc", "abcde", "äöü", ""] {
        let err = store
            .save_credential_record(DESTINATION, REFERENCE, last_four, 1_000)
            .expect_err("last_four must be four characters");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
    }
    let err = store
        .save_credential_record(DESTINATION, "", "7f2a", 1_000)
        .expect_err("an empty reference is refused");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.is_permanent());
    assert_eq!(store.credential_record(DESTINATION).unwrap(), None);

    // Four non-ASCII characters are four characters and accepted.
    let saved = store
        .save_credential_record(DESTINATION, REFERENCE, "-äöü", 1_000)
        .unwrap();
    assert_eq!(saved.last_four, "-äöü");
}

#[test]
fn no_dump_of_the_table_the_database_or_the_full_store_carries_the_key() {
    let dir = TempDir::new("no-key");
    let path = db_path(&dir);
    let mut secrets = InMemorySecrets::new();
    let mut store = SqliteStore::open(&path).unwrap();

    // What `set_credential` does: the key goes to the keystore, the store gets
    // the reference and the last four characters only.
    secrets
        .store(REFERENCE, &Secret::new(DUMMY_KEY))
        .expect("store the key in the keystore");
    store
        .save_credential_record(DESTINATION, REFERENCE, "real", 1_000)
        .unwrap();
    assert_eq!(
        secrets.read(REFERENCE).unwrap().unwrap().expose(),
        DUMMY_KEY,
        "the key is in the keystore under the reference"
    );

    // The record's own Debug prints the reference and the last four, no key.
    let record = store.credential_record(DESTINATION).unwrap().unwrap();
    let debug = format!("{record:?}");
    assert!(debug.contains(REFERENCE), "{debug}");
    assert!(debug.contains("real"), "{debug}");
    assert!(!debug.contains(DUMMY_KEY), "the key never prints: {debug}");

    // A dump of every column of sync_credentials holds no key material.
    let raw = Connection::open(&path).unwrap();
    let dump: String = raw
        .query_row(
            "SELECT destination || '|' || secret_ref || '|' || last_four || '|' || \
             saved_at_ms || '|' || state FROM sync_credentials",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(dump.contains("real"), "{dump}");
    assert!(!dump.contains(DUMMY_KEY), "sync_credentials dump: {dump}");

    // The full store dump holds no key material either.
    let folder = TemplateFolder::open_in_data_dir(&dir.0, &store).unwrap();
    let full = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the full store dumps");
    assert!(
        !full.contains(DUMMY_KEY),
        "the full-store dump carries no key"
    );

    // The database file itself (and its WAL sidecar) carries no key bytes.
    drop(raw);
    drop(store);
    for suffix in ["", "-wal"] {
        let file = format!("{}{suffix}", path.display());
        if let Ok(bytes) = std::fs::read(&file) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(
                !text.contains(DUMMY_KEY),
                "the database file {file} carries no key material"
            );
        }
    }
}

#[test]
fn the_sqlite_adapter_passes_the_sync_credentials_port_contract() {
    let dir = TempDir::new("contract");
    let mut next = 0u32;
    sync_credentials_port_contract(|| {
        next += 1;
        let path = dir.0.join(format!("sync-credentials-contract-{next}.db"));
        Box::new(SqliteStore::open(&path).expect("open fresh database"))
            as Box<dyn SyncCredentialsPort>
    });
}

#[test]
fn the_keystore_double_and_contract_stay_the_one_available_keystore() {
    // The store and the keystore stay separate: the credential record never
    // is a secret store (Q41 = a).
    secret_port_contract(|| Box::new(InMemorySecrets::new()));
}
