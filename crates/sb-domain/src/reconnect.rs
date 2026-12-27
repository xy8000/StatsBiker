//! Automatic reconnect with exponential backoff (DEV-07, BE-18).
//!
//! The policy is pure and lives in the domain, next to the setpoint ladder:
//!
//! * after a link is lost the app retries the connection 1, 2, 4 and 8 s
//!   after the previous attempt, then every further attempt at the **15 s
//!   cap**;
//! * a successful reconnect resets the ladder;
//! * every attempt is recorded with its ride-relative timestamp, attempt
//!   number, backoff delay, outcome, whether control was re-acquired and the
//!   target that was re-applied — the connection log of BE-20 reads the same
//!   list, so there is no second source of truth.
//!
//! The ladder never touches a port: the use case asks it when the next attempt
//! is due and reports back whether the attempt failed or succeeded.

use crate::device::DeviceId;
use crate::ride::Millis;
use crate::workout::Watt;

/// The delay before attempt 1 after a link is lost (DEV-07): 1 s.
pub const RECONNECT_INITIAL_BACKOFF_MS: i64 = 1_000;

/// The cap every attempt after the 1, 2, 4, 8 s steps uses: 15 s.
pub const RECONNECT_BACKOFF_CAP_MS: i64 = 15_000;

/// Delay before reconnect attempt `attempt` (1-based, DEV-07): 1 → 1 s,
/// 2 → 2 s, 3 → 4 s, 4 → 8 s, and 5 and every further attempt → 15 s.
pub fn reconnect_delay_ms(attempt: u32) -> i64 {
    if attempt == 0 {
        return 0;
    }
    if attempt >= 5 {
        return RECONNECT_BACKOFF_CAP_MS;
    }
    RECONNECT_INITIAL_BACKOFF_MS << (attempt - 1)
}

/// The backoff ladder of one lost device (DEV-07). It is started when the
/// link is reported lost, schedules each retry, and stops on success.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReconnectLadder {
    active: bool,
    /// Attempts made since the link was lost (all failed so far).
    attempts_made: u32,
    /// Ride time at which the next attempt is due.
    next_at: Option<Millis>,
    /// An attempt was handed to the device lane and its completion has not
    /// been recorded yet: the ladder does not schedule a second job meanwhile.
    in_flight: bool,
}

impl ReconnectLadder {
    pub fn new() -> Self {
        Self::default()
    }

    /// True while the device is reconnecting and further attempts are planned.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// How many attempts failed since the link was lost.
    pub fn attempts_made(&self) -> u32 {
        self.attempts_made
    }

    /// The 1-based number of the next attempt while the ladder is active.
    pub fn next_attempt(&self) -> Option<u32> {
        self.active.then_some(self.attempts_made + 1)
    }

    /// Ride time the next attempt is due, if one is scheduled.
    pub fn due_at(&self) -> Option<Millis> {
        self.next_at
    }

    /// Whether an attempt is due at `now`.
    pub fn is_due(&self, now: Millis) -> bool {
        self.next_at.is_some_and(|due| now >= due)
    }

    /// Whether an attempt is in flight (scheduled to the device lane and not
    /// completed yet): no second job may be created for the ladder.
    pub fn is_in_flight(&self) -> bool {
        self.in_flight
    }

    /// The link was lost at `at`: start the ladder. The first attempt is due
    /// 1 s later. Returns the due time.
    pub fn start(&mut self, at: Millis) -> Millis {
        self.active = true;
        self.attempts_made = 0;
        self.in_flight = false;
        let due = at.saturating_add(reconnect_delay_ms(1));
        self.next_at = Some(due);
        due
    }

    /// Reserve the attempt due at `now` for the device lane: marks it in
    /// flight and returns its 1-based attempt number. `None` when the ladder
    /// is not active, an attempt is already in flight or none is due yet.
    pub fn begin_attempt(&mut self, now: Millis) -> Option<u32> {
        if !self.active || self.in_flight || !self.is_due(now) {
            return None;
        }
        self.in_flight = true;
        self.next_at = None;
        Some(self.attempts_made + 1)
    }

    /// Shorten the wait so the next attempt is due at `now` (a new interval
    /// wants the trainer back without waiting out the backoff). Leaves the
    /// attempt count and an in-flight attempt untouched. Returns whether the
    /// wait was shortened.
    pub fn hurry(&mut self, now: Millis) -> bool {
        if !self.active || self.in_flight {
            return false;
        }
        match self.next_at {
            Some(due) if due <= now => false,
            _ => {
                self.next_at = Some(now);
                true
            }
        }
    }

    /// The attempt at `at` failed: schedule the next attempt with the backoff
    /// of the next attempt number. Returns the due time.
    pub fn failed(&mut self, at: Millis) -> Millis {
        self.in_flight = false;
        self.attempts_made = self.attempts_made.saturating_add(1);
        let due = at.saturating_add(reconnect_delay_ms(self.attempts_made + 1));
        self.next_at = Some(due);
        due
    }

    /// The attempt succeeded: the ladder resets and stops.
    pub fn succeeded(&mut self) {
        self.active = false;
        self.attempts_made = 0;
        self.next_at = None;
        self.in_flight = false;
    }
}

