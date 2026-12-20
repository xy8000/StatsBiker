//! Proves the SQLite remembered-devices adapter (DEV-11, BE-17) against a real
//! database file: a fresh store has none, a remembered device survives a
//! reopen with its last role assignment, an existing id updates in place,
//! corrupt rows are loud errors, and the shared port contract passes.

use std::path::PathBuf;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_domain::{DeviceId, DeviceRole};
use sb_ports::{PortError, RememberedDevice, RememberedDevicesPort};
use sb_testkit::remembered_devices_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-remembered-{tag}-{}-{}",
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
fn sqlite_store_passes_the_remembered_devices_port_contract() {
    {
        let dir = TempDir::new("contract");
        let latest = std::rc::Rc::new(std::cell::RefCell::new(None::<PathBuf>));
        let mut n = 0u32;
        let fresh_latest = std::rc::Rc::clone(&latest);
        let fresh = move || -> Box<dyn RememberedDevicesPort> {
            n += 1;
            let path = dir.0.join(format!("contract-{n}.db"));
            *fresh_latest.borrow_mut() = Some(path.clone());
            Box::new(SqliteStore::open(path).expect("a fresh database opens"))
        };
        let reopen_latest = std::rc::Rc::clone(&latest);
        let reopen = move || -> Box<dyn RememberedDevicesPort> {
            let path = reopen_latest
                .borrow()
                .clone()
                .expect("fresh ran before reopen");
            Box::new(SqliteStore::open(path).expect("the database reopens"))
        };
        remembered_devices_port_contract(fresh, reopen);
    }
}

#[test]
fn a_remembered_device_survives_reopening_with_its_role() {
    let dir = TempDir::new("reopen");
    let path = db_path(&dir);
    let trainer = RememberedDevice::new(
        DeviceId::new("ble:kickr"),
        "Wahoo Kickr",
        DeviceRole::Control,
    );
    let meter = RememberedDevice::new(
        DeviceId::new("ble:assioma"),
        "Assioma Duo",
        DeviceRole::Power,
    );

    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
        store.remember_device(&trainer).unwrap();
        store.remember_device(&meter).unwrap();

        // NFR-33: the write is durable on return — an independent connection
        // reads the committed rows immediately, before any close.
        let reader = Connection::open(&path).unwrap();
        let rows: i64 = reader
            .query_row("SELECT COUNT(*) FROM remembered_devices", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(rows, 2, "the transaction is committed on return");
        let role: String = reader
            .query_row(
                "SELECT role FROM remembered_devices WHERE device_id = 'ble:kickr'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(role, "control");
    }

    let reopened = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    assert_eq!(
        reopened.load_remembered_devices().unwrap(),
        vec![trainer, meter],
        "remembered devices and roles survive a restart in first-paired order"
    );
}

#[test]
fn remembering_a_device_again_updates_name_and_role_in_place() {
    let dir = TempDir::new("update");
    let mut store = SqliteStore::open_in_data_dir(&dir.0).unwrap();
    store
        .remember_device(&RememberedDevice::new(
            DeviceId::new("ble:kickr"),
            "Wahoo Kickr",
            DeviceRole::Control,
        ))
        .unwrap();
    store
        .remember_device(&RememberedDevice::new(
            DeviceId::new("ble:csc"),
            "Cadence sensor",
            DeviceRole::Cadence,
        ))
        .unwrap();
    store
        .remember_device(&RememberedDevice::new(
            DeviceId::new("ble:csc"),
            "Speed sensor",
            DeviceRole::Speed,
        ))
        .unwrap();

    let loaded = store.load_remembered_devices().unwrap();
    assert_eq!(loaded.len(), 2, "no duplicate row for the same device id");
    assert_eq!(loaded[0].id, DeviceId::new("ble:kickr"));
    assert_eq!(loaded[1].name, "Speed sensor");
    assert_eq!(loaded[1].role, DeviceRole::Speed);
}

#[test]
fn a_corrupt_remembered_role_is_a_loud_error() {
    let dir = TempDir::new("corrupt");
    let path = db_path(&dir);
    {
        let mut store = SqliteStore::open(&path).unwrap();
        store
            .remember_device(&RememberedDevice::new(
                DeviceId::new("ble:kickr"),
                "Wahoo Kickr",
                DeviceRole::Control,
            ))
            .unwrap();
    }
    {
        let raw = Connection::open(&path).unwrap();
        raw.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .unwrap();
        raw.execute(
            "UPDATE remembered_devices SET role = 'spin' WHERE device_id = 'ble:kickr'",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path).unwrap();
    let err = store
        .load_remembered_devices()
        .expect_err("a corrupt role word must be a loud error");
    assert!(matches!(err, PortError::Store(_)), "got {err:?}");
    assert!(err.to_string().contains("remembered_devices.role"), "{err}");
}
