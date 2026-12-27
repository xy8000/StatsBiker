//! SIM-mode ride rules (WKT-26, WKT-18, §8.8): the remembered SIM gear, the
//! gear a ride enters SIM with, the target that selection reads and the
//! per-ride watt learning of the trainer's gears.
//!
//! The gear steps `0..=9` and the learned watts-per-gear model with its
//! selection and damped merge live in [`crate::gear`]; this module owns the
//! ride-level state that uses them: whether a gear is a remembered choice or
//! only the baseline in force, which target the selection is measured
//! against, and the settling window that feeds the model.

use crate::gear::{
    GEAR_COUNT, GEAR_MAX, GEAR_MIN, GEAR_WATT_SETTLE_MS, GearLevel, GearWattModel,
};
use crate::workout::Watt;

/// The SIM gear in force on a ride and whether it is a remembered choice
/// (WKT-26 rule 1, operator decision 2026-12-23).
///
/// SIM → ERG → SIM restores the gear the athlete last chose with the stepper —
/// or the switch rule chose — and writes it again. The start baseline gear 0
/// is **not** a choice: the first return to SIM never falls back to it but
/// determines the gear against the current target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SimGear {
    level: Option<GearLevel>,
    chosen: bool,
}

impl SimGear {
    /// A gear in force that is not a remembered choice: the neutral start
    /// baseline 0 of a fresh free ride or of a ride resumed in SIM, or the
    /// start gear a planned ride started in SIM determined against its first
    /// block's target.
    pub fn in_force(level: GearLevel) -> Self {
        Self {
            level: Some(level),
            chosen: false,
        }
    }

    /// The neutral start baseline gear 0 — in force for the screen, not a
    /// choice.
    pub fn baseline() -> Self {
        Self::in_force(GearLevel::default())
    }

    /// The gear in force, `None` when no gear exists yet.
    pub fn level(&self) -> Option<GearLevel> {
        self.level
    }

    /// Whether the gear in force was chosen by the athlete or by a switch
    /// rule (as opposed to the start baseline).
    pub fn is_chosen(&self) -> bool {
        self.chosen
    }

    /// The remembered choice, `None` while the gear in force is only the
    /// baseline.
    pub fn remembered(&self) -> Option<GearLevel> {
        if self.chosen { self.level } else { None }
    }

    /// Remember a gear as the choice of this ride: the athlete's `set_gear`
    /// press, or a switch that determined the gear.
    pub fn choose(&mut self, level: GearLevel) {
        self.level = Some(level);
        self.chosen = true;
    }

    /// The gear a SIM entry takes (WKT-26 rules 1–3): the remembered choice
    /// when there is one, otherwise the learned gear of `model` for `target`
    /// ([`GearWattModel::gear_for_watt`]).
    pub fn selection(&self, model: &GearWattModel, target: Watt) -> GearLevel {
        self.remembered()
            .unwrap_or_else(|| model.gear_for_watt(target))
    }

    /// Enter SIM: determine the gear against `target`, remember it as this
    /// ride's choice and answer it. The switch that determined the gear
    /// counts as the SIM choice from now on.
    pub fn enter_sim(&mut self, model: &GearWattModel, target: Watt) -> GearLevel {
        let gear = self.selection(model, target);
        self.choose(gear);
        gear
    }
}

/// The watt target a SIM entry selects its gear against (WKT-26 rule 2): the
/// target the ride carries at that moment — the free ride's manual watt target
/// or the planned ride's momentary plan target — and the effective FTP when it
/// carries none (a recovered ride with no plan in memory).
pub fn sim_entry_target(current: Option<Watt>, effective_ftp: Watt) -> Watt {
    current.unwrap_or(effective_ftp)
}

