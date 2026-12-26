//! The per-destination field-mapping double and the shared
//! `SyncFieldMappingPort` contract (SYNC-12, BE-81).
//!
//! [`field_mapping_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from
//! `tests/sync_field_mapping_sqlite.rs`); the test at the bottom runs the same
//! suite against [`InMemoryFieldMappings`], so the double and the adapter
//! cannot drift apart without failing a test.

use std::collections::HashMap;

use sb_ports::{FieldMapping, FieldMappingField, PortError, SyncDestination, SyncFieldMappingPort};

/// In-memory `SyncFieldMappingPort` double: a destination with no row reads
/// as its defaults (`FieldMapping::defaults`), each field's opt-out flips
/// independently and the write answers the stored mapping.
#[derive(Debug, Clone, Default)]
pub struct InMemoryFieldMappings {
    by_destination: HashMap<SyncDestination, FieldMapping>,
}

impl InMemoryFieldMappings {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The defaults-only `SyncFieldMappingPort` double (SYNC-12, BE-81): every
/// destination reads the drawn defaults of the frame and a write is a loud
/// `PortError::Store` because nothing is stored. It is zero-sized and `Sync`,
/// so a test that only needs the defaults can lend `&DEFAULT_FIELD_MAPPINGS`
/// for its whole body; a test that changes the mapping uses
/// [`InMemoryFieldMappings`].
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultFieldMappings;

/// The one static instance of [`DefaultFieldMappings`].
pub static DEFAULT_FIELD_MAPPINGS: DefaultFieldMappings = DefaultFieldMappings;

impl SyncFieldMappingPort for DefaultFieldMappings {
    fn field_mapping(&self, destination: SyncDestination) -> Result<FieldMapping, PortError> {
        if !destination.is_outbound() {
            return Err(pull_only("read", destination));
        }
        Ok(FieldMapping::defaults(destination))
    }

    fn set_field_enabled(
        &mut self,
        destination: SyncDestination,
        _field: FieldMappingField,
        _enabled: bool,
    ) -> Result<FieldMapping, PortError> {
        if !destination.is_outbound() {
            return Err(pull_only("write", destination));
        }
        Err(PortError::Store(
            "the defaults-only field-mapping double stores no write; use InMemoryFieldMappings"
                .to_string(),
        ))
    }
}

impl SyncFieldMappingPort for InMemoryFieldMappings {
    fn field_mapping(&self, destination: SyncDestination) -> Result<FieldMapping, PortError> {
        if !destination.is_outbound() {
            return Err(pull_only("read", destination));
        }
        Ok(self
            .by_destination
            .get(&destination)
            .cloned()
            .unwrap_or_else(|| FieldMapping::defaults(destination)))
    }

    fn set_field_enabled(
        &mut self,
        destination: SyncDestination,
        field: FieldMappingField,
        enabled: bool,
    ) -> Result<FieldMapping, PortError> {
        if !destination.is_outbound() {
            return Err(pull_only("write", destination));
        }
        let entry = self
            .by_destination
            .entry(destination)
            .or_insert_with(|| FieldMapping::defaults(destination));
        entry.set_enabled(field, enabled);
        Ok(entry.clone())
    }
}

/// The loud refusal of a pull-only source's field mapping (BE-83, SYNC-12):
/// Garmin's fields arrive from the source, so there is nothing to read or
/// write.
fn pull_only(verb: &str, destination: SyncDestination) -> PortError {
    PortError::Store(format!(
        "{} is a pull-only source: its fields arrive from the source, there is no field mapping \
         to {verb} (SYNC-12, BE-83)",
        destination.word()
    ))
}

/// The `SyncFieldMappingPort` contract (SYNC-12, BE-81).
///
/// `fresh` returns a new store in its fresh-install state — for the adapter, a
/// new database file; for the testkit, an empty [`InMemoryFieldMappings`].
pub fn field_mapping_port_contract(mut fresh: impl FnMut() -> Box<dyn SyncFieldMappingPort>) {
    // 1. A fresh store reads the drawn defaults for every outbound
    //    destination: Description off, the other three on.
    {
        let port = fresh();
        for destination in SyncDestination::ALL {
            let mapping = port
                .field_mapping(destination)
                .expect("a fresh store reads its field mapping");
            assert_eq!(
                mapping,
                FieldMapping::defaults(destination),
                "{}: the drawn defaults",
                destination.word()
            );
            assert!(
                !mapping.is_enabled(FieldMappingField::Description),
                "Description is off by default"
            );
            assert_eq!(mapping.enabled_count(), 3);
        }
    }

    // 2. Each opt-out persists independently, the other three are unchanged
    //    and the count follows.
    {
        let mut port = fresh();
        let mut expected = FieldMapping::defaults(SyncDestination::Strava);
        for field in FieldMappingField::ALL {
            let target = !expected.is_enabled(field);
            let returned = port
                .set_field_enabled(SyncDestination::Strava, field, target)
                .unwrap_or_else(|error| panic!("set {}: {error}", field.word()));
            expected.set_enabled(field, target);
            assert_eq!(
                returned,
                expected,
                "setting {} changes only that field",
                field.word()
            );
            let stored = port
                .field_mapping(SyncDestination::Strava)
                .expect("reload after the write");
            assert_eq!(stored, expected);
            for other in FieldMappingField::ALL {
                assert_eq!(
                    stored.is_enabled(other),
                    expected.is_enabled(other),
                    "after setting {}, {} reads as expected",
                    field.word(),
                    other.word()
                );
            }
        }
        // The other destination is untouched by a write to Strava.
        assert_eq!(
            port.field_mapping(SyncDestination::Intervals).unwrap(),
            FieldMapping::defaults(SyncDestination::Intervals),
            "the destinations have their own rows"
        );
    }

    // 3. Writing the stored value again is idempotent.
    {
        let mut port = fresh();
        let first = port
            .set_field_enabled(
                SyncDestination::Intervals,
                FieldMappingField::Description,
                true,
            )
            .expect("turn description on");
        let second = port
            .set_field_enabled(
                SyncDestination::Intervals,
                FieldMappingField::Description,
                true,
            )
            .expect("turn description on again");
        assert_eq!(first, second);
        assert_eq!(first.enabled_count(), 4);
    }

    // 4. An invalid field word is a loud `PortError::Store`.
    {
        let err =
            FieldMappingField::from_word("sport_type").expect_err("invalid field mapping word");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_field_mappings_pass_the_port_contract() {
        field_mapping_port_contract(|| Box::new(InMemoryFieldMappings::new()));
    }

    #[test]
    fn the_defaults_only_double_reads_the_defaults_and_refuses_a_write() {
        let mut double = DefaultFieldMappings;
        for destination in SyncDestination::ALL {
            assert_eq!(
                double.field_mapping(destination).unwrap(),
                FieldMapping::defaults(destination)
            );
        }
        let err = double
            .set_field_enabled(
                SyncDestination::Strava,
                FieldMappingField::Description,
                true,
            )
            .expect_err("the defaults-only double stores no write");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert_eq!(
            DEFAULT_FIELD_MAPPINGS
                .field_mapping(SyncDestination::Strava)
                .unwrap(),
            FieldMapping::defaults(SyncDestination::Strava)
        );
    }
}
