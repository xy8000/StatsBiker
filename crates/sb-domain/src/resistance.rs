//! Manual SIM resistance (WKT-26, BE-22).
//!
//! A free ride runs in SIM with **manual resistance** in percent: the
//! `RESISTANCE 42 %` stat of the 04 ride screen and the live readout's
//! `resistanceLevel` (RC-02). The domain holds the value and its bounds; the
//! adapter maps it onto the trainer's own control (FTMS Target Resistance
//! Level, written in tenths of a percent — an adapter detail, never a domain
//! rule).

/// The lowest manual resistance, percent.
pub const RESISTANCE_MIN_PERCENT: u8 = 0;
/// The highest manual resistance, percent.
pub const RESISTANCE_MAX_PERCENT: u8 = 100;
/// The resistance a free ride starts at: neutral 0 %.
pub const RESISTANCE_DEFAULT_PERCENT: u8 = RESISTANCE_MIN_PERCENT;

/// A manual SIM resistance in whole percent, `0..=100` (WKT-26, BE-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResistancePercent(u8);

impl ResistancePercent {
    /// Build a resistance value; anything above 100 % is refused
    /// ([`crate::DomainError::ResistanceOutOfRange`]).
    pub fn new(percent: u8) -> Result<Self, crate::DomainError> {
        if percent > RESISTANCE_MAX_PERCENT {
            return Err(crate::DomainError::ResistanceOutOfRange(u16::from(percent)));
        }
        Ok(Self(percent))
    }

    /// The value in percent.
    pub const fn value(self) -> u8 {
        self.0
    }
}

impl Default for ResistancePercent {
    fn default() -> Self {
        Self(RESISTANCE_DEFAULT_PERCENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bounds_are_inclusive_and_bound_the_default() {
        assert_eq!(ResistancePercent::default().value(), 0);
        assert_eq!(ResistancePercent::new(0).unwrap().value(), 0);
        assert_eq!(ResistancePercent::new(100).unwrap().value(), 100);
        assert_eq!(ResistancePercent::new(42).unwrap().value(), 42);
    }

    #[test]
    fn anything_above_one_hundred_percent_is_refused() {
        assert_eq!(
            ResistancePercent::new(101),
            Err(crate::DomainError::ResistanceOutOfRange(101))
        );
        assert_eq!(
            ResistancePercent::new(u8::MAX),
            Err(crate::DomainError::ResistanceOutOfRange(255))
        );
    }
}
