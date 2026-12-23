//! SIM gears and the learned watts-per-gear model (WKT-26, BE-22; operator
//! decision 2026-12-23).
//!
//! A free ride runs in SIM with **ten gear steps 0..=9**: gear `0` is no
//! resistance at all, gear `9` the highest step. The `RESISTANCE n / 9` stat
//! of the 04 ride screen and the live readout's `gearLevel` (RC-02) carry the
//! value. The adapter maps the step onto the trainer's own control (FTMS
//! Target Resistance Level, written as a single UINT8 in 0.1 units over the
//! range the trainer reports in `0x2AD6`) — an adapter detail, never a domain
//! rule.
//!
//! The domain also owns the pure selection rule of the ERG → SIM switch
//! ([`GearWattModel::gear_for_watt`]): the gear whose **learned** wattage is
//! closest to the current ERG watt target but never above it; unknown
//! watt/gear relation → gear [`GEAR_SWITCH_FALLBACK`] (2).

use crate::error::DomainError;
use crate::workout::Watt;

/// The lowest SIM gear: no resistance.
pub const GEAR_MIN: u8 = 0;
/// The highest SIM gear.
pub const GEAR_MAX: u8 = 9;
/// The gear a free ride starts at: neutral 0.
pub const GEAR_DEFAULT: u8 = GEAR_MIN;
/// The gear used when the watt/gear relation of the trainer is unknown.
pub const GEAR_SWITCH_FALLBACK: u8 = 2;
/// How many gear steps exist (`0..=9`).
pub const GEAR_COUNT: usize = (GEAR_MAX - GEAR_MIN + 1) as usize;
/// How long a gear and mode must stay unchanged before power samples are
/// learned (WKT-26, operator decision 2026-12-23): one settling time after a
/// gear or mode change, in milliseconds.
pub const GEAR_WATT_SETTLE_MS: i64 = 15_000;

/// A SIM gear level, `0..=9` (WKT-26, BE-22; operator decision 2026-12-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GearLevel(u8);

impl GearLevel {
    /// Build a gear level; anything above 9 is refused
    /// ([`crate::DomainError::GearOutOfRange`]).
    pub fn new(level: u8) -> Result<Self, crate::DomainError> {
        if level > GEAR_MAX {
            return Err(crate::DomainError::GearOutOfRange(u16::from(level)));
        }
        Ok(Self(level))
    }

    /// The gear step.
    pub const fn value(self) -> u8 {
        self.0
    }
}

impl Default for GearLevel {
    fn default() -> Self {
        Self(GEAR_DEFAULT)
    }
}

/// The learned watts per gear of **one** trainer (WKT-26, operator decision
/// 2026-12-23): a pure domain model, no I/O, testable without a store.
///
/// Each gear carries at most one learned wattage. The stored value is merged
/// from per-ride means with a damped update ([`Self::learn_ride_mean`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GearWattModel {
    watts: [Option<u16>; GEAR_COUNT],
}

impl GearWattModel {
    /// An empty model: no watt/gear relation learned yet.
    pub const fn new() -> Self {
        Self {
            watts: [None; GEAR_COUNT],
        }
    }

    /// Build a model from learned `(gear, watts)` pairs.
    pub fn from_pairs<I: IntoIterator<Item = (GearLevel, Watt)>>(pairs: I) -> Self {
        let mut model = Self::new();
        for (gear, watts) in pairs {
            model.learn(gear, watts);
        }
        model
    }

    /// The learned wattage of one gear, `None` when that gear was never
    /// learned.
    pub fn watts(&self, gear: GearLevel) -> Option<Watt> {
        self.watts[usize::from(gear.value() - GEAR_MIN)].map(Watt::saturating)
    }

    /// Whether no gear has a learned wattage yet.
    pub fn is_empty(&self) -> bool {
        self.watts.iter().all(Option::is_none)
    }

    /// Remember one wattage for a gear (replaces any previous value).
    pub fn learn(&mut self, gear: GearLevel, watts: Watt) {
        self.watts[usize::from(gear.value() - GEAR_MIN)] = Some(watts.value());
    }

