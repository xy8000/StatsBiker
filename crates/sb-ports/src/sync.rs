//! The sync-switch port (SYNC-16, PLT-11, BE-53, D-V4-8).
//!
//! The four independent switches of one sync destination live in the client's
//! local store and are readable and writable with no network and no credential
//! present: `metadata`, `plannedWorkouts`, `templateLibrary` and `rideUpload`.
//! **All four are off at first run** and a missing stored row reads as all off
//! — never an invented on. Turning a switch off is what keeps the app silent
//! by default (NFR-60, PLT-11): `ride upload off` means zero upload attempts
//! and nothing queued, enforced by the upload use case before any port call.
//!
//! The words are the contract's lower-case literals (RC-10): the destination
//! `intervals` and the kinds `metadata`, `plannedWorkouts`, `templateLibrary`,
//! `rideUpload`. An unknown word is a loud [`PortError::Store`], never a
//! silent fallback to a default.

use crate::error::PortError;

/// The one destination of the v0.4 slice (D-V4-2, Q43 = a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncDestination {
    /// Intervals.icu — the only destination of this slice.
    Intervals,
}

impl SyncDestination {
    /// Every destination in the fixed order the contract lists them.
    pub const ALL: [SyncDestination; 1] = [SyncDestination::Intervals];

    /// The contract's lower-case destination word: `intervals`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncDestination::Intervals => "intervals",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "intervals" => Some(SyncDestination::Intervals),
            _ => None,
        }
    }

    /// Parse the stored/wire word, answering an unknown word as a loud,
    /// permanent [`PortError::Store`] — never a silent default.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown sync destination {word:?} (expected \"intervals\")"
            ))
        })
    }
}

/// One of the destination's four independent switches (SYNC-16, D-V4-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncSwitchKind {
    /// Athlete metadata (SYNC-15).
    Metadata,
    /// Planned workouts.
    PlannedWorkouts,
    /// Template library.
    TemplateLibrary,
    /// Ride uploads (SYNC-01; the one built path of this slice).
    RideUpload,
}

impl SyncSwitchKind {
    /// The four switches in the fixed order the contract carries them.
    pub const ALL: [SyncSwitchKind; 4] = [
        SyncSwitchKind::Metadata,
        SyncSwitchKind::PlannedWorkouts,
        SyncSwitchKind::TemplateLibrary,
        SyncSwitchKind::RideUpload,
    ];

    /// The contract's lower-case literal: `metadata`, `plannedWorkouts`,
    /// `templateLibrary` or `rideUpload`.
    pub const fn word(self) -> &'static str {
        match self {
            SyncSwitchKind::Metadata => "metadata",
            SyncSwitchKind::PlannedWorkouts => "plannedWorkouts",
            SyncSwitchKind::TemplateLibrary => "templateLibrary",
            SyncSwitchKind::RideUpload => "rideUpload",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "metadata" => Some(SyncSwitchKind::Metadata),
            "plannedWorkouts" => Some(SyncSwitchKind::PlannedWorkouts),
            "templateLibrary" => Some(SyncSwitchKind::TemplateLibrary),
            "rideUpload" => Some(SyncSwitchKind::RideUpload),
            _ => None,
        }
    }

    /// Parse the stored/wire word, answering an unknown word as a loud,
    /// permanent [`PortError::Store`] — never a silent fallback.
    pub fn from_word(word: &str) -> Result<Self, PortError> {
        Self::parse(word).ok_or_else(|| {
            PortError::Store(format!(
                "unknown sync switch kind {word:?} (expected \"metadata\", \
                 \"plannedWorkouts\", \"templateLibrary\" or \"rideUpload\")"
            ))
        })
    }
}

/// One destination's four switch values. [`Default`] is all four `false`
/// (SYNC-16: all off at first run; a missing row reads as all off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncSwitches {
    pub metadata: bool,
    pub planned_workouts: bool,
    pub template_library: bool,
    pub ride_upload: bool,
}

impl SyncSwitches {
    /// All four switches off — the fresh-store default.
    pub const ALL_OFF: Self = Self {
        metadata: false,
        planned_workouts: false,
        template_library: false,
        ride_upload: false,
    };

