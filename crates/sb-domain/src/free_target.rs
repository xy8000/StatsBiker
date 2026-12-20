//! The manual ERG watt target of a free ride (WKT-26, operator decision
//! 2026-12-20).
//!
//! A free ride starts in SIM with manual resistance and no target. Switched to
//! ERG it holds a **manual** watt target instead of a plan target: the athlete
//! sets it with the free-ride target command and the core validates it here,
//! never the UI. The bounds are derived from the domain's [`Watt`] unit:
//! `Watt::MAX` (2 500 W) stays the type's hard ceiling, while a free-ride
//! target is bounded to what a trainer can meaningfully hold and a rider can
//! ask for:
//!
//! * **25 W minimum** — below the smallest useful ERG resistance (the ride's
//!   own 20 % pause hold of a 25 W target is still 5 W, and the lowest
//!   planned `% FTP` target at the 150 W FTP floor is 75 W);
//! * **1 500 W maximum** — above every trainer's controllable target and every
//!   sustained rider effort;
//! * **5 W step** — the increment of the free-ride target stepper, published
//!   to the UI so it does no bound arithmetic of its own.
//!
//! The default for the first SIM → ERG switch is the ride's effective FTP
//! clamped into these bounds: the free ride starts at 100 % of the FTP, so its
//! ERG mode opens at the rider's own base watts until the athlete changes it.

use crate::error::DomainError;
use crate::workout::Watt;

/// The lowest manual ERG target of a free ride, watts.
pub const FREE_TARGET_MIN_W: u16 = 25;
/// The highest manual ERG target of a free ride, watts.
pub const FREE_TARGET_MAX_W: u16 = 1_500;
/// The step of the free-ride target stepper, watts.
pub const FREE_TARGET_STEP_W: u16 = 5;

/// A manual ERG target for a free ride, `25..=1500 W` (WKT-26, operator
/// decision 2026-12-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FreeTarget(Watt);

impl FreeTarget {
    /// Build a free-ride target; anything outside
    /// [`FREE_TARGET_MIN_W`]`..=`[`FREE_TARGET_MAX_W`] is refused
    /// ([`DomainError::FreeTargetOutOfRange`]).
    pub fn new(watts: u16) -> Result<Self, DomainError> {
        if !(FREE_TARGET_MIN_W..=FREE_TARGET_MAX_W).contains(&watts) {
            return Err(DomainError::FreeTargetOutOfRange(watts));
        }
        Ok(Self(Watt::new(watts)?))
    }

    /// The target a free ride enters ERG with when the athlete has not set one
    /// yet: the ride's effective FTP, clamped into the target bounds.
    pub fn default_for(ftp: Watt) -> Self {
        Self(Watt::saturating(
            ftp.value().clamp(FREE_TARGET_MIN_W, FREE_TARGET_MAX_W),
        ))
    }

    /// The target as the domain's watt value.
    pub fn watts(self) -> Watt {
        self.0
    }

    /// The target in whole watts.
    pub fn value(self) -> u16 {
        self.0.value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    #[test]
    fn the_bounds_are_inclusive_and_stay_inside_the_watt_unit() {
        assert_eq!(FREE_TARGET_MIN_W, 25);
        assert_eq!(FREE_TARGET_MAX_W, 1_500);
        assert_eq!(FREE_TARGET_STEP_W, 5);
        assert!(FREE_TARGET_MIN_W > Watt::ZERO.value());
        assert!(
            FreeTarget::new(Watt::MAX).is_err(),
            "the free-ride ceiling stays below the watt unit's own maximum"
        );

        assert_eq!(FreeTarget::new(25).unwrap().value(), 25);
        assert_eq!(FreeTarget::new(1_500).unwrap().value(), 1_500);
        assert_eq!(FreeTarget::new(250).unwrap().watts(), watts(250));
        assert_eq!(
            FreeTarget::new(251).unwrap().value() % FREE_TARGET_STEP_W,
            1
        );
    }

    #[test]
    fn anything_outside_the_bounds_is_refused() {
        assert_eq!(
            FreeTarget::new(0),
            Err(DomainError::FreeTargetOutOfRange(0))
        );
        assert_eq!(
            FreeTarget::new(24),
            Err(DomainError::FreeTargetOutOfRange(24))
        );
        assert_eq!(
            FreeTarget::new(1_501),
            Err(DomainError::FreeTargetOutOfRange(1_501))
        );
        assert_eq!(
            FreeTarget::new(u16::MAX),
            Err(DomainError::FreeTargetOutOfRange(u16::MAX))
        );
    }

    #[test]
    fn the_default_is_the_effective_ftp_clamped_into_the_bounds() {
        assert_eq!(FreeTarget::default_for(watts(200)).value(), 200);
        assert_eq!(FreeTarget::default_for(watts(150)).value(), 150);
        assert_eq!(FreeTarget::default_for(watts(400)).value(), 400);
        assert_eq!(
            FreeTarget::default_for(Watt::ZERO).value(),
            FREE_TARGET_MIN_W,
            "below the floor opens at the floor"
        );
        assert_eq!(
            FreeTarget::default_for(Watt::saturating(Watt::MAX)).value(),
            FREE_TARGET_MAX_W,
            "above the ceiling opens at the ceiling"
        );
    }
}
