//! Proves the real SQLite athlete-value adapter (BE-84, SYNC-15, NFR-45)
//! against a real database file: the fresh store (off, no record, no
//! proposal), persistence across reopen, the typed columns and CHECKs of
//! migration 34, loud corrupt-data errors, migration 34 on a fresh store and
//! on a store at 33, and the shared port contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::Watt;
use sb_ports::{
    AthleteValueDirection, AthleteValueProposal, AthleteValueSource, PortError,
    SyncAthleteValuesPort, SyncDestination,
};
use sb_testkit::athlete_values_port_contract;

/// The destination the tests write: the athlete-value path is Intervals.icu's
/// own (SYNC-15).
const DESTINATION: SyncDestination = SyncDestination::Intervals;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-athlete-values-{tag}-{}-{}",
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

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn proposal(value: u16, fetched_at_ms: i64, current_local: u16) -> AthleteValueProposal {
    AthleteValueProposal {
        destination: DESTINATION,
        value: watts(value),
        source: AthleteValueSource::Intervals,
        fetched_at_ms,
        current_local: watts(current_local),
        remote_updated_at_ms: Some(1_798_187_400_000),
        declined: false,
    }
}

#[test]
fn the_sqlite_store_satisfies_the_athlete_values_port_contract() {
    let mut counter = 0_u32;
    athlete_values_port_contract(|| {
        counter += 1;
        let dir = TempDir::new(&format!("contract-{counter}"));
        Box::new(SqliteStore::open_in_data_dir(&dir.0).unwrap())
    });
}

#[test]
fn a_fresh_store_is_off_with_no_record_and_no_proposal_and_carries_no_row() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    for destination in SyncDestination::EVERY {
        assert_eq!(
            store.athlete_value_direction(destination).unwrap(),
            AthleteValueDirection::Off,
            "{} reads off at first run (SYNC-15)",
            destination.word()
        );
        assert_eq!(store.athlete_value_record(destination).unwrap(), None);
        assert_eq!(store.athlete_value_proposal(destination).unwrap(), None);
    }
    let raw = Connection::open(db_path(&dir)).unwrap();
    for table in ["sync_athlete_values", "sync_athlete_value_proposals"] {
        let rows: i64 = raw
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(rows, 0, "a fresh store carries no {table} row");
    }
}

#[test]
fn direction_record_and_proposal_survive_a_reopen() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
            .unwrap();
        store
            .save_athlete_value_record(DESTINATION, watts(250), AthleteValueSource::Local, 1_000)
            .unwrap();
        store
            .record_athlete_value_pushed(DESTINATION, watts(250), 1_500)
            .unwrap();
        store
            .save_athlete_value_proposal(&proposal(270, 9_000, 250))
            .unwrap();
    }
    let reopened = SqliteStore::open(&path).unwrap();
    assert_eq!(
        reopened.athlete_value_direction(DESTINATION).unwrap(),
        AthleteValueDirection::TwoWay
    );
    let record = reopened
        .athlete_value_record(DESTINATION)
        .unwrap()
        .expect("the record survived the reopen");
    assert_eq!(record.ftp_w, watts(250));
    assert_eq!(record.source, AthleteValueSource::Local);
    assert_eq!(record.at_ms, 1_000);
    assert_eq!(record.pushed_ftp_w, Some(watts(250)));
    assert_eq!(record.pushed_at_ms, Some(1_500));
    assert_eq!(
        reopened.athlete_value_proposal(DESTINATION).unwrap(),
        Some(proposal(270, 9_000, 250)),
        "the proposal survived the reopen as it was stored"
    );
}

#[test]
fn turning_the_direction_off_keeps_the_record_and_the_proposal() {
    let dir = TempDir::new("off-keeps");
    let path = db_path(&dir);
    let mut store = SqliteStore::open(&path).unwrap();
    store
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    store
        .save_athlete_value_record(
            DESTINATION,
            watts(265),
            AthleteValueSource::Intervals,
            2_000,
        )
        .unwrap();
    store
        .save_athlete_value_proposal(&proposal(280, 3_000, 265))
        .unwrap();
    store
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Off)
        .unwrap();
    assert_eq!(
        store.athlete_value_direction(DESTINATION).unwrap(),
        AthleteValueDirection::Off
    );
    let record = store
        .athlete_value_record(DESTINATION)
        .unwrap()
        .expect("turning the direction off keeps what was imported (SYNC-15)");
    assert_eq!(record.ftp_w, watts(265));
    assert_eq!(
        store.athlete_value_proposal(DESTINATION).unwrap(),
        Some(proposal(280, 3_000, 265)),
        "turning the direction off deletes nothing"
    );
}

