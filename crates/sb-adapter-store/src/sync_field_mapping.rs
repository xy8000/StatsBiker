//! The SQLite per-destination field-mapping adapter (BE-81, SYNC-12).
//!
//! Reads and writes the per-destination row of the typed `sync_field_mapping`
//! table created by migration 31. A destination with no row reads as the drawn
//! defaults of the DSN-07 frame ([`FieldMapping::defaults`]: Name `Ride title`
//! on, Description `Ride notes` off, Privacy `Private` on, Sport type `Ride`
//! on), never an invented value. A write is one SQLite transaction: the
//! destination's row is created from the defaults when it does not exist yet,
//! the one named flag column is updated (or inserted with the value written),
//! and the stored mapping is read back only after commit (NFR-32, NFR-33).
//!
//! A stored flag that is not 0/1 or an empty stored source value is a loud,
//! permanent [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_ports::{
    FieldMapping, FieldMappingField, MappedField, PortError, SyncDestination, SyncFieldMappingPort,
};

use crate::db::{SqliteStore, db_error};

const SELECT_FIELD_MAPPING: &str = "SELECT name_source, name_enabled, description_source, \
     description_enabled, privacy_source, privacy_enabled, sport_type_source, \
     sport_type_enabled FROM sync_field_mapping WHERE destination = ?1";

const INSERT_FIELD_MAPPING: &str = "INSERT OR IGNORE INTO sync_field_mapping \
     (destination, name_source, name_enabled, description_source, description_enabled, \
      privacy_source, privacy_enabled, sport_type_source, sport_type_enabled) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";

impl SyncFieldMappingPort for SqliteStore {
    fn field_mapping(&self, destination: SyncDestination) -> Result<FieldMapping, PortError> {
        if !destination.is_outbound() {
            return Err(PortError::Store(format!(
                "{} is a pull-only source: its fields arrive from the source, there is no field \
                 mapping to read (SYNC-12, BE-83)",
                destination.word()
            )));
        }
        let raw = self
            .conn()
            .query_row(SELECT_FIELD_MAPPING, params![destination.word()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            })
            .optional()
            .map_err(db_error)?;
        let Some((
            name_source,
            name_enabled,
            description_source,
            description_enabled,
            privacy_source,
            privacy_enabled,
            sport_type_source,
            sport_type_enabled,
        )) = raw
        else {
            // A missing row reads as the drawn defaults (SYNC-12: per-
            // destination defaults, never an invented off or on).
            return Ok(FieldMapping::defaults(destination));
        };
        Ok(FieldMapping {
            destination,
            name: mapped_field("name", name_source, name_enabled)?,
            description: mapped_field("description", description_source, description_enabled)?,
            privacy: mapped_field("privacy", privacy_source, privacy_enabled)?,
            sport_type: mapped_field("sport_type", sport_type_source, sport_type_enabled)?,
        })
    }

    fn set_field_enabled(
        &mut self,
        destination: SyncDestination,
        field: FieldMappingField,
        enabled: bool,
    ) -> Result<FieldMapping, PortError> {
        if !destination.is_outbound() {
            return Err(PortError::Store(format!(
                "{} is a pull-only source: its fields arrive from the source, there is no field \
                 mapping to write (SYNC-12, BE-83)",
                destination.word()
            )));
        }
        // Validate the stored row first: a corrupt row is refused before any
        // write, so a refused call changes nothing.
        let mut next = self.field_mapping(destination)?;
        next.set_enabled(field, enabled);
        // Every field column of the mapping is one replicated LWW setting
        // (plan §10.3): `sync_field_mapping.<destination>.<field>`.
        let stamp = self.next_local_hlc()?;
        let tx = self.write_tx().map_err(db_error)?;
        let inserted = tx
            .execute(
                INSERT_FIELD_MAPPING,
                params![
                    destination.word(),
                    next.name.source,
                    next.name.enabled,
                    next.description.source,
                    next.description.enabled,
                    next.privacy.source,
                    next.privacy.enabled,
                    next.sport_type.source,
                    next.sport_type.enabled,
                ],
            )
            .map_err(db_error)?;
        if inserted == 0 {
            // The row exists: update only the field that was named.
            let column = enabled_column(field);
            let sql = format!("UPDATE sync_field_mapping SET {column} = ?1 WHERE destination = ?2");
            tx.execute(&sql, params![enabled, destination.word()])
                .map_err(db_error)?;
        }
        if let Some(hlc) = &stamp {
            crate::link_state::stamp_setting_key_in(
                &tx,
                &format!(
                    "sync_field_mapping.{}.{}",
                    destination.word(),
                    enabled_column(field)
                ),
                hlc,
            )?;
        }
        // Returns only after the transaction is committed (NFR-33).
        tx.commit().map_err(db_error)?;
        self.field_mapping(destination)
    }
}

/// The typed flag column that stores one field's opt-out.
fn enabled_column(field: FieldMappingField) -> &'static str {
    match field {
        FieldMappingField::Name => "name_enabled",
        FieldMappingField::Description => "description_enabled",
        FieldMappingField::Privacy => "privacy_enabled",
        FieldMappingField::SportType => "sport_type_enabled",
    }
}

/// One stored field: the source value must be non-empty and the flag 0/1.
fn mapped_field(column: &str, source: String, enabled: i64) -> Result<MappedField, PortError> {
    if source.is_empty() {
        return Err(PortError::Store(format!(
            "corrupt sync_field_mapping.{column}_source: the source value is empty"
        )));
    }
    let enabled = match enabled {
        0 => false,
        1 => true,
        other => {
            return Err(PortError::Store(format!(
                "corrupt sync_field_mapping.{column}_enabled: {other} (expected 0 or 1)"
            )));
        }
    };
    Ok(MappedField { source, enabled })
}