    /// Whether the named switch is on.
    pub const fn is_on(&self, kind: SyncSwitchKind) -> bool {
        match kind {
            SyncSwitchKind::Metadata => self.metadata,
            SyncSwitchKind::PlannedWorkouts => self.planned_workouts,
            SyncSwitchKind::TemplateLibrary => self.template_library,
            SyncSwitchKind::RideUpload => self.ride_upload,
        }
    }

    /// Flip one switch in place, leaving the other three unchanged.
    pub fn set(&mut self, kind: SyncSwitchKind, enabled: bool) {
        match kind {
            SyncSwitchKind::Metadata => self.metadata = enabled,
            SyncSwitchKind::PlannedWorkouts => self.planned_workouts = enabled,
            SyncSwitchKind::TemplateLibrary => self.template_library = enabled,
            SyncSwitchKind::RideUpload => self.ride_upload = enabled,
        }
    }

    /// The same record with one switch set, leaving the other three unchanged.
    pub fn with(mut self, kind: SyncSwitchKind, enabled: bool) -> Self {
        self.set(kind, enabled);
        self
    }
}

/// The four sync switches of one destination (SYNC-16, BE-53).
///
/// One [`SyncSwitchesPort::set_sync_switch`] call is one durable write: the
/// store creates the destination's row with the value written or updates the
/// one column, commits, and returns the stored record. A missing row reads
/// as [`SyncSwitches::ALL_OFF`].
pub trait SyncSwitchesPort {
    /// Read the destination's four switches; a missing row reads as all off.
    fn sync_switches(&self, destination: SyncDestination) -> Result<SyncSwitches, PortError>;

    /// Write one switch and return the stored record after commit. The other
    /// three switches keep their stored value.
    fn set_sync_switch(
        &mut self,
        destination: SyncDestination,
        kind: SyncSwitchKind,
        enabled: bool,
    ) -> Result<SyncSwitches, PortError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_words_round_trip_and_unknown_words_are_a_loud_store_error() {
        assert_eq!(SyncDestination::ALL, [SyncDestination::Intervals]);
        assert_eq!(SyncDestination::Intervals.word(), "intervals");
        assert_eq!(
            SyncDestination::parse("intervals"),
            Some(SyncDestination::Intervals)
        );
        assert_eq!(SyncDestination::parse("strava"), None);
        assert_eq!(
            SyncDestination::from_word("intervals").unwrap(),
            SyncDestination::Intervals
        );
        let err = SyncDestination::from_word("strava").expect_err("unknown destination");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("strava"), "{err}");
    }

    #[test]
    fn switch_kinds_round_trip_in_the_fixed_order() {
        let words: Vec<&str> = SyncSwitchKind::ALL.iter().map(|kind| kind.word()).collect();
        assert_eq!(
            words,
            [
                "metadata",
                "plannedWorkouts",
                "templateLibrary",
                "rideUpload"
            ]
        );
        for kind in SyncSwitchKind::ALL {
            assert_eq!(SyncSwitchKind::parse(kind.word()), Some(kind));
            assert_eq!(SyncSwitchKind::from_word(kind.word()).unwrap(), kind);
        }
        assert_eq!(SyncSwitchKind::parse("bogus"), None);
        let err = SyncSwitchKind::from_word("bogus").expect_err("unknown switch kind");
        assert!(matches!(err, PortError::Store(_)), "got {err:?}");
        assert!(err.is_permanent());
        assert!(err.to_string().contains("bogus"), "{err}");
    }

    #[test]
    fn default_is_all_off_and_each_switch_flips_independently() {
        let off = SyncSwitches::default();
        assert_eq!(off, SyncSwitches::ALL_OFF);
        for kind in SyncSwitchKind::ALL {
            assert!(!off.is_on(kind), "{} must be off at first run", kind.word());
        }
        for kind in SyncSwitchKind::ALL {
            let on = SyncSwitches::ALL_OFF.with(kind, true);
            for other in SyncSwitchKind::ALL {
                assert_eq!(on.is_on(other), other == kind, "{}", other.word());
            }
            let mut toggled = on;
            toggled.set(kind, false);
            assert_eq!(toggled, SyncSwitches::ALL_OFF);
        }
    }
}