    /// Merge one ride's mean into the model: `new = round(0.8·old + 0.2·mean)`
    /// in whole watts, rounded half-up; the first value is the ride mean
    /// itself. Deterministic and returns the stored value.
    pub fn learn_ride_mean(&mut self, gear: GearLevel, ride_mean: Watt) -> Watt {
        let merged = match self.watts(gear) {
            Some(old) => {
                let total = 4 * u32::from(old.value()) + u32::from(ride_mean.value());
                u16::try_from((total + 2) / 5).unwrap_or(u16::MAX)
            }
            None => ride_mean.value(),
        };
        let watts = Watt::saturating(merged);
        self.learn(gear, watts);
        watts
    }

    /// The learned pairs in ascending gear order.
    pub fn entries(&self) -> impl Iterator<Item = (GearLevel, Watt)> + '_ {
        (GEAR_MIN..=GEAR_MAX).filter_map(|gear| {
            let level = GearLevel::new(gear).ok()?;
            self.watts(level).map(|watts| (level, watts))
        })
    }

    /// Pick the gear for a new SIM entry from the current ERG target `target`
    /// (WKT-26, operator decision 2026-12-23):
    ///
    /// * an empty map (watt/gear relation unknown) answers
    ///   [`GEAR_SWITCH_FALLBACK`] (gear 2);
    /// * otherwise the learned gear with the **greatest** wattage `≤ target`
    ///   wins — closest to the target but never above it; a tie answers the
    ///   lower gear;
    /// * when every learned wattage lies above the target, the lowest gear
    ///   ([`GEAR_MIN`], no resistance) is chosen — the switch to SIM never
    ///   raises the wattage.
    pub fn gear_for_watt(&self, target: Watt) -> GearLevel {
        if self.is_empty() {
            return GearLevel(GEAR_SWITCH_FALLBACK);
        }
        let target_w = target.value();
        let mut best: Option<(u16, GearLevel)> = None;
        for gear in GEAR_MIN..=GEAR_MAX {
            let Ok(level) = GearLevel::new(gear) else {
                continue;
            };
            let Some(watts) = self.watts(level) else {
                continue;
            };
            if watts.value() > target_w {
                continue;
            }
            // Ascending gears with a strict `>` keep the lower gear on a tie.
            if best.is_none_or(|(best_w, _)| watts.value() > best_w) {
                best = Some((watts.value(), level));
            }
        }
        match best {
            Some((_, gear)) => gear,
            None => GearLevel(GEAR_MIN),
        }
    }
}

