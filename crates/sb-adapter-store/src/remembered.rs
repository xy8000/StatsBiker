//! The SQLite remembered-devices adapter (DEV-11, BE-17).
//!
//! Reads and writes the typed `remembered_devices` table created by migration
//! 6. A write is one SQLite transaction and returns only after commit
//! (NFR-33); an existing device id updates its name and role in place and
//! keeps its first-remembered position. A row the domain cannot accept is a
//! loud [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::params;
use sb_domain::{DeviceId, DeviceRole};
use sb_ports::{PortError, RememberedDevice, RememberedDevicesPort};

use crate::db::{SqliteStore, db_error};

impl RememberedDevicesPort for SqliteStore {
    fn load_remembered_devices(&self) -> Result<Vec<RememberedDevice>, PortError> {
        let mut stmt = self
            .conn()
            .prepare("SELECT device_id, name, role FROM remembered_devices ORDER BY position")
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(db_error)?;
        let mut devices = Vec::new();
        for row in rows {
            let (device_id, name, role_word) = row.map_err(db_error)?;
            if device_id.trim().is_empty() {
                return Err(corrupt("device_id", "empty".to_string()));
            }
            if name.trim().is_empty() {
                return Err(corrupt("name", "empty".to_string()));
            }
            let role = DeviceRole::parse(&role_word)
                .ok_or_else(|| corrupt("role", format!("{role_word:?}")))?;
            devices.push(RememberedDevice::new(DeviceId::new(device_id), name, role));
        }
        Ok(devices)
    }

    fn remember_device(&mut self, device: &RememberedDevice) -> Result<(), PortError> {
        let name = device.name.trim();
        if device.id.as_str().trim().is_empty() {
            return Err(PortError::Store(
                "remembered device id must not be empty".to_string(),
            ));
        }
        if name.is_empty() {
            return Err(PortError::Store(
                "remembered device name must not be empty".to_string(),
            ));
        }
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        let updated = tx
            .execute(
                "UPDATE remembered_devices SET name = ?2, role = ?3 WHERE device_id = ?1",
                params![device.id.as_str(), name, device.role.as_str()],
            )
            .map_err(db_error)?;
        if updated == 0 {
            tx.execute(
                "INSERT INTO remembered_devices (device_id, name, role) VALUES (?1, ?2, ?3)",
                params![device.id.as_str(), name, device.role.as_str()],
            )
            .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn forget_device(&mut self, id: &DeviceId) -> Result<(), PortError> {
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            "DELETE FROM remembered_devices WHERE device_id = ?1",
            params![id.as_str()],
        )
        .map_err(db_error)?;
        // WKT-26, operator decision 2026-12-23: forgetting a device also drops
        // the learned watts per SIM gear of that trainer.
        tx.execute(
            "DELETE FROM trainer_gear_watts WHERE device_id = ?1",
            params![id.as_str()],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

fn corrupt(column: &str, value: String) -> PortError {
    PortError::Store(format!("corrupt remembered_devices.{column}: {value}"))
}