/// The per-ride SIM gear-watt learning state (WKT-26 rule 4, operator decision
/// 2026-12-23): one settling window of [`GEAR_WATT_SETTLE_MS`] after a start,
/// gear or mode change before power samples count, then a per-gear power sum
/// and count. Each gear is merged into the trainer's model at most once per
/// ride — when a gear is left, when SIM is left and at finish.
#[derive(Debug, Clone, Default)]
pub struct GearLearn {
    /// Ride time the current gear/mode has been stable since; `None` until a
    /// reset (start, gear change, mode switch).
    settled_from_ms: Option<i64>,
    sum_watts: [u64; GEAR_COUNT],
    count: [u64; GEAR_COUNT],
    flushed: [bool; GEAR_COUNT],
}

impl GearLearn {
    /// A learning ledger with no settling window and no samples.
    pub fn new() -> Self {
        Self::default()
    }

    /// Restart the settling window at `at_ms` (ride start, gear or mode
    /// change).
    pub fn reset_window(&mut self, at_ms: i64) {
        self.settled_from_ms = Some(at_ms);
    }

    /// Whether this gear was already merged into the trainer's model during
    /// this ride.
    pub fn is_flushed(&self, gear: GearLevel) -> bool {
        self.flushed[usize::from(gear.value())]
    }

    /// Offer one power sample of `gear` at ride time `at_ms`: it counts only
    /// after the settling window, anchored on the first offered sample when no
    /// window was reset. Answers whether the sample counted.
    pub fn observe(&mut self, gear: GearLevel, at_ms: i64, watts: Watt) -> bool {
        let index = usize::from(gear.value());
        if self.flushed[index] {
            return false;
        }
        let settled = match self.settled_from_ms {
            Some(settled) => settled,
            None => {
                self.settled_from_ms = Some(at_ms);
                at_ms
            }
        };
        if at_ms.saturating_sub(settled) < GEAR_WATT_SETTLE_MS {
            return false;
        }
        self.sum_watts[index] += u64::from(watts.value());
        self.count[index] += 1;
        true
    }

    /// Take the ride mean of one gear (rounded half-up, at least 1 W) and
    /// clear its accumulator; `None` when no sample counted.
    pub fn take_mean(&mut self, gear: GearLevel) -> Option<Watt> {
        let index = usize::from(gear.value());
        let count = std::mem::take(&mut self.count[index]);
        let sum = std::mem::take(&mut self.sum_watts[index]);
        if count == 0 {
            return None;
        }
        let mean = ((sum + count / 2) / count).max(1);
        Some(Watt::saturating(u16::try_from(mean).unwrap_or(u16::MAX)))
    }

    /// Merge one gear's ride mean into the trainer's model with the damped
    /// rule ([`GearWattModel::learn_ride_mean`]) — at most once per gear and
    /// ride. Answers whether the model changed.
    pub fn flush(&mut self, gear: GearLevel, model: &mut GearWattModel) -> bool {
        let index = usize::from(gear.value());
        if self.flushed[index] {
            return false;
        }
        match self.take_mean(gear) {
            Some(mean) => {
                model.learn_ride_mean(gear, mean);
                self.flushed[index] = true;
                true
            }
            None => false,
        }
    }

    /// Leaving SIM or finishing the ride: merge every pending gear. Answers
    /// whether the model changed.
    pub fn flush_all(&mut self, model: &mut GearWattModel) -> bool {
        let mut changed = false;
        for value in GEAR_MIN..=GEAR_MAX {
            let Ok(gear) = GearLevel::new(value) else {
                continue;
            };
            changed |= self.flush(gear, model);
        }
        changed
    }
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
    fn gear_selection_picks_the_highest_learned_wattage_not_above_the_target() {
        let model = GearWattModel::from_pairs([
            (gear(1), watt(100)),
            (gear(3), watt(180)),
            (gear(5), watt(260)),
        ]);
        let state = SimGear::baseline();
        // 240 W: gear 3 (180 W) is the highest learned value at or below it;
        // gear 5 learns 260 W — above the target, never chosen.
        assert_eq!(state.selection(&model, watt(240)), gear(3));
        // 250 W is still below gear 5's 260 W: 3 stays the choice, the switch
        // never raises the wattage.
        assert_eq!(state.selection(&model, watt(250)), gear(3));
        // An exact hit picks that gear.
        assert_eq!(state.selection(&model, watt(260)), gear(5));
        assert_eq!(state.selection(&model, watt(180)), gear(3));
    }

