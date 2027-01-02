//! Proves the cluster-session restart cache of the store (Cluster-Session
//! plan §4.5, §5; CS-03; CLU-03, CLU-06, CLU-07, CLU-15, Q64 = a):
//! migration 40 on a store at the highest migration of `main` (39), the
//! three tables' CRUD and the full-store export round trip with
//! `format_version` 3 and the three tables absent.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{
    CURRENT_SCHEMA_VERSION, FullStoreExport, FullStoreRestore, SqliteStore, TemplateFolder,
};
use sb_domain::{Presence, SessionRole};
use sb_ports::{
    ClusterPlatform, ClusterSessionMemberRow, ClusterSessionMeta, ClusterSessionPermitRow,
    ClusterSessionStorePort, SessionMemberRole, SessionPhase, StoreExportPort, StoreRestorePort,
};

const SESSION_ID: &str = "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e";
const OWN: &str = "9c1f4a2b7d8e3f6051a2b3c4d5e6f708";
const PEER: &str = "a41f0b2c3d4e5f60718293a4b5c6d7e8";

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-cluster-session-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn db_path(dir: &TempDir, tag: &str) -> PathBuf {
    dir.0.join(tag).join("statsbiker.db")
}

fn open_store(dir: &TempDir, tag: &str) -> SqliteStore {
    let data_dir = dir.0.join(tag);
    std::fs::create_dir_all(&data_dir).unwrap();
    SqliteStore::open_in_data_dir(&data_dir).unwrap()
}

fn user_version(path: &PathBuf) -> i64 {
    Connection::open(path)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

fn table_names(path: &PathBuf) -> Vec<String> {
    let conn = Connection::open(path).unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name LIKE 'cluster_session_%' ORDER BY name ASC",
        )
        .unwrap();
    let rows = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap();
    rows.map(|row| row.unwrap()).collect()
}

fn meta() -> ClusterSessionMeta {
    ClusterSessionMeta {
        session_id: SESSION_ID.to_string(),
        ride_id: None,
        self_role: SessionRole::Main,
        session_fence: 7,
        state: SessionPhase::Pre,
        started_at_ms: 1_798_342_697_000,
        updated_at_ms: 1_798_342_697_000,
    }
}

fn member(device_id: &str, name: &str, role: SessionMemberRole) -> ClusterSessionMemberRow {
    ClusterSessionMemberRow {
        session_id: SESSION_ID.to_string(),
        device_id: device_id.to_string(),
        name: name.to_string(),
        platform: ClusterPlatform::Laptop,
        role,
        presence: Presence::Current,
        updated_at_ms: 1_798_342_697_000,
    }
}

fn permit(peripheral_id: &str, fence: u64) -> ClusterSessionPermitRow {
    ClusterSessionPermitRow {
        session_id: SESSION_ID.to_string(),
        peripheral_id: peripheral_id.to_string(),
        holder_device_id: OWN.to_string(),
        fence,
        expires_at_ms: 1_798_342_700_100,
    }
}

#[test]
fn migration_40_applies_on_a_fresh_store_and_on_a_store_at_39() {
    let dir = TempDir::new("mig40");
    let path = db_path(&dir, "fresh");
    let store = open_store(&dir, "fresh");
    assert_eq!(CURRENT_SCHEMA_VERSION, 41);
    assert_eq!(user_version(&path), 41);
    assert_eq!(
        table_names(&path),
        vec![
            "cluster_session_members".to_string(),
            "cluster_session_meta".to_string(),
            "cluster_session_permits".to_string()
        ]
    );
    // The fresh store starts with no session row.
    assert_eq!(store.session_meta().unwrap(), None);
    assert!(store.session_members(SESSION_ID).unwrap().is_empty());
    assert!(store.session_permits(SESSION_ID).unwrap().is_empty());
    drop(store);

    // Rewind the store to the highest migration on `main` (39): the three
    // migration-40 tables are gone and the store migrates forward again.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch(
        "DROP TABLE cluster_session_permits; \
         DROP TABLE cluster_session_members; \
         DROP TABLE cluster_session_meta;",
    )
    .unwrap();
    raw.pragma_update(None, "user_version", 39).unwrap();
    drop(raw);

    let store = open_store(&dir, "fresh");
    assert_eq!(user_version(&path), 41, "the store migrated from 39 to 41");
    assert_eq!(
        table_names(&path),
        vec![
            "cluster_session_members".to_string(),
            "cluster_session_meta".to_string(),
            "cluster_session_permits".to_string()
        ]
    );
    assert_eq!(store.session_meta().unwrap(), None);
}

