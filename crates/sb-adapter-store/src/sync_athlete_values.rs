//! The SQLite athlete-value adapter (BE-84, SYNC-15, NFR-45).
//!
//! Reads and writes the two tables migration 34 creates:
//!
//! * `sync_athlete_values` — the destination's direction (off by default), the
//!   athlete record (the value the app holds with its source and time) and the
//!   `pushed_*` pair of the last `twoWay` push;
//! * `sync_athlete_value_proposals` — the proposal on the table (the remote
//!   value, its source, the fetch instant, the local value it was compared
//!   against, the destination's own `updated` instant and the declined flag).
//!
//! One call is one durable SQLite transaction (NFR-32, NFR-33): the write
//! commits and the stored row is read back only after commit. A missing row
//! reads as the port promises — [`AthleteValueDirection::Off`] for the
//! direction, `None` for the record and the proposal — and a corrupt stored
//! word or flag is a loud, permanent [`PortError::Store`], never a silent
//! default (PLT-09).
//!
//! **No credential**: no column of either table has room for a key, and no
//! method of this adapter takes one (D-V4-12).

use rusqlite::{OptionalExtension, params};
use sb_domain::Watt;
use sb_ports::{
    AthleteValueDirection, AthleteValueProposal, AthleteValueRecord, AthleteValueSource, PortError,
    SyncAthleteValuesPort, SyncDestination,
};

use crate::db::{SqliteStore, db_error};

const SELECT_VALUES_ROW: &str = "SELECT direction, ftp_w, source, at_ms, pushed_ftp_w, \
     pushed_at_ms FROM sync_athlete_values WHERE destination = ?1";

const INSERT_VALUES_ROW: &str =
    "INSERT OR IGNORE INTO sync_athlete_values (destination, direction) VALUES (?1, ?2)";

const SELECT_PROPOSAL: &str = "SELECT destination, ftp_w, source, fetched_at_ms, \
     current_local_w, remote_updated_at_ms, declined FROM sync_athlete_value_proposals \
     WHERE destination = ?1";

impl SyncAthleteValuesPort for SqliteStore {
    fn athlete_value_direction(
        &self,
        destination: SyncDestination,
    ) -> Result<AthleteValueDirection, PortError> {
        let row = self
            .conn()
            .query_row(
                "SELECT direction FROM sync_athlete_values WHERE destination = ?1",
                params![destination.word()],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        match row {
            None => Ok(AthleteValueDirection::Off),
            Some(word) => parse_direction(&word),
        }
    }

    fn set_athlete_value_direction(
        &mut self,
        destination: SyncDestination,
        direction: AthleteValueDirection,
    ) -> Result<AthleteValueDirection, PortError> {
        // Validate the stored row first: a corrupt row is refused before any
        // write, so a refused call changes nothing.
        let _ = self.athlete_value_record(destination)?;
        // The SYNC-15 direction replicates as one LWW setting (plan §10.3,
        // the operator's decision 8).
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            INSERT_VALUES_ROW,
            params![destination.word(), direction.word()],
        )
        .map_err(db_error)?;
        tx.execute(
            "UPDATE sync_athlete_values SET direction = ?1 WHERE destination = ?2",
            params![direction.word(), destination.word()],
        )
        .map_err(db_error)?;
        if let Some(hlc) = &stamp {
            crate::link_state::stamp_setting_key_in(
                &tx,
                &format!("sync_athlete_values.{}.direction", destination.word()),
                hlc,
            )?;
        }
        tx.commit().map_err(db_error)?;
        self.athlete_value_direction(destination)
    }