    #[test]
    fn a_tie_picks_the_lower_gear() {
        let model = GearWattModel::from_pairs([(gear(3), watt(200)), (gear(5), watt(200))]);
        assert_eq!(SimGear::baseline().selection(&model, watt(200)), gear(3));
    }

    #[test]
    fn all_learned_above_the_target_picks_gear_zero() {
        let model = GearWattModel::from_pairs([(gear(2), watt(150)), (gear(3), watt(250))]);
        let state = SimGear::baseline();
        assert_eq!(state.selection(&model, watt(100)), gear(0));
        assert_eq!(state.selection(&model, Watt::ZERO), gear(0));
    }

    #[test]
    fn an_unknown_gear_map_picks_gear_two() {
        let model = GearWattModel::new();
        assert_eq!(SimGear::baseline().selection(&model, watt(250)), gear(2));
    }

    #[test]
    fn a_remembered_gear_is_restored_across_erg_and_back() {
        let model = GearWattModel::from_pairs([(gear(3), watt(180)), (gear(5), watt(260))]);
        let mut state = SimGear::baseline();
        // The athlete set gear 4 with the stepper in SIM.
        state.choose(gear(4));
        assert_eq!(state.level(), Some(gear(4)));
        assert!(state.is_chosen());
        assert_eq!(state.remembered(), Some(gear(4)));

        // SIM → ERG keeps the remembered gear; ERG → SIM restores it and
        // writes it again, even though the target would select gear 5 now.
        assert_eq!(state.selection(&model, watt(260)), gear(4));
        assert_eq!(state.enter_sim(&model, watt(260)), gear(4));
        assert_eq!(state.level(), Some(gear(4)));
        assert!(state.is_chosen());

        // The same on a second round trip: the gear stays the remembered one.
        assert_eq!(state.enter_sim(&model, watt(100)), gear(4));
        assert_eq!(state.selection(&model, watt(100)), gear(4));
    }

    #[test]
    fn the_start_baseline_zero_is_not_a_remembered_choice() {
        let model = GearWattModel::from_pairs([(gear(3), watt(180)), (gear(5), watt(260))]);
        let mut state = SimGear::baseline();
        // The baseline shows gear 0, but it is no choice.
        assert_eq!(state.level(), Some(gear(0)));
        assert!(!state.is_chosen());
        assert_eq!(state.remembered(), None);
        // The first return to SIM therefore selects against the target — it
        // never falls back to gear 0 — and that gear becomes the choice.
        assert_eq!(state.enter_sim(&model, watt(240)), gear(3));
        assert!(state.is_chosen());
        assert_eq!(state.remembered(), Some(gear(3)));
        // A gear determined at start (a planned ride started in SIM) is in
        // force the same way: shown, but not a remembered choice.
        let started = SimGear::in_force(gear(5));
        assert_eq!(started.level(), Some(gear(5)));
        assert!(!started.is_chosen());
        assert_eq!(started.remembered(), None);
        let empty = GearWattModel::new();
        assert_eq!(started.selection(&empty, watt(240)), gear(2));
    }

    #[test]
    fn the_learning_merge_is_damped_80_20() {
        let mut model = GearWattModel::new();
        let mut first = GearLearn::new();
        first.reset_window(0);
        assert!(first.observe(gear(3), 15_000, watt(200)));
        // The first ride mean becomes the learned value as it is.
        assert!(first.flush(gear(3), &mut model));
        assert_eq!(model.watts(gear(3)), Some(watt(200)));

        // round(0.8·200 + 0.2·250) = round(210) = 210
        let mut second = GearLearn::new();
        second.reset_window(0);
        assert!(second.observe(gear(3), 15_000, watt(250)));
        assert!(second.flush(gear(3), &mut model));
        assert_eq!(model.watts(gear(3)), Some(watt(210)));

        // round(0.8·210 + 0.2·100) = round(188) = 188
        let mut third = GearLearn::new();
        third.reset_window(0);
        assert!(third.observe(gear(3), 15_000, watt(100)));
        assert!(third.flush(gear(3), &mut model));
        assert_eq!(model.watts(gear(3)), Some(watt(188)));
    }