#[test]
fn the_three_tables_round_trip_their_rows_and_clear_together() {
    let dir = TempDir::new("crud");
    let mut store = open_store(&dir, "data");

    // The one meta row: insert, then update (ride_id becomes the ride id,
    // the phase moves on).
    store.save_session_meta(&meta()).unwrap();
    let read = store.session_meta().unwrap().unwrap();
    assert_eq!(read, meta());
    let mut started = meta();
    started.ride_id = Some("8f3c2a1b4d5e6f708192a3b4c5d6e7f8".to_string());
    started.self_role = SessionRole::Mirrored;
    started.state = SessionPhase::Running;
    started.session_fence = 9;
    store.save_session_meta(&started).unwrap();
    assert_eq!(store.session_meta().unwrap().unwrap(), started);

    // Roster: replaced as one set, ordered by device id, the display-only
    // storage word `display_only` is accepted.
    store
        .replace_session_members(
            SESSION_ID,
            &[
                member(PEER, "Pixel 8", SessionMemberRole::Mirrored),
                member(OWN, "LP-XPS 15", SessionMemberRole::Main),
                member(
                    "c0ffee00000000000000000000000001",
                    "Google TV",
                    SessionMemberRole::DisplayOnly,
                ),
            ],
        )
        .unwrap();
    let members = store.session_members(SESSION_ID).unwrap();
    assert_eq!(
        members
            .iter()
            .map(|row| row.device_id.as_str())
            .collect::<Vec<_>>(),
        vec![OWN, PEER, "c0ffee00000000000000000000000001"]
    );
    assert_eq!(members[2].role, SessionMemberRole::DisplayOnly);
    assert_eq!(members[0].presence, Presence::Current);
    assert_eq!(members[1].platform, ClusterPlatform::Laptop);
    // A second replace removes the rows of that session only.
    store
        .replace_session_members(
            SESSION_ID,
            &[member(PEER, "Pixel 8", SessionMemberRole::Mirrored)],
        )
        .unwrap();
    assert_eq!(store.session_members(SESSION_ID).unwrap().len(), 1);
    assert!(store.session_members("another-session").unwrap().is_empty());
    // A row of another session is refused loudly.
    let mut foreign = member(OWN, "LP-XPS 15", SessionMemberRole::Main);
    foreign.session_id = "another-session".to_string();
    assert!(
        store
            .replace_session_members(SESSION_ID, &[foreign])
            .is_err()
    );

    // Permits: one row per (session, peripheral), upsert on the same key,
    // ordered by peripheral id, removed by key.
    store.save_session_permit(&permit("trainer", 7)).unwrap();
    store.save_session_permit(&permit("hr-strap", 8)).unwrap();
    let permits = store.session_permits(SESSION_ID).unwrap();
    assert_eq!(
        permits
            .iter()
            .map(|row| row.peripheral_id.as_str())
            .collect::<Vec<_>>(),
        vec!["hr-strap", "trainer"]
    );
    let mut renewed = permit("trainer", 9);
    renewed.expires_at_ms = 1_798_342_703_100;
    store.save_session_permit(&renewed).unwrap();
    let permits = store.session_permits(SESSION_ID).unwrap();
    assert_eq!(permits.len(), 2);
    assert_eq!(
        permits
            .iter()
            .find(|row| row.peripheral_id == "trainer")
            .unwrap(),
        &renewed
    );
    store.remove_session_permit(SESSION_ID, "trainer").unwrap();
    assert_eq!(store.session_permits(SESSION_ID).unwrap().len(), 1);
    // Removing a row that is not there is fine (idempotent).
    store.remove_session_permit(SESSION_ID, "trainer").unwrap();

    // Clean end: every row of the three tables is cleared.
    store.clear_cluster_session().unwrap();
    assert_eq!(store.session_meta().unwrap(), None);
    assert!(store.session_members(SESSION_ID).unwrap().is_empty());
    assert!(store.session_permits(SESSION_ID).unwrap().is_empty());
    store.clear_cluster_session().unwrap();
}

#[test]
fn the_store_rejects_an_empty_id_and_a_constraint_violation_loudly() {
    let dir = TempDir::new("loud");
    let mut store = open_store(&dir, "data");
    let mut empty = meta();
    empty.session_id = "   ".to_string();
    assert!(store.save_session_meta(&empty).is_err());
    let mut negative = meta();
    negative.started_at_ms = -1;
    assert!(store.save_session_meta(&negative).is_err());
    let mut empty_member = member(OWN, "LP-XPS 15", SessionMemberRole::Main);
    empty_member.name = " ".to_string();
    assert!(
        store
            .replace_session_members(SESSION_ID, &[empty_member])
            .is_err()
    );
    let mut empty_permit = permit("trainer", 1);
    empty_permit.holder_device_id = String::new();
    assert!(store.save_session_permit(&empty_permit).is_err());
    let mut huge_fence = permit("trainer", 1);
    huge_fence.fence = u64::MAX;
    assert!(store.save_session_permit(&huge_fence).is_err());
    assert_eq!(store.session_meta().unwrap(), None);
}

