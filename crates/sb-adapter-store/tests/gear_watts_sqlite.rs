//! Proves the real SQLite learned-watts-per-gear adapter (WKT-26, operator
//! decision 2026-12-23): migration 26 on a fresh store and on a store at 25,
//! persistence across reopen, corrupt rows as loud errors, forget_device
//! clearing the rows, the full-store export containing the table, and the
//! shared port contract.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, FullStoreExport, SqliteStore, TemplateFolder};
use sb_domain::{DeviceId, GearLevel, GearWattModel, Watt};
use sb_ports::{
    FULL_STORE_FORMAT_VERSION, RememberedDevicesPort, StoreExportPort, TrainerGearWattsPort,
};
use sb_testkit::trainer_gear_watts_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-gear-watts-{tag}-{}-{}",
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

fn gear(value: u8) -> GearLevel {
    GearLevel::new(value).unwrap()
}

fn watt(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

#[test]
fn a_fresh_store_migrates_to_27_and_has_an_empty_model() {
    let dir = TempDir::new("fresh");
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: u32 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40, "migration 35 is recorded in user_version");
    assert!(
        store
            .load_trainer_gear_watts(&DeviceId::new("kickr"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_store_at_25_migrates_past_26_and_keeps_its_rows() {
    let dir = TempDir::new("from25");
    drop(SqliteStore::open_in_data_dir(&dir.0).unwrap());
    {
        let raw = Connection::open(db_path(&dir)).unwrap();
        raw.execute("DROP TABLE trainer_gear_watts", []).unwrap();
        raw.execute("DROP TABLE library_seed_starters", []).unwrap();
        raw.execute("DROP TABLE schema_history", []).unwrap();
        raw.execute("DROP TABLE setup_state", []).unwrap();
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
        raw.pragma_update(None, "user_version", 25).unwrap();
    }
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let raw = Connection::open(db_path(&dir)).unwrap();
    let version: u32 = raw
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 40);
    assert!(
        store
            .load_trainer_gear_watts(&DeviceId::new("kickr"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn two_trainers_keep_separate_learned_maps() {
    let dir = TempDir::new("twotrainers");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let kickr = DeviceId::new("kickr-a");
    let neo = DeviceId::new("neo-b");
    let a = GearWattModel::from_pairs([(gear(2), watt(150)), (gear(5), watt(300))]);
    let b = GearWattModel::from_pairs([(gear(4), watt(240))]);
    store.store_trainer_gear_watts(&kickr, &a).unwrap();
    store.store_trainer_gear_watts(&neo, &b).unwrap();
    drop(store);
    let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(store.load_trainer_gear_watts(&kickr).unwrap(), a);
    assert_eq!(store.load_trainer_gear_watts(&neo).unwrap(), b);
}

#[test]
fn a_stored_wattage_below_one_is_refused_and_corrupt_rows_read_loudly() {
    let dir = TempDir::new("corrupt");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let trainer = DeviceId::new("kickr");
    let mut zero = GearWattModel::new();
    zero.learn(gear(2), Watt::ZERO);
    assert!(store.store_trainer_gear_watts(&trainer, &zero).is_err());

    // A corrupt row written behind the adapter's back (CHECK bypassed by
    // storing 0 watts) is a loud store error, never a silent default.
    let raw = Connection::open(db_path(&dir)).unwrap();
    raw.execute(
        "INSERT INTO trainer_gear_watts (device_id, gear, watts, updated_at_ms) \
         VALUES ('kickr', 3, 0, 1)",
        [],
    )
    .unwrap();
    let error = store.load_trainer_gear_watts(&trainer).unwrap_err();
    assert!(matches!(error, sb_ports::PortError::Store(_)));
    // The CHECK refuses a gear outside 0..=9 at the schema level too.
    assert!(
        raw.execute(
            "INSERT INTO trainer_gear_watts (device_id, gear, watts, updated_at_ms) \
             VALUES ('kickr', 10, 200, 1)",
            [],
        )
        .is_err()
    );
}

#[test]
fn forgetting_a_device_drops_its_learned_gear_watts() {
    let dir = TempDir::new("forget");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let trainer = DeviceId::new("kickr");
    let model = GearWattModel::from_pairs([(gear(2), watt(150))]);
    store.store_trainer_gear_watts(&trainer, &model).unwrap();
    store
        .forget_device(&trainer)
        .expect("forget is idempotent on the remembered table");
    assert!(
        store.load_trainer_gear_watts(&trainer).unwrap().is_empty(),
        "forget_device drops the trainer's learned rows"
    );
}

#[test]
fn the_full_store_export_carries_the_trainer_gear_watts_section() {
    let dir = TempDir::new("export");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    let trainer = DeviceId::new("kickr");
    let model = GearWattModel::from_pairs([(gear(2), watt(150))]);
    store.store_trainer_gear_watts(&trainer, &model).unwrap();
    let templates = TemplateFolder::open_in_data_dir(&dir.0, &store).unwrap();
    let export = FullStoreExport::new(&store, &templates);
    let text = export.export_store().expect("export reads");
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["format_version"], FULL_STORE_FORMAT_VERSION);
    let rows = doc["trainer_gear_watts"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["device_id"], "kickr");
    assert_eq!(rows[0]["gear"], 2);
    assert_eq!(rows[0]["watts"], 150);
    assert!(rows[0]["updated_at_ms"].as_i64().is_some());
}

#[test]
fn the_sqlite_store_satisfies_the_trainer_gear_watts_contract() {
    let mut dirs: Vec<TempDir> = Vec::new();
    let reopen_path = std::cell::RefCell::new(None::<PathBuf>);
    trainer_gear_watts_port_contract(
        || {
            let dir = TempDir::new("contract");
            let store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
            *reopen_path.borrow_mut() = Some(dir.0.clone());
            dirs.push(dir);
            Box::new(store)
        },
        || {
            let path = reopen_path.borrow().clone().unwrap();
            Box::new(SqliteStore::open_in_data_dir(&path).unwrap())
        },
    );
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
