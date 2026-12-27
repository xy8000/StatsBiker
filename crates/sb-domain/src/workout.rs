//! Targets and the watt unit. A target is either absolute watts or a
//! percentage of FTP (WKT-02); resolution against an effective FTP is a pure
//! function so the same rule serves preview (WKT-10) and execution (WKT-19).

use crate::error::DomainError;

/// The athlete's base FTP when none has been set (WKT-16).
pub const FTP_DEFAULT_W: u16 = 200;
/// The lower bound of the base FTP the athlete may enter (WKT-16; operator
/// decision 2026-12-20: the internal range is `150 – 400 W` and the bounds
/// are not displayed on screen).
pub const FTP_MIN_W: u16 = 150;
/// The upper bound of the base FTP the athlete may enter (WKT-16; operator
/// decision 2026-12-20: raised from 300 to 400 W, internal only — the
/// pre-ride check draws no bounds line and the Settings dialog hint names no
/// figures; the bounds only stop the step buttons and validate the entry).
pub const FTP_MAX_W: u16 = 400;

/// Validate an entered base FTP against WKT-16's `150–400 W` range and answer
/// the [`Watt`] (BE-79): the bounds the pre-ride stepper and the settings
/// screen read from [`FTP_MIN_W`] / [`FTP_MAX_W`], applied in the core so a
/// setup write cannot store a value the screen would refuse.
pub fn validate_ftp(value: u16) -> Result<Watt, DomainError> {
    if !(FTP_MIN_W..=FTP_MAX_W).contains(&value) {
        return Err(DomainError::FtpOutOfRange(value));
    }
    Watt::new(value)
}

/// A power value in whole watts. The trainer's own resolution is the floor;
/// the domain never invents fractions of a watt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Watt(u16);

impl Watt {
    pub const MAX: u16 = 2500;

    pub const ZERO: Watt = Watt(0);

    pub fn new(value: u16) -> Result<Self, DomainError> {
        if value > Self::MAX {
            return Err(DomainError::TargetOutOfRange(value));
        }
        Ok(Self(value))
    }

    /// For constants the compiler can range-check by eye (tests, zero).
    pub const fn saturating(value: u16) -> Self {
        if value > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(value)
        }
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

impl std::fmt::Display for Watt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} W", self.0)
    }
}

/// What a workout segment asks for, before the athlete's FTP is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Absolute(Watt),
    PercentFtp(u16),
}

impl Target {
    /// WKT-19: `percentage × effectiveFTP`, rounded half-up, absolute targets
    /// untouched. `ftp` is the effective FTP in force, never the stored base.
    pub fn resolve(self, ftp: Watt) -> Result<Watt, DomainError> {
        match self {
            Target::Absolute(w) => Ok(w),
            Target::PercentFtp(pct) => {
                if pct > 250 {
                    return Err(DomainError::PercentOutOfRange(pct));
                }
                let watts = (u32::from(ftp.value()) * u32::from(pct) + 50) / 100;
                Watt::new(u16::try_from(watts).unwrap_or(u16::MAX))
            }
        }
    }