/// How one reconnect attempt ended (DEV-07, BE-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconnectOutcome {
    /// The device connected and, where it holds control, FTMS control was
    /// re-acquired.
    Connected,
    /// The connect (or the control re-request) failed. `permanent` mirrors
    /// `PortError::is_permanent`; the ladder keeps retrying at the 15 s cap
    /// either way (DEV-07 has no terminal reconnect state).
    Failed { permanent: bool },
}

/// One reconnect attempt as the connection log of BE-20 records it (DEV-07):
/// when the attempt ran, which attempt of the backoff ladder it was, how long
/// the backoff before it was, how it ended and what was re-applied afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectAttempt {
    pub device: DeviceId,
    /// 1-based attempt number since the link was lost.
    pub attempt: u32,
    /// Ride time of the attempt.
    pub at: Millis,
    /// Backoff the ladder waited before this attempt (1 000, 2 000, 4 000,
    /// 8 000, 15 000, …).
    pub delay_ms: i64,
    pub outcome: ReconnectOutcome,
    /// Whether FTMS control was re-requested and granted on this attempt.
    pub control_reacquired: bool,
    /// The last target re-applied after control was re-acquired, if any.
    pub target_reapplied: Option<Watt>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backoff_doubles_from_one_second_and_caps_at_fifteen() {
        let delays: Vec<i64> = (1..=8).map(reconnect_delay_ms).collect();
        assert_eq!(
            delays,
            vec![1_000, 2_000, 4_000, 8_000, 15_000, 15_000, 15_000, 15_000]
        );
        assert_eq!(reconnect_delay_ms(0), 0);
    }

    #[test]
    fn the_ladder_schedules_the_attempts_at_one_two_four_eight_then_fifteen() {
        let mut ladder = ReconnectLadder::new();
        assert!(!ladder.is_active());
        assert_eq!(ladder.next_attempt(), None);

        let lost_at = Millis::from_millis(7_000);
        assert_eq!(ladder.start(lost_at), Millis::from_millis(8_000));
        assert!(ladder.is_active());
        assert_eq!(ladder.next_attempt(), Some(1));
        assert!(!ladder.is_due(Millis::from_millis(7_999)));
        assert!(ladder.is_due(Millis::from_millis(8_000)));

        // Each failed attempt re-arms the next one with the doubled delay.
        let times = [8_000_i64, 10_000, 14_000, 22_000, 37_000, 52_000];
        let expected_next = [10_000_i64, 14_000, 22_000, 37_000, 52_000, 67_000];
        for (index, (attempt_at, expected_due)) in
            times.iter().zip(expected_next.iter()).enumerate()
        {
            assert_eq!(ladder.next_attempt(), Some(index as u32 + 1));
            assert!(ladder.is_due(Millis::from_millis(*attempt_at)));
            let due = ladder.failed(Millis::from_millis(*attempt_at));
            assert_eq!(due, Millis::from_millis(*expected_due));
            assert_eq!(ladder.attempts_made(), index as u32 + 1);
        }

        ladder.succeeded();
        assert!(!ladder.is_active());
        assert_eq!(ladder.due_at(), None);
        assert_eq!(ladder.attempts_made(), 0);
    }

    #[test]
    fn a_due_attempt_is_reserved_once_and_hurry_shortens_only_the_wait() {
        let mut ladder = ReconnectLadder::new();
        ladder.start(Millis::from_millis(1_000));
        // Not due yet: no reservation.
        assert_eq!(ladder.begin_attempt(Millis::from_millis(1_999)), None);
        // Due: the first reservation wins, a second one is refused while in
        // flight (one job per ladder, not one per tick).
        assert_eq!(ladder.begin_attempt(Millis::from_millis(2_000)), Some(1));
        assert!(ladder.is_in_flight());
        assert_eq!(ladder.begin_attempt(Millis::from_millis(2_000)), None);
        assert_eq!(ladder.due_at(), None);
        // Failure at the completion time schedules attempt 2 at 2 s later.
        assert_eq!(
            ladder.failed(Millis::from_millis(2_000)),
            Millis::from_millis(4_000)
        );
        assert!(!ladder.is_in_flight());
        assert_eq!(ladder.attempts_made(), 1);
        // A new interval shortens the wait without resetting the attempt count.
        assert!(ladder.hurry(Millis::from_millis(2_500)));
        assert_eq!(ladder.due_at(), Some(Millis::from_millis(2_500)));
        assert!(ladder.is_due(Millis::from_millis(2_500)));
        assert_eq!(ladder.next_attempt(), Some(2));
        assert!(!ladder.hurry(Millis::from_millis(3_000)));
        // Success clears everything: the next disturbance starts at 1 s again.
        ladder.succeeded();
        assert!(!ladder.is_active());
        assert_eq!(ladder.attempts_made(), 0);
        assert_eq!(
            ladder.start(Millis::from_millis(9_000)),
            Millis::from_millis(10_000)
        );
        assert_eq!(ladder.next_attempt(), Some(1));
    }
}