    #[test]
    fn the_learned_map_is_flushed_when_sim_is_left_and_at_finish() {
        let mut model = GearWattModel::new();
        let mut learn = GearLearn::new();
        learn.reset_window(0);
        // Inside the 15 s settling window nothing counts.
        assert!(!learn.observe(gear(3), 14_999, watt(300)));
        assert!(learn.observe(gear(3), 15_000, watt(200)));
        assert!(learn.observe(gear(3), 16_000, watt(220)));
        // Leaving SIM merges the pending gear: mean (200 + 220) / 2 = 210.
        assert!(learn.flush_all(&mut model));
        assert_eq!(model.watts(gear(3)), Some(watt(210)));
        assert!(learn.is_flushed(gear(3)));
        // Each gear is merged at most once per ride.
        assert!(!learn.flush_all(&mut model));
        assert_eq!(model.watts(gear(3)), Some(watt(210)));
        assert!(!learn.flush(gear(3), &mut model));

        // Gear 3 is merged for this ride: a later sample of it never counts
        // again, so the second SIM phase's mean cannot dilute the value.
        learn.reset_window(30_000);
        assert!(!learn.observe(gear(3), 45_000, watt(400)));

        // A gear change flushes the gear being left: gear 4 was ridden after
        // the new settling window.
        assert!(learn.observe(gear(4), 45_000, watt(400)));
        assert!(learn.flush(gear(4), &mut model));
        assert_eq!(model.watts(gear(4)), Some(watt(400)));
        assert!(learn.is_flushed(gear(4)));

        // Finish flushes what the last SIM phase learned: gear 5 was not yet
        // merged and is merged now, while gear 3 keeps the 210 W of the
        // earlier flush.
        assert!(learn.observe(gear(5), 46_000, watt(280)));
        assert!(learn.flush_all(&mut model));
        assert_eq!(model.watts(gear(3)), Some(watt(210)));
        assert_eq!(model.watts(gear(5)), Some(watt(280)));
        // Nothing pending after the finish: another flush changes nothing.
        assert!(!learn.flush_all(&mut model));
    }

    #[test]
    fn a_settling_window_of_fifteen_seconds_guards_the_learning() {
        // A ledger whose window was never reset anchors it on the first
        // sample offered, which therefore never counts itself.
        let mut learn = GearLearn::new();
        assert!(!learn.observe(gear(2), 1_000, watt(150)));
        assert!(!learn.observe(gear(2), 15_999, watt(150)));
        assert!(learn.observe(gear(2), 16_000, watt(151)));
        // The mean is rounded half-up and never below 1 W.
        assert_eq!(learn.take_mean(gear(2)), Some(watt(151)));
        // A gear with no counted sample has no mean.
        assert_eq!(learn.take_mean(gear(2)), None);
        assert_eq!(learn.take_mean(gear(4)), None);
        assert!(!learn.flush(gear(4), &mut GearWattModel::new()));
    }

    #[test]
    fn the_sim_entry_target_is_the_rides_target_or_the_effective_ftp() {
        assert_eq!(sim_entry_target(Some(watt(240)), watt(250)), watt(240));
        assert_eq!(sim_entry_target(None, watt(250)), watt(250));
    }

    #[test]
    fn gear_outside_0_to_9_is_refused() {
        assert_eq!(GearLevel::new(0).unwrap().value(), GEAR_MIN);
        assert_eq!(GearLevel::new(9).unwrap().value(), GEAR_MAX);
        assert_eq!(
            GearLevel::new(10),
            Err(crate::DomainError::GearOutOfRange(10))
        );
        assert_eq!(
            GearLevel::new(u8::MAX),
            Err(crate::DomainError::GearOutOfRange(255))
        );
        // Every gear `0..=9` exists, none above.
        assert_eq!(GEAR_COUNT, 10);
        assert_eq!(GEAR_WATT_SETTLE_MS, 15_000);
    }
}
