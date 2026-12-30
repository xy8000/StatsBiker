//! The SQLite sync-switch adapter (BE-53, SYNC-16, PLT-11, D-V4-8).
//!
//! Reads and writes the per-destination row of the typed `sync_switches` table
//! created by migration 20. All four switches are `false` on a fresh store and
//! a missing row reads as all off (`SyncSwitches::ALL_OFF`), never an invented
//! on. A write is one SQLite transaction: `INSERT OR IGNORE` creates the row
//! with the value written when the destination has no row yet, otherwise the
//! one named column is updated, and the stored record is read back only after
//! commit (NFR-32, NFR-33). A stored flag that is not 0/1 is a loud, permanent
//! [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_ports::{PortError, SyncDestination, SyncSwitchKind, SyncSwitches, SyncSwitchesPort};

use crate::db::{SqliteStore, db_error};

const SELECT_SYNC_SWITCHES: &str = "SELECT metadata, planned_workouts, template_library, \
     ride_upload FROM sync_switches WHERE destination = ?1";

const INSERT_SYNC_SWITCHES: &str = "INSERT OR IGNORE INTO sync_switches \
     (destination, metadata, planned_workouts, template_library, ride_upload) \
     VALUES (?1, ?2, ?3, ?4, ?5)";

impl SyncSwitchesPort for SqliteStore {
    fn sync_switches(&self, destination: SyncDestination) -> Result<SyncSwitches, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_SYNC_SWITCHES, params![destination.word()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        let Some((metadata, planned_workouts, template_library, ride_upload)) = raw else {
            // A missing row reads as all off (D-V4-8: never an invented on).
            return Ok(SyncSwitches::ALL_OFF);
        };
        Ok(SyncSwitches {
            metadata: flag("metadata", metadata)?,
            planned_workouts: flag("planned_workouts", planned_workouts)?,
            template_library: flag("template_library", template_library)?,
            ride_upload: flag("ride_upload", ride_upload)?,
        })
    }

    fn set_sync_switch(
        &mut self,
        destination: SyncDestination,
        kind: SyncSwitchKind,
        enabled: bool,
    ) -> Result<SyncSwitches, PortError> {
        // Validate the stored row first: a corrupt flag is refused before any
        // write, so a refused call changes nothing.
        let mut next = self.sync_switches(destination)?;
        next.set(kind, enabled);
        // Every switch is one replicated LWW setting (plan §10.3):
        // `sync_switches.<destination>.<switch>`.
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let inserted = tx
            .execute(
                INSERT_SYNC_SWITCHES,
                params![
                    destination.word(),
                    next.metadata,
                    next.planned_workouts,
                    next.template_library,
                    next.ride_upload,
                ],
            )
            .map_err(db_error)?;
        if inserted == 0 {
            // The row exists: update only the switch that was named.
            let column = switch_column(kind);
            let sql = format!("UPDATE sync_switches SET {column} = ?1 WHERE destination = ?2");
            tx.execute(&sql, params![enabled, destination.word()])
                .map_err(db_error)?;
        }
        if let Some(hlc) = &stamp {
            crate::link_state::stamp_setting_key_in(
                &tx,
                &format!(
                    "sync_switches.{}.{}",
                    destination.word(),
                    switch_column(kind)
                ),
                hlc,
            )?;
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        // Switching `ride upload` on runs the owner's queue loop over the
        // rides already stored here (plan §10.7) — a no-op on a non-owner.
        if kind == SyncSwitchKind::RideUpload && enabled {
            let now_ms = self.clock_now_ms();
            self.enqueue_owned_rides(None, now_ms.max(0))?;
        }
        self.sync_switches(destination)
    }
}

/// The typed column that stores one switch kind.
fn switch_column(kind: SyncSwitchKind) -> &'static str {
    match kind {
        SyncSwitchKind::Metadata => "metadata",
        SyncSwitchKind::PlannedWorkouts => "planned_workouts",
        SyncSwitchKind::TemplateLibrary => "template_library",
        SyncSwitchKind::RideUpload => "ride_upload",
    }
}

fn flag(column: &str, value: i64) -> Result<bool, PortError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(PortError::Store(format!(
            "corrupt sync_switches.{column}: {other} (expected 0 or 1)"
        ))),
    }
}