    fn athlete_value_record(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<AthleteValueRecord>, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_VALUES_ROW, params![destination.word()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        let Some((_direction, ftp_w, source, at_ms, pushed_ftp_w, pushed_at_ms)) = raw else {
            return Ok(None);
        };
        let (Some(ftp_w), Some(source), Some(at_ms)) = (ftp_w, source, at_ms) else {
            return Ok(None);
        };
        let source = parse_source(&source)?;
        if source == AthleteValueSource::Default {
            return Err(PortError::Store(
                "corrupt sync_athlete_values.source: \"default\" is not a value a record names \
                 (expected \"local\" or \"intervals\")"
                    .to_string(),
            ));
        }
        Ok(Some(AthleteValueRecord {
            destination,
            ftp_w: stored_watt("sync_athlete_values.ftp_w", ftp_w)?,
            source,
            at_ms,
            pushed_ftp_w: pushed_ftp_w
                .map(|value| stored_watt("sync_athlete_values.pushed_ftp_w", value))
                .transpose()?,
            pushed_at_ms,
        }))
    }

    fn save_athlete_value_record(
        &mut self,
        destination: SyncDestination,
        ftp_w: Watt,
        source: AthleteValueSource,
        at_ms: i64,
    ) -> Result<AthleteValueRecord, PortError> {
        if source == AthleteValueSource::Default {
            return Err(PortError::Store(
                "an athlete record names a source: \"default\" is the absence of a record, not a \
                 value to store (SYNC-15)"
                    .to_string(),
            ));
        }
        // Read the stored row first: a corrupt row refuses the write before it
        // happens.
        let _ = self.athlete_value_record(destination)?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            INSERT_VALUES_ROW,
            params![destination.word(), AthleteValueDirection::Off.word()],
        )
        .map_err(db_error)?;
        tx.execute(
            "UPDATE sync_athlete_values SET ftp_w = ?1, source = ?2, at_ms = ?3 \
             WHERE destination = ?4",
            params![
                i64::from(ftp_w.value()),
                source.word(),
                at_ms,
                destination.word()
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        self.athlete_value_record(destination)?.ok_or_else(|| {
            PortError::Store("the athlete record was not readable after its commit".to_string())
        })
    }

    fn record_athlete_value_pushed(
        &mut self,
        destination: SyncDestination,
        ftp_w: Watt,
        at_ms: i64,
    ) -> Result<AthleteValueRecord, PortError> {
        let stored = self.athlete_value_record(destination)?.ok_or_else(|| {
            PortError::Store(format!(
                "{} has no athlete value record: a push only carries a locally confirmed FTP \
                 (BE-84, SYNC-15)",
                destination.word()
            ))
        })?;
        if stored.source != AthleteValueSource::Local {
            return Err(PortError::Store(format!(
                "{}'s athlete record names the source {:?}: only a locally confirmed FTP is ever \
                 pushed (WKT-16, SYNC-15)",
                destination.word(),
                stored.source.word()
            )));
        }
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "UPDATE sync_athlete_values SET pushed_ftp_w = ?1, pushed_at_ms = ?2 \
             WHERE destination = ?3",
            params![i64::from(ftp_w.value()), at_ms, destination.word()],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        self.athlete_value_record(destination)?.ok_or_else(|| {
            PortError::Store("the athlete record was not readable after its commit".to_string())
        })
    }

    fn athlete_value_proposal(
        &self,
        destination: SyncDestination,
    ) -> Result<Option<AthleteValueProposal>, PortError> {
        let raw = self
            .conn()
            .query_row(SELECT_PROPOSAL, params![destination.word()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        let Some((
            destination_word,
            ftp_w,
            source,
            fetched_at_ms,
            current_local_w,
            remote_updated_at_ms,
            declined,
        )) = raw
        else {
            return Ok(None);
        };
        let destination = SyncDestination::from_word(&destination_word)?;
        let source = parse_source(&source)?;
        if source != AthleteValueSource::Intervals {
            return Err(PortError::Store(format!(
                "corrupt sync_athlete_value_proposals.source: {:?} (expected \"intervals\")",
                source.word()
            )));
        }
        let declined = match declined {
            0 => false,
            1 => true,
            other => {
                return Err(PortError::Store(format!(
                    "corrupt sync_athlete_value_proposals.declined: {other} (expected 0 or 1)"
                )));
            }
        };
        Ok(Some(AthleteValueProposal {
            destination,
            value: stored_watt("sync_athlete_value_proposals.ftp_w", ftp_w)?,
            source,
            fetched_at_ms,
            current_local: stored_watt(
                "sync_athlete_value_proposals.current_local_w",
                current_local_w,
            )?,
            remote_updated_at_ms,
            declined,
        }))
    }

    fn save_athlete_value_proposal(
        &mut self,
        proposal: &AthleteValueProposal,
    ) -> Result<AthleteValueProposal, PortError> {
        if proposal.source != AthleteValueSource::Intervals {
            return Err(PortError::Store(format!(
                "a proposal's source is \"intervals\", not {:?} (SYNC-15)",
                proposal.source.word()
            )));
        }
        // A corrupt stored proposal refuses the write before it happens.
        let _ = self.athlete_value_proposal(proposal.destination)?;
        // The proposal (with its declined flag) replicates as one LWW setting
        // (plan §10.3, decision 8).
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "INSERT INTO sync_athlete_value_proposals (destination, ftp_w, source, fetched_at_ms, \
             current_local_w, remote_updated_at_ms, declined) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(destination) DO UPDATE SET ftp_w = excluded.ftp_w, \
             source = excluded.source, fetched_at_ms = excluded.fetched_at_ms, \
             current_local_w = excluded.current_local_w, \
             remote_updated_at_ms = excluded.remote_updated_at_ms, \
             declined = excluded.declined",
            params![
                proposal.destination.word(),
                i64::from(proposal.value.value()),
                proposal.source.word(),
                proposal.fetched_at_ms,
                i64::from(proposal.current_local.value()),
                proposal.remote_updated_at_ms,
                i64::from(proposal.declined),
            ],
        )
        .map_err(db_error)?;
        stamp_proposal(&tx, proposal.destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        self.athlete_value_proposal(proposal.destination)?
            .ok_or_else(|| {
                PortError::Store("the proposal was not readable after its commit".to_string())
            })
    }

    fn mark_athlete_value_proposal_declined(
        &mut self,
        destination: SyncDestination,
    ) -> Result<AthleteValueProposal, PortError> {
        if self.athlete_value_proposal(destination)?.is_none() {
            return Err(PortError::Store(format!(
                "{} has no athlete value proposal to decline",
                destination.word()
            )));
        }
        // The declined state is part of the replicated proposal (decision 8):
        // a declined proposal does not reappear on another device.
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "UPDATE sync_athlete_value_proposals SET declined = 1 WHERE destination = ?1",
            params![destination.word()],
        )
        .map_err(db_error)?;
        stamp_proposal(&tx, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        self.athlete_value_proposal(destination)?.ok_or_else(|| {
            PortError::Store("the proposal was not readable after its commit".to_string())
        })
    }

    fn clear_athlete_value_proposal(
        &mut self,
        destination: SyncDestination,
    ) -> Result<(), PortError> {
        // A cleared proposal is the `null` payload of the same key, never a
        // delete record (plan §10.3).
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "DELETE FROM sync_athlete_value_proposals WHERE destination = ?1",
            params![destination.word()],
        )
        .map_err(db_error)?;
        stamp_proposal(&tx, destination, stamp.as_ref())?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}

/// Stamp the replicated proposal key of `destination` after a write.
fn stamp_proposal(
    tx: &rusqlite::Transaction<'_>,
    destination: SyncDestination,
    hlc: Option<&sb_ports::Hlc>,
) -> Result<(), PortError> {
    if let Some(hlc) = hlc {
        crate::link_state::stamp_setting_key_in(
            tx,
            &format!("sync_athlete_values.{}.proposal", destination.word()),
            hlc,
        )?;
    }
    Ok(())
}

/// Parse a stored direction word; an unknown word is a loud, permanent store
/// error, never a silent `off`.
fn parse_direction(word: &str) -> Result<AthleteValueDirection, PortError> {
    AthleteValueDirection::parse(word).ok_or_else(|| {
        PortError::Store(format!(
            "corrupt sync_athlete_values.direction: {word:?} (expected \"off\", \"download\" or \
             \"twoWay\")"
        ))
    })
}

/// Parse a stored source word; an unknown word is a loud, permanent store
/// error, never a silent default.
fn parse_source(word: &str) -> Result<AthleteValueSource, PortError> {
    AthleteValueSource::parse(word).ok_or_else(|| {
        PortError::Store(format!(
            "corrupt athlete value source: {word:?} (expected \"default\", \"local\" or \
             \"intervals\")"
        ))
    })
}

/// Read a stored wattage back: a value outside `Watt`'s range is a corrupt
/// row (the column's CHECK keeps 0 and >2500 out, this guards the rest).
fn stored_watt(column: &str, raw: i64) -> Result<Watt, PortError> {
    let value = u16::try_from(raw).map_err(|_| {
        PortError::Store(format!(
            "corrupt {column}: {raw} is not a wattage in 1..=2500"
        ))
    })?;
    Watt::new(value).map_err(|_| {
        PortError::Store(format!(
            "corrupt {column}: {raw} is not a wattage in 1..=2500"
        ))
    })
}
