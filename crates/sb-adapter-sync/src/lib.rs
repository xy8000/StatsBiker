//! Sync adapter (CAP-06, W5): the Intervals.icu activity upload client
//! (BE-55, SYNC-01, SYNC-03, D-V4-4) behind [`sb_ports::UploadPort`], plus
//! `outcome_for` (SYNC-06) — the one status-code rule of the destination.
//!
//! The stable `external_id` (SYNC-01, SYNC-03) used to live here; the rule
//! `statsbiker:<ride id>` is now stated once in `sb-domain`'s sync vocabulary
//! (`sb_domain::external_id`, BE-56, D-V4-7) so the upload use case — which
//! may not name an adapter — builds the same id the client sends, and this
//! crate re-exports it under the name its callers already use. The retry
//! ladder follows the same rule since BE-60: `RETRY_LADDER` and `retry_after`
//! are stated in `sb-domain` so the sync run can ask for the next wait
//! without naming an adapter (D-V4-10), and this crate re-exports the one
//! definition — no second ladder.
//!
//! Keeping `outcome_for` here and not in the use case is deliberate: it maps
//! an HTTP status to the destination's stop/retry decision (a property of the
//! service); the use case maps the port's [`sb_ports::UploadOutcome`] to a
//! queue state through `sb_domain`'s transition rules.
//!
//! This is the one crate that may name `ureq` and open a socket to a
//! destination (`scripts/arch-rules.py` R5, D-V4-15); the HTTP client and TLS
//! come from `ureq` 3.6 and its default `rustls` stack (D-V4-4) — no HTTP
//! source is written here (PLT-20, NFR-60).

#![forbid(unsafe_code)]

pub mod athlete;
pub mod garmin;
pub mod strava;
pub mod upload;
pub mod workouts;

pub use garmin::GarminConnect;
pub use strava::StravaUpload;
pub use upload::IntervalsUpload;

/// SYNC-01/03: the id a destination sees — `statsbiker:<ride id>`, the one
/// rule in `sb-domain` (`sb_domain::external_id`, BE-56), re-exported here
/// under the name the upload client and its callers have always used. Stable
/// across retries and restarts, derived from the ride id alone so a re-upload
/// after a timeout reports "already synced" rather than creating a second
/// activity.
pub use sb_domain::external_id;

/// SYNC-06, D-V4-10: the retry ladder — 1 m, 5 m, 30 m, 2 h, 6 h, then hold at
/// 6 h — and its `retry_after(attempt)` step (1-based), the one definition in
/// `sb-domain` (BE-60) re-exported under the name this crate has always used.
pub use sb_domain::{RETRY_LADDER, retry_after};

/// SYNC-06: a permanent authentication error stops the queue; everything else
/// is retried. The caller records the wait on the ride's sync state (SYNC-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Retry,
    Stop,
}

pub fn outcome_for(status: u16) -> Outcome {
    match status {
        401 | 403 => Outcome::Stop,
        429 => Outcome::Retry,
        500..=599 => Outcome::Retry,
        _ => Outcome::Stop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::RideId;
    use std::time::Duration;

    #[test]
    fn external_id_is_stable_and_namespaced() {
        let ride = RideId::new("ride-0001").unwrap();
        assert_eq!(external_id(&ride), "statsbiker:ride-0001");
        assert_eq!(external_id(&ride), external_id(&ride));
    }

    #[test]
    fn the_ladder_is_the_required_one_and_holds_at_six_hours() {
        assert_eq!(retry_after(1), Duration::from_secs(60));
        assert_eq!(retry_after(2), Duration::from_secs(300));
        assert_eq!(retry_after(3), Duration::from_secs(1_800));
        assert_eq!(retry_after(4), Duration::from_secs(7_200));
        assert_eq!(retry_after(5), Duration::from_secs(21_600));
        assert_eq!(retry_after(99), Duration::from_secs(21_600));
    }

    #[test]
    fn auth_errors_stop_and_rate_limits_retry() {
        assert_eq!(outcome_for(401), Outcome::Stop);
        assert_eq!(outcome_for(429), Outcome::Retry);
        assert_eq!(outcome_for(503), Outcome::Retry);
    }
}
