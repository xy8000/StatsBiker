//! The field-mapping use case (BE-81, SYNC-12).
//!
//! The use case owns the contract's word rules and the port performs the
//! durable write. It knows no path, no SQL and no file handle: the store is
//! whatever implements [`SyncFieldMappingPort`]. A destination with no stored
//! mapping reads as the per-destination defaults of the DSN-07 frame (Name
//! `Ride title` on, Description `Ride notes` off, Privacy `Private` on, Sport
//! type `Ride` on); an unknown destination or field word is a loud, permanent
//! [`PortError::Store`], never a silent default.
//!
//! The returned [`FieldMapping`] is the stored record after commit — a changed
//! mapping applies to the next upload attempt and survives a restart because
//! the store's row is the record.

use sb_ports::{FieldMapping, FieldMappingField, SyncDestination, SyncFieldMappingPort};

use crate::error::AppError;

/// The per-destination field mapping as a stored setting (SYNC-12, BE-81).
pub struct FieldMappingSettings<'a> {
    port: &'a mut dyn SyncFieldMappingPort,
}

impl<'a> FieldMappingSettings<'a> {
    pub fn new(port: &'a mut dyn SyncFieldMappingPort) -> Self {
        Self { port }
    }

    /// Read the destination's mapping (typed destination); a missing row reads
    /// as the drawn defaults.
    pub fn field_mapping(&self, destination: SyncDestination) -> Result<FieldMapping, AppError> {
        Ok(self.port.field_mapping(destination)?)
    }

    /// Read the destination's mapping from the contract word (`intervals` or
    /// `strava`). An unknown word is a loud, permanent [`PortError::Store`].
    pub fn mapping_of(&self, destination: &str) -> Result<FieldMapping, AppError> {
        let destination = SyncDestination::from_word(destination)?;
        self.field_mapping(destination)
    }

    /// Opt one field in or out (typed destination and field) and return the
    /// stored mapping after commit; the other three fields keep their value.
    pub fn set_field(
        &mut self,
        destination: SyncDestination,
        field: FieldMappingField,
        enabled: bool,
    ) -> Result<FieldMapping, AppError> {
        Ok(self.port.set_field_enabled(destination, field, enabled)?)
    }

    /// Opt one field in or out from the contract words (`intervals`/`strava`,
    /// `name`/`description`/`privacy`/`sportType`) and return the stored
    /// mapping after commit. An unknown destination or field word is a loud,
    /// permanent [`PortError::Store`] and changes nothing.
    pub fn set_field_by_word(
        &mut self,
        destination: &str,
        field: &str,
        enabled: bool,
    ) -> Result<FieldMapping, AppError> {
        let destination = SyncDestination::from_word(destination)?;
        let field = FieldMappingField::from_word(field)?;
        self.set_field(destination, field, enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_use_case_reads_the_defaults_and_parses_contract_words() {
        // A test double that answers the defaults: the word rules live in the
        // use case, the durable write in the port. It enforces the port's
        // pull-only rule (a pull-only source has no field mapping, BE-83).
        struct Double;
        impl SyncFieldMappingPort for Double {
            fn field_mapping(
                &self,
                destination: SyncDestination,
            ) -> Result<FieldMapping, sb_ports::PortError> {
                if !destination.is_outbound() {
                    return Err(sb_ports::PortError::Store(format!(
                        "{} is pull-only: no field mapping",
                        destination.word()
                    )));
                }
                Ok(FieldMapping::defaults(destination))
            }
            fn set_field_enabled(
                &mut self,
                destination: SyncDestination,
                field: FieldMappingField,
                enabled: bool,
            ) -> Result<FieldMapping, sb_ports::PortError> {
                if !destination.is_outbound() {
                    return Err(sb_ports::PortError::Store(format!(
                        "{} is pull-only: no field mapping",
                        destination.word()
                    )));
                }
                let mut mapping = FieldMapping::defaults(destination);
                mapping.set_enabled(field, enabled);
                Ok(mapping)
            }
        }
        let mut double = Double;
        let mut settings = FieldMappingSettings::new(&mut double);
        let mapping = settings.mapping_of("strava").expect("strava is a word");
        assert_eq!(mapping, FieldMapping::defaults(SyncDestination::Strava));
        let mapping = settings
            .set_field_by_word("strava", "description", true)
            .expect("description is a field word");
        assert!(mapping.is_enabled(FieldMappingField::Description));
        assert_eq!(mapping.enabled_count(), 4);
        assert!(
            settings.mapping_of("garmin").is_err(),
            "the pull-only source has no field mapping (BE-83)"
        );
        assert!(
            settings.mapping_of("wahoo").is_err(),
            "an unknown destination word is refused"
        );
        assert!(settings.set_field_by_word("strava", "sport", true).is_err());
    }
}
