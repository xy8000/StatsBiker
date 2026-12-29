//! The short-ride end decision (SYNC-18, operator decision 2026-12-29).
//!
//! A ride ended explicitly while its **wall clock from the start to the tap,
//! pauses included** is strictly under five minutes asks the athlete
//! `Discard` or `Save` first; `Discard` drops the ride with no trace and
//! `Save` finalises it exactly once. A ride of five minutes or more finishes
//! straight away as it always has, and so do the plan's own end (WKT-22), the
//! guarded mid-workout leave (PLT-16) and crash recovery (DATA-01): those
//! paths never ask and never discard.
//!
//! The threshold is one fixed constant: no setting, no stored value. The rule
//! measures wall-clock time (the epoch difference), never the ride clock that
//! pauses freeze (LIVE-12): a ride paused for four minutes is still a ride of
//! four and a half minutes of wall clock.

/// The wall-clock limit under which an explicit `End workout` asks `Discard`
/// or `Save` first (SYNC-18): five minutes, pauses included.
pub const SHORT_RIDE_LIMIT_MS: u64 = 300_000;

/// What an explicit `End workout` requires for a running ride (SYNC-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndRequirement {
    /// The ride is strictly under five minutes: the core asks `Discard` or
    /// `Save` before anything is finalised.
    DecisionRequired,
    /// The ride reached five minutes: it finishes straight away.
    Finish,
}

impl EndRequirement {
    /// True when the athlete must choose `discard` or `save` first.
    pub fn requires_decision(self) -> bool {
        self == EndRequirement::DecisionRequired
    }
}

/// The wall-clock duration of a ride in milliseconds: the end instant minus
/// the start instant, pauses included. A clock that reads before the start
/// (it jumped back) counts as zero milliseconds.
pub fn wall_clock_ms(started_at_epoch_ms: u64, ended_at_epoch_ms: u64) -> u64 {
    ended_at_epoch_ms.saturating_sub(started_at_epoch_ms)
}

/// The requirement of an explicit `End workout` for a ride whose wall-clock
/// duration from the start to the tap (pauses included) is `wall_clock_ms`
/// (SYNC-18): **strictly under** five minutes asks for the decision, exactly
/// five minutes or more finishes.
pub fn end_requirement(wall_clock_ms: u64) -> EndRequirement {
    if wall_clock_ms < SHORT_RIDE_LIMIT_MS {
        EndRequirement::DecisionRequired
    } else {
        EndRequirement::Finish
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync18_the_threshold_is_a_fixed_five_minute_constant() {
        assert_eq!(SHORT_RIDE_LIMIT_MS, 300_000);
        assert_eq!(SHORT_RIDE_LIMIT_MS, 5 * 60 * 1_000);
    }

    #[test]
    fn sync18_a_ride_under_five_minutes_requires_the_discard_or_save_decision() {
        for elapsed in [0, 1, 1_000, 120_000, SHORT_RIDE_LIMIT_MS - 1] {
            assert_eq!(
                end_requirement(elapsed),
                EndRequirement::DecisionRequired,
                "{elapsed} ms is under five minutes"
            );
            assert!(end_requirement(elapsed).requires_decision());
        }
    }

    #[test]
    fn sync18_exactly_five_minutes_and_more_finish_straight_away() {
        for elapsed in [SHORT_RIDE_LIMIT_MS, SHORT_RIDE_LIMIT_MS + 1, 3_600_000] {
            assert_eq!(
                end_requirement(elapsed),
                EndRequirement::Finish,
                "{elapsed} ms is five minutes or more"
            );
            assert!(!end_requirement(elapsed).requires_decision());
        }
    }

    #[test]
    fn sync18_the_boundary_is_4_59_999_against_5_00_000() {
        assert_eq!(end_requirement(299_999), EndRequirement::DecisionRequired);
        assert_eq!(end_requirement(300_000), EndRequirement::Finish);
    }

    #[test]
    fn sync18_the_wall_clock_runs_from_the_start_instant_pauses_included() {
        let start = 1_797_444_000_000;
        assert_eq!(wall_clock_ms(start, start), 0);
        assert_eq!(wall_clock_ms(start, start + 299_999), 299_999);
        assert_eq!(wall_clock_ms(start, start + 300_000), 300_000);
        // The epoch difference is the wall clock: a pause frozen on the ride
        // clock (LIVE-12) still counts in this duration.
        assert_eq!(
            end_requirement(wall_clock_ms(start, start + 299_999)),
            EndRequirement::DecisionRequired
        );
        assert_eq!(
            end_requirement(wall_clock_ms(start, start + 300_000)),
            EndRequirement::Finish
        );
        // A clock that reads before the start is zero, not a negative duration.
        assert_eq!(wall_clock_ms(start, start - 1), 0);
        assert_eq!(
            end_requirement(wall_clock_ms(start, start - 1)),
            EndRequirement::DecisionRequired
        );
    }
}