#[test]
fn corrupt_rows_are_loud_and_every_stored_word_parses_back() {
    let dir = TempDir::new("corrupt");
    let mut store = open_store(&dir, "data");
    let path = db_path(&dir, "data");

    // Every `self_role` and phase word round-trips through the store.
    for (role, phase) in [
        (SessionRole::Main, SessionPhase::Pre),
        (SessionRole::Mirrored, SessionPhase::Running),
        (SessionRole::Joining, SessionPhase::Paused),
        (SessionRole::Lost, SessionPhase::Finished),
    ] {
        let mut row = meta();
        row.self_role = role;
        row.state = phase;
        store.save_session_meta(&row).unwrap();
        let read = store.session_meta().unwrap().unwrap();
        assert_eq!(read.self_role, role);
        assert_eq!(read.state, phase);
    }
    // Every member role (incl. `joining`, `lost` and the display-only
    // storage word) and presence word round-trips.
    for (role, presence) in [
        (SessionMemberRole::Main, Presence::Current),
        (SessionMemberRole::Mirrored, Presence::Silent),
        (SessionMemberRole::Joining, Presence::Lost),
        (SessionMemberRole::Lost, Presence::Current),
        (SessionMemberRole::DisplayOnly, Presence::Silent),
    ] {
        let mut row = member(OWN, "LP-XPS 15", role);
        row.presence = presence;
        store.replace_session_members(SESSION_ID, &[row]).unwrap();
        let members = store.session_members(SESSION_ID).unwrap();
        assert_eq!(members[0].role, role);
        assert_eq!(members[0].presence, presence);
    }

    // The schema CHECKs refuse an unknown word at write (the role, presence,
    // self-role and phase vocabularies are closed); a row the CHECKs cannot
    // see (an empty id, an unknown platform) is a loud Store error on read,
    // never a silent default.
    let raw = Connection::open(&path).unwrap();
    for sql in [
        "UPDATE cluster_session_meta SET state = 'bogus' WHERE id = 1",
        "UPDATE cluster_session_meta SET self_role = 'bogus' WHERE id = 1",
        "UPDATE cluster_session_members SET role = 'bogus'",
        "UPDATE cluster_session_members SET presence = 'bogus'",
    ] {
        assert!(
            raw.execute(sql, []).is_err(),
            "{sql} must be refused by the CHECK"
        );
    }
    raw.execute(
        "UPDATE cluster_session_meta SET session_id = '' WHERE id = 1",
        [],
    )
    .unwrap();
    assert!(store.session_meta().is_err());
    raw.execute(
        "UPDATE cluster_session_meta SET session_id = ?1 WHERE id = 1",
        [SESSION_ID],
    )
    .unwrap();

    for (column, value) in [("platform", "'tv'"), ("device_id", "''"), ("name", "''")] {
        raw.execute(
            &format!("UPDATE cluster_session_members SET {column} = {value}"),
            [],
        )
        .unwrap();
        assert!(
            store.session_members(SESSION_ID).is_err(),
            "a corrupt {column} row must be loud"
        );
    }
    raw.execute(
        "UPDATE cluster_session_members SET device_id = 'd1', name = 'LP', platform = 'laptop', \
         role = 'main', presence = 'current'",
        [],
    )
    .unwrap();

    store.save_session_permit(&permit("trainer", 7)).unwrap();
    for (column, value) in [("peripheral_id", "''"), ("holder_device_id", "''")] {
        raw.execute(
            &format!("UPDATE cluster_session_permits SET {column} = {value}"),
            [],
        )
        .unwrap();
        assert!(
            store.session_permits(SESSION_ID).is_err(),
            "a corrupt {column} permit row must be loud"
        );
    }
}

#[test]
fn the_session_rows_never_enter_the_full_store_document_and_a_restore_starts_empty() {
    let dir = TempDir::new("export");
    let mut store = open_store(&dir, "data");
    store.save_session_meta(&meta()).unwrap();
    store
        .replace_session_members(
            SESSION_ID,
            &[member(OWN, "LP-XPS 15", SessionMemberRole::Main)],
        )
        .unwrap();
    store.save_session_permit(&permit("trainer", 7)).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.0.join("data"), &store).unwrap();
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the store exports");
    let doc: serde_json::Value = serde_json::from_str(&dump).unwrap();
    assert_eq!(doc["format_version"], 3);
    assert_eq!(serde_json::to_string(&doc["format_version"]).unwrap(), "3");
    // §9.2: the three device-local session tables are excluded by rule.
    assert!(
        !dump.contains("cluster_session"),
        "the dump carries a session table"
    );
    assert!(doc.get("session").is_none());
    assert!(doc.get("cluster_session").is_none());

    // Restore into a fresh directory: the session restart cache is empty.
    let target = dir.0.join("restored");
    let report = FullStoreRestore::new(&target)
        .restore(&dump)
        .expect("the format-3 document restores");
    assert_eq!(report.format_version, 3);
    let restored = SqliteStore::open_in_data_dir(&target).unwrap();
    assert_eq!(restored.session_meta().unwrap(), None);
    assert!(restored.session_members(SESSION_ID).unwrap().is_empty());
    assert!(restored.session_permits(SESSION_ID).unwrap().is_empty());
    let replay = FullStoreExport::new(
        &restored,
        &TemplateFolder::open_in_data_dir(&target, &restored).unwrap(),
    )
    .export_store()
    .unwrap();
    assert_eq!(replay, dump, "the document round-trips unchanged");
}
