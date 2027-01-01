//! FTP scaling (WKT-19, §8.9, NFR-59).
//!
//! The workout is a percentage plan; the scale changes the FTP it is ridden at,
//! never the percentages. The arithmetic is additive against the base FTP:
//!
//! ```text
//! n = n0 + d
//! effectiveFTP = baseFTP * (100 + n) / 100
//! ```
//!
//! `n0` is the stored start scale (default `0` = 100 %, bounded by the same
//! 50–200 % range), and `d` are the steps this ride takes. `d` is per-ride and
//! is never written back to `n0`. One press of the stepper adds or removes one
//! percent of the **start** FTP, never compounding.

use crate::error::DomainError;
use crate::plan::TargetSpec;
use crate::workout::{Target, Watt};

/// The lower bound of the scale: 50 % of the base FTP (`n = -50`).
pub const SCALE_MIN_N: i16 = -50;
/// The upper bound of the scale: 200 % of the base FTP (`n = +100`).
pub const SCALE_MAX_N: i16 = 100;
/// The default stored start scale: 100 % (`n0 = 0`).
pub const SCALE_DEFAULT_N: i16 = 0;
/// The widest negative step count `d = n - n0` a ride can reach: from the top
/// of the scale (`n0 = 100`) down to the floor (`n = -50`). A stored
/// intervention carries this `d`, not the scale offset `n` (WKT-19, §8.9).
pub const SCALE_STEP_MIN_D: i16 = SCALE_MIN_N - SCALE_MAX_N;
/// The widest positive step count `d = n - n0` a ride can reach: from the
/// floor of the scale (`n0 = -50`) up to the top (`n = 100`).
pub const SCALE_STEP_MAX_D: i16 = SCALE_MAX_N - SCALE_MIN_N;

/// The control refuses a value outside the range with the nearest valid one
/// (the WKT-08 shape: a disabled control, never an error text).
pub fn clamp_scale_n(n: i16) -> i16 {
    n.clamp(SCALE_MIN_N, SCALE_MAX_N)
}

/// The lower bound of the scale in per cent.
pub const SCALE_MIN_PERCENT: i16 = 100 + SCALE_MIN_N;
/// The upper bound of the scale in per cent.
pub const SCALE_MAX_PERCENT: i16 = 100 + SCALE_MAX_N;

/// Clamp a scale percentage to the 50–200 % range (issue 734: a chained
/// desired value clamps at the bound instead of writing an out-of-range
/// percentage). The control refuses a value outside the range with the
/// nearest valid one.
pub fn clamp_percent(percent: i16) -> i16 {
    percent.clamp(SCALE_MIN_PERCENT, SCALE_MAX_PERCENT)
}

/// A target after the current scale has been applied. A ramp keeps both
/// endpoints so work estimates can integrate the ramp as its average.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedTarget {
    pub from: Watt,
    pub to: Watt,
    pub ramp: bool,
}

impl ResolvedTarget {
    pub const fn power(watts: Watt) -> Self {
        Self {
            from: watts,
            to: watts,
            ramp: false,
        }
    }

    pub const fn ramp(from: Watt, to: Watt) -> Self {
        Self {
            from,
            to,
            ramp: true,
        }
    }

    /// The target a block starts at; a steady block is this value throughout.
    pub fn start(&self) -> Watt {
        self.from
    }

    /// The mean power of the resolved target, used for the work estimate.
    pub fn average(&self) -> Watt {
        if self.from == self.to {
            return self.from;
        }
        let sum = u32::from(self.from.value()) + u32::from(self.to.value());
        Watt::saturating(sum.div_ceil(2) as u16)
    }
}

/// The scale of one ride: the base FTP, the stored start scale `n0` and this
/// ride's own steps `d`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FtpScale {
    base: Watt,
    start_n: i16,
    steps: i16,
}

impl FtpScale {
    /// Start a ride at the stored start scale. A start scale outside 50–200 %
    /// is clamped to the nearest valid value; `d` always starts at zero.
    pub fn starting_at(base: Watt, start_scale_n: i16) -> Self {
        Self {
            base,
            start_n: clamp_scale_n(start_scale_n),
            steps: 0,
        }
    }

    pub fn base(&self) -> Watt {
        self.base
    }

