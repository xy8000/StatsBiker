//! Sync adapter (CAP-06, W5): the Intervals.icu activity upload client
//! (BE-55, SYNC-01, SYNC-03, D-V4-4) behind [`sb_ports::UploadPort`], plus the
//! two pieces of pure sync policy this crate owns — the retry ladder and
//! `outcome_for` (SYNC-06).
//!
//! The stable `external_id` (SYNC-01, SYNC-03) used to live here; the rule
//! `statsbiker:<ride id>` is now stated once in `sb-domain`'s sync vocabulary
//! (`sb_domain::external_id`, BE-56, D-V4-7) so the upload use case — which
//! may not name an adapter — builds the same id the client sends, and this
//! crate re-exports it under the name its callers already use.
//!
//! Keeping the retry policy here and not in the use case is deliberate: it is
//! a property of the destination (each service has its own cadence and its own
//! id format), so it belongs to the adapter that speaks to that service.
//!
//! This is the one crate that may name `ureq` and open a socket to a
//! destination (`scripts/arch-rules.py` R5, D-V4-15); the HTTP client and TLS
//! come from `ureq` 3.6 and its default `rustls` stack (D-V4-4) — no HTTP
//! source is written here (PLT-20, NFR-60).

#![forbid(unsafe_code)]

pub mod upload;

use std::time::Duration;

pub use upload::IntervalsUpload;

/// SYNC-01/03: the id a destination sees — `statsbiker:<ride id>`, the one
/// rule in `sb-domain` (`sb_domain::external_id`, BE-56), re-exported here
/// under the name the upload client and its callers have always used. Stable
/// across retries and restarts, derived from the ride id alone so a re-upload
/// after a timeout reports "already synced" rather than creating a second
/// activity.
pub use sb_domain::external_id;

/// SYNC-06: 1 m, 5 m, 30 m, 2 h, 6 h, then hold at 6 h. `attempt` is 1-based.
pub const RETRY_LADDER: [Duration; 5] = [
    Duration::from_secs(60),
    Duration::from_secs(300),
    Duration::from_secs(1_800),
    Duration::from_secs(7_200),
    Duration::from_secs(21_600),
];

pub fn retry_after(attempt: u8) -> Duration {
    let idx = usize::from(attempt.saturating_sub(1)).min(RETRY_LADDER.len() - 1);
    RETRY_LADDER[idx]
}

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
