//! The SQLite remote-check cadence stamp adapter (BE-65 follow-up, SYNC-05).
//!
//! Reads and writes the per-destination row of the typed `sync_remote_checks`
//! table created by migration 25. A missing row reads as `None` — no
//! remote-check pass has run yet, so the first run checks (`remote_check_due`
//! of BE-65) — never an invented instant. A write is one SQLite transaction:
//! the row is inserted or its instant replaced, and the stored instant is read
//! back only after commit (NFR-32, NFR-33).

use rusqlite::{OptionalExtension, params};
use sb_ports::{PortError, SyncDestination, SyncRemoteCheckPort};

use crate::db::{SqliteStore, db_error};

const SELECT_LAST_CHECKED: &str =
    "SELECT last_checked_at_ms FROM sync_remote_checks WHERE destination = ?1";

const UPSERT_LAST_CHECKED: &str = "INSERT INTO sync_remote_checks (destination, \
     last_checked_at_ms) VALUES (?1, ?2) \
     ON CONFLICT (destination) DO UPDATE SET last_checked_at_ms = excluded.last_checked_at_ms";

impl SyncRemoteCheckPort for SqliteStore {
    fn remote_check_last_checked_at(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<i64>, PortError> {
        self.conn()
            .query_row(SELECT_LAST_CHECKED, params![destination.word()], |row| {
                row.get::<_, i64>(0)
            })
            .optional()
            .map_err(db_error)
    }

    fn record_remote_check(
        &mut self,
        destination: SyncDestination,
        at_ms: i64,
    ) -> Result<i64, PortError> {
        let tx = self.conn_mut().transaction().map_err(db_error)?;
        tx.execute(UPSERT_LAST_CHECKED, params![destination.word(), at_ms])
            .map_err(db_error)?;
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.remote_check_last_checked_at(destination)?
            .ok_or_else(|| PortError::Store("sync_remote_checks row vanished after commit".into()))
    }
}