#[test]
fn the_tables_keep_unknown_destinations_directions_and_values_out() {
    let dir = TempDir::new("checks");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
            .unwrap();
    }
    let raw = Connection::open(&path).unwrap();
    let refused = raw.execute(
        "INSERT INTO sync_athlete_values (destination, direction) VALUES ('wahoo', 'off')",
        [],
    );
    assert!(refused.is_err(), "an unknown destination is kept out");
    let refused = raw.execute(
        "INSERT INTO sync_athlete_value_proposals \
         (destination, ftp_w, source, fetched_at_ms, current_local_w, declined) \
         VALUES ('intervals', 270, 'local', 1000, 250, 0)",
        [],
    );
    assert!(refused.is_err(), "a proposal's source is intervals only");
    let refused = raw.execute(
        "INSERT INTO sync_athlete_value_proposals \
         (destination, ftp_w, source, fetched_at_ms, current_local_w, declined) \
         VALUES ('intervals', 270, 'intervals', 1000, 250, 2)",
        [],
    );
    assert!(
        refused.is_err(),
        "a declined flag other than 0/1 is kept out"
    );
    let refused = raw.execute(
        "UPDATE sync_athlete_values SET ftp_w = 250, source = 'local', at_ms = 1000, \
         pushed_ftp_w = 250 WHERE destination = 'intervals'",
        [],
    );
    assert!(
        refused.is_err(),
        "a pushed value always names its push instant (both columns or neither)"
    );
    let accepted = raw.execute(
        "UPDATE sync_athlete_values SET ftp_w = 250, source = 'local', at_ms = 1000 \
         WHERE destination = 'intervals'",
        [],
    );
    assert!(accepted.is_ok(), "a local record without a push is valid");
}

#[test]
fn corrupt_stored_words_are_a_loud_read_error_not_a_default() {
    // A direction word outside the three CHECK values.
    {
        let dir = TempDir::new("corrupt-direction");
        let path = db_path(&dir);
        {
            let mut store = SqliteStore::open(&path).unwrap();
            store
                .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
                .unwrap();
        }
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_athlete_values SET direction = 'sideways' WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
        drop(raw);
        let store = SqliteStore::open(&path).unwrap();
        let err = store
            .athlete_value_direction(DESTINATION)
            .expect_err("a corrupt direction is a loud read error");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("sideways"), "{err}");
    }

    // A record source the contract does not name.
    {
        let dir = TempDir::new("corrupt-source");
        let path = db_path(&dir);
        {
            let mut store = SqliteStore::open(&path).unwrap();
            store
                .save_athlete_value_record(
                    DESTINATION,
                    watts(250),
                    AthleteValueSource::Local,
                    1_000,
                )
                .unwrap();
        }
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_athlete_values SET source = 'garmin' WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
        drop(raw);
        let store = SqliteStore::open(&path).unwrap();
        let err = store
            .athlete_value_record(DESTINATION)
            .expect_err("a corrupt source is a loud read error");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.to_string().contains("garmin"), "{err}");
    }

    // A proposal's declared source and its declined flag.
    {
        let dir = TempDir::new("corrupt-proposal");
        let path = db_path(&dir);
        {
            let mut store = SqliteStore::open(&path).unwrap();
            store
                .save_athlete_value_proposal(&proposal(270, 9_000, 250))
                .unwrap();
        }
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE sync_athlete_value_proposals SET declined = 7 WHERE destination = 'intervals'",
            [],
        )
        .unwrap();
        drop(raw);
        let store = SqliteStore::open(&path).unwrap();
        let err = store
            .athlete_value_proposal(DESTINATION)
            .expect_err("a corrupt declined flag is a loud read error");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.to_string().contains("declined"), "{err}");
    }
}

#[test]
fn migration_34_applies_on_a_fresh_store_and_on_a_store_at_33() {
    let dir = TempDir::new("mig34");
    let path = db_path(&dir);
    {
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.athlete_value_direction(DESTINATION).unwrap(),
            AthleteValueDirection::Off
        );
    }
    let raw = Connection::open(&path).unwrap();
    let version: i64 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41, "migration 35 is recorded in user_version");
    // Rewind to a store at 33: only the two migration-34 tables are gone.
    raw.execute_batch("DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self;")
        .unwrap();
    raw.pragma_update(None, "user_version", 33).unwrap();
    drop(raw);

    let mut store = SqliteStore::open(&path).unwrap();
    let version: i64 = Connection::open(&path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 41, "the store migrated from 33 to 35");
    assert_eq!(
        store.athlete_value_direction(DESTINATION).unwrap(),
        AthleteValueDirection::Off
    );
    store
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::Download)
        .unwrap();
    store
        .save_athlete_value_proposal(&proposal(270, 9_000, 250))
        .unwrap();
    assert_eq!(
        store.athlete_value_proposal(DESTINATION).unwrap(),
        Some(proposal(270, 9_000, 250))
    );
}