/// Validate the `0..=9` bounds of a raw gear value into the domain type.
pub fn gear_level(value: u8) -> Result<GearLevel, DomainError> {
    GearLevel::new(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gear(value: u8) -> GearLevel {
        GearLevel::new(value).unwrap()
    }

    fn watt(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    #[test]
    fn the_bounds_are_inclusive_and_bound_the_default() {
        assert_eq!(GearLevel::default().value(), 0);
        assert_eq!(GEAR_MIN, 0);
        assert_eq!(GEAR_MAX, 9);
        assert_eq!(GEAR_DEFAULT, 0);
        assert_eq!(GEAR_SWITCH_FALLBACK, 2);
        assert_eq!(GEAR_COUNT, 10);
        assert_eq!(GearLevel::new(0).unwrap().value(), 0);
        assert_eq!(GearLevel::new(9).unwrap().value(), 9);
        assert_eq!(GearLevel::new(5).unwrap().value(), 5);
        assert_eq!(gear_level(4).unwrap().value(), 4);
    }

    #[test]
    fn anything_above_gear_nine_is_refused() {
        assert_eq!(
            GearLevel::new(10),
            Err(crate::DomainError::GearOutOfRange(10))
        );
        assert_eq!(
            GearLevel::new(u8::MAX),
            Err(crate::DomainError::GearOutOfRange(255))
        );
    }

    #[test]
    fn an_empty_map_answers_the_fallback_gear_two() {
        let model = GearWattModel::new();
        assert!(model.is_empty());
        assert_eq!(model.gear_for_watt(watt(250)), gear(2));
        assert_eq!(model.gear_for_watt(Watt::ZERO), gear(2));
    }

    #[test]
    fn an_exact_hit_picks_that_gear() {
        let model = GearWattModel::from_pairs([(gear(3), watt(180)), (gear(4), watt(250))]);
        assert_eq!(model.gear_for_watt(watt(250)), gear(4));
        assert_eq!(model.gear_for_watt(watt(180)), gear(3));
    }

    #[test]
    fn the_closest_learned_watt_below_the_target_wins() {
        let model = GearWattModel::from_pairs([(gear(1), watt(100)), (gear(3), watt(180))]);
        assert_eq!(model.gear_for_watt(watt(240)), gear(3));
        assert_eq!(model.gear_for_watt(watt(181)), gear(3));
        assert_eq!(model.gear_for_watt(watt(179)), gear(1));
    }

    #[test]
    fn a_closest_gear_above_the_target_is_never_chosen() {
        // 3 is the nearest to 200 W, but it learns 250 W (> 200): gear 2 is
        // chosen instead — the switch never raises the wattage.
        let model = GearWattModel::from_pairs([(gear(2), watt(150)), (gear(3), watt(250))]);
        assert_eq!(model.gear_for_watt(watt(200)), gear(2));
    }

    #[test]
    fn all_learned_values_above_the_target_pick_gear_zero() {
        let model = GearWattModel::from_pairs([(gear(2), watt(150)), (gear(3), watt(250))]);
        assert_eq!(model.gear_for_watt(watt(100)), gear(0));
        assert_eq!(model.gear_for_watt(Watt::ZERO), gear(0));
    }

    #[test]
    fn a_tie_picks_the_lower_gear() {
        let model = GearWattModel::from_pairs([(gear(3), watt(200)), (gear(5), watt(200))]);
        assert_eq!(model.gear_for_watt(watt(200)), gear(3));
    }

    #[test]
    fn learning_merges_a_ride_mean_with_the_damped_formula() {
        let mut model = GearWattModel::new();
        assert_eq!(model.learn_ride_mean(gear(3), watt(200)), watt(200));
        // round(0.8·200 + 0.2·250) = round(210) = 210
        assert_eq!(model.learn_ride_mean(gear(3), watt(250)), watt(210));
        // round(0.8·210 + 0.2·100) = round(188) = 188
        assert_eq!(model.learn_ride_mean(gear(3), watt(100)), watt(188));
        assert_eq!(model.watts(gear(3)), Some(watt(188)));
        // 4·188 + 192 = 944 → round(188.8) = 189.
        assert_eq!(model.learn_ride_mean(gear(3), watt(192)), watt(189));
    }

    #[test]
    fn entries_walk_every_learned_gear_in_order() {
        let model = GearWattModel::from_pairs([(gear(5), watt(300)), (gear(1), watt(90))]);
        let entries: Vec<(u8, u16)> = model
            .entries()
            .map(|(gear, watts)| (gear.value(), watts.value()))
            .collect();
        assert_eq!(entries, vec![(1, 90), (5, 300)]);
        assert_eq!(GearWattModel::new().entries().count(), 0);
    }

    #[test]
    fn full_range_learns_and_selects_deterministically() {
        let mut model = GearWattModel::new();
        for g in 0..=9u8 {
            model.learn(gear(g), watt(50 * u16::from(g)));
        }
        for g in 0..=9u8 {
            assert_eq!(model.gear_for_watt(watt(50 * u16::from(g))), gear(g));
        }
        // 149 W is closest to gear 2 (100 W) below it; gear 3 learns 150.
        assert_eq!(model.gear_for_watt(watt(149)), gear(2));
        assert_eq!(model.gear_for_watt(watt(49)), gear(0));
    }
}