    pub fn start_n(&self) -> i16 {
        self.start_n
    }

    pub fn steps(&self) -> i16 {
        self.steps
    }

    /// The current scale offset `n = n0 + d`.
    pub fn n(&self) -> i16 {
        clamp_scale_n(self.start_n.saturating_add(self.steps))
    }

    /// The scale as the athlete reads it: an integer percentage, 100 = base.
    pub fn percent(&self) -> u16 {
        (100 + self.n()) as u16
    }

    /// The stored start scale as a percentage; stepping during a ride does not
    /// change this value.
    pub fn start_percent(&self) -> u16 {
        (100 + self.start_n) as u16
    }

    /// Re-base the scale on a confirmed FTP edit (WKT-16, §8.9 "Interaction
    /// with an FTP change"): `baseFTP` moves to `base` and `n = n0 + d`
    /// carries over unchanged, so the effective FTP and every `% FTP` target
    /// resolve on the new base at the current scale. The step count `d` is the
    /// ride's own and is never reset by an FTP edit; the stored `n0` is
    /// untouched. The caller decides *when* the new base takes over — the next
    /// segment boundary for a running planned ride — this is pure arithmetic.
    pub fn with_base(self, base: Watt) -> Self {
        Self { base, ..self }
    }

    /// The effective FTP in tenths of a watt, so a 105 % start on 250 W reads
    /// 262.5 W rather than a rounded 263 W.
    pub fn effective_ftp_tenths(&self) -> u32 {
        u32::from(self.base.value()) * u32::from((100 + self.n()) as u16) / 10
    }

    /// The effective FTP in whole watts (rounded half-up) for display.
    pub fn effective_ftp(&self) -> Watt {
        let watts = (u32::from(self.base.value()) * u32::from((100 + self.n()) as u16) + 50) / 100;
        Watt::saturating(u16::try_from(watts).unwrap_or(u16::MAX))
    }

    /// Resolve one plan target against this scale. Absolute targets are never
    /// scaled; a percentage target is `percentage × baseFTP × (100 + n) / 100`,
    /// rounded half-up.
    pub fn resolve(&self, target: Target) -> Result<Watt, DomainError> {
        match target {
            Target::Absolute(watts) => Ok(watts),
            Target::PercentFtp(percent) => {
                if percent > 250 {
                    return Err(DomainError::PercentOutOfRange(percent));
                }
                let numerator = u64::from(percent)
                    * u64::from(self.base.value())
                    * u64::from((100 + self.n()) as u16);
                let watts = (numerator + 5_000) / 10_000;
                Watt::new(u16::try_from(watts).unwrap_or(u16::MAX))
            }
        }
    }

    pub fn resolve_spec(&self, spec: &TargetSpec) -> Result<ResolvedTarget, DomainError> {
        match spec {
            TargetSpec::Power(target) => Ok(ResolvedTarget::power(self.resolve(*target)?)),
            TargetSpec::Ramp { from, to } => Ok(ResolvedTarget::ramp(
                self.resolve(*from)?,
                self.resolve(*to)?,
            )),
        }
    }

    /// Change the ride's own steps `d` by `delta`, clamped to the 50–200 %
    /// range. The stored start scale is untouched.
    pub fn step(&mut self, delta: i16) -> ScaleStep {
        let before = self.n();
        let target = clamp_scale_n(before.saturating_add(delta));
        self.steps = target - self.start_n;
        let now = self.n();
        ScaleStep {
            percent: self.percent(),
            effective_ftp: self.effective_ftp(),
            changed: now != before,
            at_min: now <= SCALE_MIN_N,
            at_max: now >= SCALE_MAX_N,
        }
    }

    pub fn can_step_up(&self) -> bool {
        self.n() < SCALE_MAX_N
    }

    pub fn can_step_down(&self) -> bool {
        self.n() > SCALE_MIN_N
    }
}