    /// The target as per-mille of `ftp` — the `% FTP` unit the zone model
    /// reads (`heightPermille` of the profile and the live overview, ADR-0006).
    ///
    /// A `% FTP` target is its percentage × 10, exact and independent of
    /// `ftp`; an absolute target is converted against `ftp`, rounded half-up.
    /// A zero FTP cannot express a relative height and gives 0.
    pub fn permille_of(self, ftp: Watt) -> u32 {
        match self {
            Target::PercentFtp(percent) => u32::from(percent) * 10,
            Target::Absolute(watts) => {
                let ftp_w = u32::from(ftp.value());
                if ftp_w == 0 {
                    return 0;
                }
                (u32::from(watts.value()) * 1_000 + ftp_w / 2) / ftp_w
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ftp_bounds_are_150_to_400_watts() {
        // WKT-16, operator decision 2026-12-20: the internal FTP range is
        // 150–400 W (upper bound raised from 300 W); it is never displayed.
        assert_eq!(FTP_MIN_W, 150);
        assert_eq!(FTP_MAX_W, 400);
        assert_eq!(FTP_DEFAULT_W, 200);
    }

    #[test]
    fn an_entered_ftp_is_validated_against_the_150_to_400_watt_range() {
        // BE-79: the setup write uses the same WKT-16 bounds the stepper does.
        assert_eq!(validate_ftp(150), Ok(Watt::new(150).unwrap()));
        assert_eq!(validate_ftp(200), Ok(Watt::new(200).unwrap()));
        assert_eq!(validate_ftp(400), Ok(Watt::new(400).unwrap()));
        assert_eq!(validate_ftp(149), Err(DomainError::FtpOutOfRange(149)));
        assert_eq!(validate_ftp(401), Err(DomainError::FtpOutOfRange(401)));
        assert_eq!(validate_ftp(0), Err(DomainError::FtpOutOfRange(0)));
        assert_eq!(validate_ftp(2500), Err(DomainError::FtpOutOfRange(2500)));
    }

    #[test]
    fn percent_resolves_against_effective_ftp() {
        let ftp = Watt::new(200).unwrap();
        assert_eq!(Target::PercentFtp(88).resolve(ftp).unwrap().value(), 176);
        assert_eq!(Target::PercentFtp(100).resolve(ftp).unwrap().value(), 200);
        // A 1 % scale step on 200 W is 2 W, additive (WKT-19).
        assert_eq!(
            Target::PercentFtp(100)
                .resolve(Watt::new(202).unwrap())
                .unwrap()
                .value(),
            202
        );
    }

    #[test]
    fn absolute_targets_are_not_scaled() {
        let w = Watt::new(180).unwrap();
        assert_eq!(
            Target::Absolute(w)
                .resolve(Watt::new(400).unwrap())
                .unwrap(),
            w
        );
    }

    #[test]
    fn out_of_range_is_refused() {
        assert!(Watt::new(2501).is_err());
        assert!(
            Target::PercentFtp(300)
                .resolve(Watt::new(200).unwrap())
                .is_err()
        );
    }

    #[test]
    fn permille_of_ftp_is_the_percentage_times_ten_or_the_absolute_share() {
        let ftp = Watt::new(200).unwrap();
        assert_eq!(Target::PercentFtp(90).permille_of(ftp), 900);
        assert_eq!(
            Target::PercentFtp(90).permille_of(Watt::new(250).unwrap()),
            900,
            "a % FTP target is independent of the FTP it is shown against"
        );
        assert_eq!(
            Target::Absolute(Watt::new(200).unwrap()).permille_of(ftp),
            1_000
        );
        assert_eq!(
            Target::Absolute(Watt::new(125).unwrap()).permille_of(ftp),
            625,
            "half-up: 125 / 200 = 625 per-mille"
        );
        assert_eq!(
            Target::Absolute(Watt::new(1).unwrap()).permille_of(Watt::new(2_000).unwrap()),
            1,
            "half-up: 1 W of 2 000 W is 0.5 per-mille and rounds to 1"
        );
        assert_eq!(
            Target::Absolute(Watt::new(180).unwrap()).permille_of(Watt::ZERO),
            0,
            "a zero FTP cannot express a relative height"
        );
    }

    #[test]
    fn a_watt_displays_as_whole_watts_with_its_unit() {
        assert_eq!(Watt::new(250).unwrap().to_string(), "250 W");
        assert_eq!(Watt::ZERO.to_string(), "0 W");
        assert_eq!(Watt::new(Watt::MAX).unwrap().to_string(), "2500 W");
        assert_eq!(format!("{}", Watt::saturating(3000)), "2500 W");
    }

    #[test]
    fn saturating_watt_clamps_to_the_ceiling_and_keeps_valid_values() {
        assert_eq!(Watt::saturating(0), Watt::ZERO);
        assert_eq!(Watt::saturating(200), Watt::new(200).unwrap());
        assert_eq!(Watt::saturating(Watt::MAX), Watt::new(Watt::MAX).unwrap());
        assert_eq!(
            Watt::saturating(Watt::MAX + 1).value(),
            Watt::MAX,
            "one watt over the ceiling clamps down to it"
        );
        assert_eq!(
            Watt::saturating(u16::MAX).value(),
            Watt::MAX,
            "a value far above the ceiling clamps, never wraps"
        );
        assert_eq!(Watt::saturating(200).value(), 200);
    }
}
