//! The pause rule (LIVE-12, WKT-12, ACT-02) as a domain policy.
//!
//! The operator's rule, stated once, in one place:
//!
//! * pause steps the ERG target down to **20 % of the current target**, hard,
//!   with **no floor** and no warm-up exception — a 60 W target becomes 12 W;
//! * pause **freezes the workout clock** and every remaining time, and
//!   **suppresses prompts** while it lasts;
//! * resume restores **the full target immediately**, with no ramp, and runs a
//!   **5 s lead-in** that no tap can cancel.
//!
//! The clock itself is not here: freezing it is the use case's job, because a
//! clock is state of the ride, and reading one is I/O. What the domain owns is
//! the *rule* and the state it implies, which is why this module is pure.

use std::time::Duration;

use crate::error::DomainError;
use crate::ride::Millis;
use crate::workout::Watt;

/// 20 % — hard, no floor (LIVE-12).
pub const PAUSE_STEP_DOWN_PERCENT: u32 = 20;

/// 5 s lead-in on resume; the countdown runs through and nothing cancels it.
pub const RESUME_LEAD_IN: Duration = Duration::from_secs(5);

/// `20 %` of `target`, truncated. Truncation is deliberate: the resumed target
/// is the full value again, so only the paused value can be slightly low, and
/// never above the operator's 20 %.
pub fn stepped_down(target: Watt) -> Watt {
    let watts = u32::from(target.value()) * PAUSE_STEP_DOWN_PERCENT / 100;
    Watt::saturating(u16::try_from(watts).unwrap_or(u16::MAX))
}

