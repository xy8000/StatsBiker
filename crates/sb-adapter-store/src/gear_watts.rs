//! The SQLite learned-watts-per-gear adapter (WKT-26, operator decision
//! 2026-12-23).
//!
//! Reads and writes the typed `trainer_gear_watts` table created by migration
//! 26. One row per `(device_id, gear)`; a missing row is simply not learned
//! (`None` in the model, never an invented wattage). `store` replaces the
//! device's rows in one transaction and answers only after commit (NFR-32,
//! NFR-33). A stored row the domain cannot accept — gear outside `0..=9`,
//! `watts <= 0` or above the domain's watt ceiling — is a loud
//! [`PortError::Store`] (PLT-09).

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use sb_domain::{DeviceId, GearLevel, GearWattModel, Watt};
use sb_ports::{PortError, TrainerGearWattsPort};

use crate::db::{SqliteStore, db_error};

const SELECT_GEAR_WATTS: &str =
    "SELECT gear, watts FROM trainer_gear_watts WHERE device_id = ?1 ORDER BY gear ASC";
const INSERT_GEAR_WATTS: &str = "INSERT INTO trainer_gear_watts (device_id, gear, watts, updated_at_ms) VALUES (?1, ?2, ?3, ?4)";
const DELETE_DEVICE_GEAR_WATTS: &str = "DELETE FROM trainer_gear_watts WHERE device_id = ?1";

/// Read one device's learned model over any connection (the export helper and
/// `forget` reuse the table's own rule).
pub(crate) fn load_gear_watts(
    conn: &Connection,
    device_id: &DeviceId,
) -> Result<GearWattModel, PortError> {
    let mut statement = conn.prepare(SELECT_GEAR_WATTS).map_err(db_error)?;
    let rows = statement
        .query_map(params![device_id.as_str()], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(db_error)?;
    let mut model = GearWattModel::new();
    for row in rows {
        let (gear, watts) = row.map_err(db_error)?;
        let level = u8::try_from(gear)
            .ok()
            .and_then(|value| GearLevel::new(value).ok())
            .ok_or_else(|| PortError::Store(format!("corrupt trainer_gear_watts.gear: {gear}")))?;
        let watts = u16::try_from(watts)
            .ok()
            .filter(|value| *value > 0)
            .and_then(|value| Watt::new(value).ok())
            .ok_or_else(|| {
                PortError::Store(format!("corrupt trainer_gear_watts.watts: {watts}"))
            })?;
        model.learn(level, watts);
    }
    Ok(model)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

impl TrainerGearWattsPort for SqliteStore {
    fn load_trainer_gear_watts(&self, device_id: &DeviceId) -> Result<GearWattModel, PortError> {
        load_gear_watts(self.conn(), device_id)
    }

    fn store_trainer_gear_watts(
        &mut self,
        device_id: &DeviceId,
        model: &GearWattModel,
    ) -> Result<GearWattModel, PortError> {
        if device_id.as_str().trim().is_empty() {
            return Err(PortError::Store(
                "trainer_gear_watts.device_id must not be empty".into(),
            ));
        }
        let updated_at_ms = now_ms();
        // The whole table is one replicated LWW setting (plan §10.3).
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(DELETE_DEVICE_GEAR_WATTS, params![device_id.as_str()])
            .map_err(db_error)?;
        for (gear, watts) in model.entries() {
            if watts.value() == 0 {
                return Err(PortError::Store(
                    "trainer_gear_watts.watts must be greater than zero".into(),
                ));
            }
            tx.execute(
                INSERT_GEAR_WATTS,
                params![
                    device_id.as_str(),
                    i64::from(gear.value()),
                    i64::from(watts.value()),
                    updated_at_ms
                ],
            )
            .map_err(db_error)?;
        }
        if let Some(hlc) = &stamp {
            crate::link_state::stamp_setting_key_in(&tx, "trainer_gear_watts", hlc)?;
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.load_trainer_gear_watts(device_id)
    }

    fn clear_trainer_gear_watts(&mut self, device_id: &DeviceId) -> Result<(), PortError> {
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(DELETE_DEVICE_GEAR_WATTS, params![device_id.as_str()])
            .map_err(db_error)?;
        if let Some(hlc) = &stamp {
            crate::link_state::stamp_setting_key_in(&tx, "trainer_gear_watts", hlc)?;
        }
        tx.commit().map_err(db_error)
    }
}