/// What one stepper press changed, for the UI and for the setpoint writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleStep {
    pub percent: u16,
    pub effective_ftp: Watt,
    pub changed: bool,
    pub at_min: bool,
    pub at_max: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watts(v: u16) -> Watt {
        Watt::new(v).unwrap()
    }

    /// Issue 734: a chained desired scale percentage clamps to 50–200.
    #[test]
    fn clamp_percent_bounds_the_scale_to_50_200() {
        assert_eq!(clamp_percent(49), 50);
        assert_eq!(clamp_percent(50), 50);
        assert_eq!(clamp_percent(200), 200);
        assert_eq!(clamp_percent(201), 200);
        assert_eq!(clamp_percent(100), 100);
        assert_eq!(clamp_percent(i16::MIN), 50);
        assert_eq!(clamp_percent(i16::MAX), 200);
    }

    #[test]
    fn worked_example_additive_not_compounding() {
        let base = watts(250);
        let mut scale = FtpScale::starting_at(base, 0);
        assert_eq!(scale.resolve(Target::PercentFtp(80)).unwrap().value(), 200);
        for _ in 0..10 {
            scale.step(1);
        }
        assert_eq!(scale.percent(), 110);
        assert_eq!(scale.effective_ftp_tenths(), 2750);
        assert_eq!(scale.effective_ftp().value(), 275);
        assert_eq!(scale.resolve(Target::PercentFtp(80)).unwrap().value(), 220);
    }

    #[test]
    fn start_scale_is_clamped_and_ride_steps_never_move_it() {
        let base = watts(250);
        let mut scale = FtpScale::starting_at(base, 250);
        assert_eq!(scale.start_percent(), 200);
        assert_eq!(scale.percent(), 200);
        assert!(!scale.can_step_up());
        let step = scale.step(10);
        assert!(!step.changed, "the control refuses the out-of-range step");
        assert_eq!(scale.percent(), 200);
        assert_eq!(scale.steps(), 0);
        scale.step(-50);
        assert_eq!(scale.percent(), 150);
        assert_eq!(scale.start_percent(), 200, "n0 never moves mid-ride");
        assert_eq!(scale.n(), 50);
        assert_eq!(scale.steps(), -50);
    }

    #[test]
    fn bounds_are_fifty_to_two_hundred_percent() {
        let mut scale = FtpScale::starting_at(watts(200), 0);
        for _ in 0..500 {
            scale.step(1);
        }
        assert_eq!(scale.percent(), 200);
        assert!(!scale.can_step_up());
        for _ in 0..500 {
            scale.step(-1);
        }
        assert_eq!(scale.percent(), 50);
        assert!(!scale.can_step_down());
        assert_eq!(scale.effective_ftp().value(), 100);
    }

    #[test]
    fn a_105_percent_start_resolves_to_the_worked_example() {
        let scale = FtpScale::starting_at(watts(250), 5);
        assert_eq!(scale.start_percent(), 105);
        assert_eq!(scale.effective_ftp_tenths(), 2625);
        assert_eq!(scale.resolve(Target::PercentFtp(80)).unwrap().value(), 210);
        let absolute = Target::Absolute(watts(180));
        assert_eq!(scale.resolve(absolute).unwrap().value(), 180);
    }

    #[test]
    fn an_ftp_edit_rebases_the_scale_and_carries_n_over() {
        // §8.9 "Interaction with an FTP change": baseFTP moves to the new
        // value, `n = n0 + d` carries over and the effective FTP is recomputed
        // on the new base. The stored start scale and the ride's own steps are
        // untouched by the edit.
        let mut scale = FtpScale::starting_at(watts(250), 5);
        scale.step(5);
        assert_eq!(scale.n(), 10);
        let edited = scale.with_base(watts(300));
        assert_eq!(edited.base().value(), 300);
        assert_eq!(edited.n(), 10, "n = n0 + d carries over");
        assert_eq!(edited.start_n(), 5, "the stored start scale is untouched");
        assert_eq!(edited.steps(), 5, "the ride's own steps carry over");
        assert_eq!(edited.effective_ftp_tenths(), 3300, "300 W at 110 %");
        assert_eq!(edited.effective_ftp().value(), 330);
        assert_eq!(
            edited.resolve(Target::PercentFtp(80)).unwrap().value(),
            264,
            "80 % of 330 W on the new base"
        );
        assert_eq!(
            edited
                .resolve(Target::Absolute(watts(180)))
                .unwrap()
                .value(),
            180,
            "an absolute target is never scaled"
        );
        assert_eq!(scale.base().value(), 250, "the old scale is untouched");
    }
}