/// What the use case must do to the trainer as a result of a transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paused {
    /// The value written to the trainer while paused.
    pub applied: Watt,
    /// The value resume must restore (held here so a mid-pause plan change
    /// cannot silently retarget the resumption).
    pub resume_target: Watt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resume {
    /// The full target, written immediately.
    pub target: Watt,
    /// The lead-in ends here; prompts stay suppressed until it does.
    pub lead_in_ends: Millis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseEvent {
    /// The lead-in ran out: prompts may resume and the target is now "held".
    LeadInComplete,
}

#[derive(Debug, Clone, Default)]
pub struct Pause {
    paused: Option<Paused>,
    lead_in_ends: Option<Millis>,
}

impl Pause {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }

    pub fn in_lead_in(&self) -> bool {
        self.lead_in_ends.is_some()
    }

    /// Prompts (interval signals, notice tones) are suppressed while paused and
    /// through the lead-in, so the athlete is not beeped at a 12 W resistance.
    pub fn suppresses_prompts(&self) -> bool {
        self.is_paused() || self.in_lead_in()
    }

    pub fn resume_target(&self) -> Option<Watt> {
        self.paused.map(|p| p.resume_target)
    }

    /// Milliseconds left in the 5 s resume lead-in at `mono_now` on the
    /// monotonic clock — the live read model's `leadInRemainingMs` (LIVE-12).
    /// 0 when no lead-in runs, and 0 once the lead-in has reached its end even
    /// before the next [`Pause::tick`] clears it: the countdown runs to zero
    /// and never goes negative.
    pub fn lead_in_remaining(&self, mono_now: Millis) -> i64 {
        match self.lead_in_ends {
            Some(end) => end.as_millis().saturating_sub(mono_now.as_millis()).max(0),
            None => 0,
        }
    }

    /// Update the target resume will restore while paused (WKT-16, operator
    /// rule 2026-12-27): a confirmed FTP change re-prices the running target
    /// mid-pause; the trainer keeps its 20 % hold and resume writes the new
    /// full target. Not paused = no-op.
    pub fn reprice_resume_target(&mut self, target: Watt) {
        if let Some(p) = self.paused.as_mut() {
            p.resume_target = target;
        }
    }

    /// Pausing twice is a no-op, not an error: the athlete may tap twice.
    pub fn on_pause(&mut self, current_target: Watt) -> Paused {
        if let Some(p) = self.paused {
            return p;
        }
        self.lead_in_ends = None;
        let p = Paused {
            applied: stepped_down(current_target),
            resume_target: current_target,
        };
        self.paused = Some(p);
        p
    }

    /// Resuming a ride that is not paused is refused: the caller has a bug.
    ///
    /// `mono_now` is the monotonic clock reading at `Continue`, never ride
    /// time: the lead-in is not workout time (LIVE-12, 2026-12-13), so ride
    /// time stays frozen while it runs.
    pub fn on_resume(&mut self, mono_now: Millis) -> Result<Resume, DomainError> {
        let p = self.paused.ok_or(DomainError::NoActiveTarget)?;
        self.paused = None;
        let lead_in_ends = mono_now.saturating_add(RESUME_LEAD_IN.as_millis() as i64);
        self.lead_in_ends = Some(lead_in_ends);
        Ok(Resume {
            target: p.resume_target,
            lead_in_ends,
        })
    }

    /// Advance the lead-in against the monotonic clock reading, never ride
    /// time. Idempotent once complete.
    pub fn tick(&mut self, mono_now: Millis) -> Option<PauseEvent> {
        match self.lead_in_ends {
            Some(end) if mono_now >= end => {
                self.lead_in_ends = None;
                Some(PauseEvent::LeadInComplete)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watts(v: u16) -> Watt {
        Watt::new(v).unwrap()
    }

    #[test]
    fn twenty_percent_is_hard_and_has_no_floor() {
        assert_eq!(stepped_down(watts(60)).value(), 12);
        assert_eq!(stepped_down(watts(200)).value(), 40);
        assert_eq!(stepped_down(watts(5)).value(), 1);
        assert_eq!(stepped_down(Watt::ZERO).value(), 0);
    }

    #[test]
    fn pause_suppresses_prompts_until_the_lead_in_ends() {
        let mut pause = Pause::new();
        let p = pause.on_pause(watts(200));
        assert_eq!(p.applied.value(), 40);
        assert!(pause.suppresses_prompts());

        let resume = pause.on_resume(Millis::from_millis(10_000)).unwrap();
        assert_eq!(resume.target.value(), 200, "the full target, immediately");
        assert_eq!(resume.lead_in_ends.as_millis(), 15_000, "5 s lead-in");
        assert!(pause.suppresses_prompts());

        assert!(pause.tick(Millis::from_millis(14_000)).is_none());
        assert_eq!(
            pause.tick(Millis::from_millis(15_000)),
            Some(PauseEvent::LeadInComplete)
        );
        assert!(!pause.suppresses_prompts());
    }

    #[test]
    fn the_lead_in_remaining_counts_down_to_zero_and_stays_there() {
        let mut pause = Pause::new();
        assert_eq!(pause.lead_in_remaining(Millis::from_millis(1_000)), 0);

        pause.on_pause(watts(200));
        assert_eq!(pause.lead_in_remaining(Millis::from_millis(1_000)), 0);

        pause.on_resume(Millis::from_millis(10_000)).unwrap();
        assert_eq!(
            pause.lead_in_remaining(Millis::from_millis(10_000)),
            5_000,
            "5 s lead-in at Continue"
        );
        assert_eq!(pause.lead_in_remaining(Millis::from_millis(12_500)), 2_500);
        assert_eq!(
            pause.lead_in_remaining(Millis::from_millis(15_000)),
            0,
            "zero at the end, before the tick clears it"
        );
        assert_eq!(
            pause.lead_in_remaining(Millis::from_millis(20_000)),
            0,
            "never negative while the clear is overdue"
        );

        pause.tick(Millis::from_millis(15_000));
        assert_eq!(pause.lead_in_remaining(Millis::from_millis(16_000)), 0);
    }

    #[test]
    fn a_second_pause_does_not_move_the_target() {
        let mut pause = Pause::new();
        pause.on_pause(watts(200));
        let second = pause.on_pause(watts(120));
        assert_eq!(
            second.resume_target.value(),
            200,
            "double-tap must not halve twice"
        );
    }

    #[test]
    fn resume_without_pause_is_a_bug() {
        assert!(Pause::new().on_resume(Millis::ZERO).is_err());
    }

    #[test]
    fn a_reprice_while_paused_moves_the_resume_target_only() {
        let mut pause = Pause::new();
        // Not paused: the reprice is a no-op.
        pause.reprice_resume_target(watts(150));
        assert_eq!(pause.resume_target(), None);

        let paused = pause.on_pause(watts(200));
        assert_eq!(paused.applied.value(), 40, "20 % hold stays on the trainer");
        pause.reprice_resume_target(watts(250));
        assert_eq!(
            pause.resume_target().map(|t| t.value()),
            Some(250),
            "operator rule 2026-12-27: the repriced target is what resume restores"
        );
        let resume = pause.on_resume(Millis::from_millis(1_000)).unwrap();
        assert_eq!(resume.target.value(), 250);
    }
}
