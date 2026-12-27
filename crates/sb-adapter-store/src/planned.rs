//! The SQLite planned-list adapter (WKT-20, §8.6, §8.10, BE-24).
//!
//! Reads and writes the typed `planned_entries` table and the one-row
//! `last_ridden` table created by migration 11. A write is one SQLite
//! transaction and returns only after commit (ADR-0007). The list is read from
//! a date forward, ordered by date ascending with the row id as the stable
//! order inside one date; a row the domain cannot accept — an impossible date
//! such as `2026-02-30`, an empty template id — is a loud
//! [`PortError::Store`], never a silently skipped entry (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_domain::{CalendarDate, WorkoutId};
use sb_ports::{PlannedEntry, PlannedEntryPort, PortError};

use crate::db::{SqliteStore, db_error};

const SELECT_PLANNED_FROM: &str = "SELECT workout_id, planned_on FROM planned_entries \
     WHERE planned_on >= ?1 ORDER BY planned_on ASC, id ASC";

const INSERT_PLANNED: &str = "INSERT INTO planned_entries (workout_id, planned_on) VALUES (?1, ?2)";

const SELECT_LAST_RIDDEN: &str = "SELECT workout_id FROM last_ridden WHERE id = 1";

const UPSERT_LAST_RIDDEN: &str = "INSERT INTO last_ridden (id, workout_id) VALUES (1, ?1) \
     ON CONFLICT (id) DO UPDATE SET workout_id = excluded.workout_id";

impl PlannedEntryPort for SqliteStore {
    fn add_planned_entry(&mut self, entry: &PlannedEntry) -> Result<(), PortError> {
        let stamp = self.next_local_hlc()?;
        let key = format!("{}@{}", entry.workout_id.as_str(), entry.date);
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(
            INSERT_PLANNED,
            params![entry.workout_id.as_str(), entry.date.to_string()],
        )
        .map_err(db_error)?;
        // The planned entry as the cluster's set member `<workout_id>@<date>`
        // (replication plan §4.3, §6 point 1).
        if let Some(hlc) = &stamp {
            crate::cluster_replication::record_local_change_in(
                &tx,
                sb_ports::EntityKind::Planned,
                &key,
                hlc,
                sb_ports::ChangeOp::Upsert,
            )?;
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn planned_entries_from(&self, from: &CalendarDate) -> Result<Vec<PlannedEntry>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_PLANNED_FROM).map_err(db_error)?;
        let rows = stmt
            .query_map(params![from.to_string()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        let mut entries = Vec::new();
        for row in rows {
            let (workout_id, planned_on) = row.map_err(db_error)?;
            let workout_id = WorkoutId::new(workout_id)
                .map_err(|error| corrupt("workout_id", error.to_string()))?;
            let date = CalendarDate::parse(&planned_on)
                .map_err(|_| corrupt("planned_on", planned_on.clone()))?;
            entries.push(PlannedEntry::new(workout_id, date));
        }
        Ok(entries)
    }

    fn last_ridden(&self) -> Result<Option<WorkoutId>, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_LAST_RIDDEN, [], |row| row.get::<_, String>(0))
            .optional()
            .map_err(db_error)?;
        match raw {
            None => Ok(None),
            Some(workout_id) => WorkoutId::new(workout_id)
                .map(Some)
                .map_err(|error| corrupt("workout_id", error.to_string())),
        }
    }

    fn set_last_ridden(&mut self, workout: &WorkoutId) -> Result<(), PortError> {
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(UPSERT_LAST_RIDDEN, params![workout.as_str()])
            .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

fn corrupt(column: &str, value: String) -> PortError {
    PortError::Store(format!("corrupt planned list {column}: {value}"))
}
