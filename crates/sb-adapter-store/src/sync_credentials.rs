//! The SQLite credential-record adapter (BE-61, SYNC-09, D-V4-12, Q41 = a,
//! Q42 = a).
//!
//! Reads and writes the per-destination row of the typed `sync_credentials`
//! table created by migration 22: the keystore reference, the key's last four
//! characters, the instant the record was written and the state word
//! (`saved` or `rejected`). **No column can hold the key** — the key never
//! crosses this adapter and lives only in the OS keystore behind
//! `SecretPort`.
//!
//! A fresh store has no row and reads `None` (the contract's `state: none`).
//! `save_credential_record` is the one write for a first save and a rotation:
//! one transaction upserts the destination's row with state `saved`, leaving
//! `sync_queue`, `ride_sync_state` and `sync_switches` untouched (SYNC-09).
//! `mark_rejected` turns the stored state `rejected` and keeps the reference,
//! the last four characters and the saved instant. `clear_credential_record`
//! deletes the row and touches nothing else. A corrupt stored word or a
//! `last_four` that is not four characters is a loud, permanent
//! [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{Connection, OptionalExtension, params};
use sb_ports::{
    PortError, SyncCredentialRecord, SyncCredentialState, SyncCredentialsPort, SyncDestination,
};

use crate::db::{SqliteStore, db_error};

const SELECT_CREDENTIAL: &str = "SELECT secret_ref, last_four, saved_at_ms, state \
     FROM sync_credentials WHERE destination = ?1";

const UPSERT_CREDENTIAL: &str = "INSERT INTO sync_credentials \
     (destination, secret_ref, last_four, saved_at_ms, state) \
     VALUES (?1, ?2, ?3, ?4, 'saved') \
     ON CONFLICT (destination) DO UPDATE SET \
     secret_ref = excluded.secret_ref, last_four = excluded.last_four, \
     saved_at_ms = excluded.saved_at_ms, state = 'saved'";

const MARK_REJECTED: &str = "UPDATE sync_credentials SET state = 'rejected' WHERE destination = ?1";

const CLEAR_CREDENTIAL: &str = "DELETE FROM sync_credentials WHERE destination = ?1";

impl SyncCredentialsPort for SqliteStore {
    fn credential_record(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<SyncCredentialRecord>, PortError> {
        read_credential(self.conn(), destination)
    }

    fn save_credential_record(
        &mut self,
        destination: SyncDestination,
        secret_ref: &str,
        last_four: &str,
        at_ms: i64,
    ) -> Result<SyncCredentialRecord, PortError> {
        validate_fields(secret_ref, last_four)?;
        // A corrupt stored row is refused before any write, so a refused call
        // changes nothing (`sync_switches`' rule).
        let _ = read_credential(self.conn(), destination)?;
        // `set_credential` is the connect **and** the takeover (plan §10.3,
        // §10.4): the credential row and this device's link record are written
        // in one transaction.
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            UPSERT_CREDENTIAL,
            params![destination.word(), secret_ref, last_four, at_ms],
        )
        .map_err(db_error)?;
        if let Some(hlc) = &stamp {
            crate::link_state::write_own_link_in(
                &tx,
                destination.word(),
                &hlc.device_id,
                at_ms,
                hlc,
            )?;
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.credential_record(destination)?
            .ok_or_else(|| missing_after_write(destination))
    }

    fn mark_rejected(
        &mut self,
        destination: SyncDestination,
    ) -> Result<SyncCredentialRecord, PortError> {
        // The destination needs a record (and a readable one) before it can
        // turn `rejected`: a corrupt row refuses the write rather than being
        // repaired into a default.
        let Some(_record) = read_credential(self.conn(), destination)? else {
            return Err(no_record(destination));
        };
        let tx = self.write_tx().map_err(db_error)?;
        let changed = tx
            .execute(MARK_REJECTED, params![destination.word()])
            .map_err(db_error)?;
        if changed == 0 {
            return Err(no_record(destination));
        }
        tx.commit().map_err(db_error)?;
        self.credential_record(destination)?
            .ok_or_else(|| missing_after_write(destination))
    }

    fn clear_credential_record(&mut self, destination: SyncDestination) -> Result<(), PortError> {
        // `disconnect` releases the link: an unowned link payload with a fresh
        // HLC, written with the cleared row (plan §10.3).
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(CLEAR_CREDENTIAL, params![destination.word()])
            .map_err(db_error)?;
        if let Some(hlc) = &stamp {
            let taken_at_ms = i64::try_from(hlc.phys_ms).unwrap_or(i64::MAX);
            crate::link_state::release_own_link_in(
                &tx,
                destination.word(),
                &hlc.device_id,
                taken_at_ms,
                hlc,
            )?;
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

/// Read one destination's credential row: `None` when the destination has no
/// row; a corrupt state word or `last_four` is a loud, permanent store error.
fn read_credential(
    conn: &Connection,
    destination: SyncDestination,
) -> Result<Option<SyncCredentialRecord>, PortError> {
    let raw = conn
        .query_row(SELECT_CREDENTIAL, params![destination.word()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .optional()
        .map_err(db_error)?;
    let Some((secret_ref, last_four, saved_at_ms, state_word)) = raw else {
        return Ok(None);
    };
    let state = match SyncCredentialState::parse(&state_word) {
        Some(SyncCredentialState::Saved) => SyncCredentialState::Saved,
        Some(SyncCredentialState::Rejected) => SyncCredentialState::Rejected,
        _ => {
            return Err(PortError::Store(format!(
                "corrupt sync_credentials.state {state_word:?} (expected \"saved\" or \"rejected\")"
            )));
        }
    };
    let length = last_four.chars().count();
    if length != 4 {
        return Err(PortError::Store(format!(
            "corrupt sync_credentials.last_four: expected 4 characters, got {length}"
        )));
    }
    Ok(Some(SyncCredentialRecord {
        destination,
        secret_ref,
        last_four,
        saved_at_ms,
        state,
    }))
}

/// The port's own rules before a write: the reference must be non-empty and
/// `last_four` must be exactly four characters (the table's CHECK is the
/// backstop, never the first answer).
fn validate_fields(secret_ref: &str, last_four: &str) -> Result<(), PortError> {
    if secret_ref.is_empty() {
        return Err(PortError::Store(
            "sync_credentials.secret_ref must not be empty".to_string(),
        ));
    }
    let length = last_four.chars().count();
    if length != 4 {
        return Err(PortError::Store(format!(
            "sync_credentials.last_four must be exactly 4 characters, got {length}"
        )));
    }
    Ok(())
}

fn no_record(destination: SyncDestination) -> PortError {
    PortError::Store(format!(
        "sync credentials: no credential record for destination {}",
        destination.word()
    ))
}

fn missing_after_write(destination: SyncDestination) -> PortError {
    PortError::Store(format!(
        "sync credentials: the record for destination {} is missing after the write",
        destination.word()
    ))
}
