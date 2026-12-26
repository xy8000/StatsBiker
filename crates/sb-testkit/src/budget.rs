//! One seam for the test-side wall-clock budgets.
//!
//! `test_budget(base)` is the only place a test multiplies a timeout: the
//! plain `workspace tests` CI job and a developer machine run at scale `1`
//! and keep every budget exactly as written, while the instrumented
//! `cargo llvm-cov` runner (2–4× slower: per-line counters, scheduling stalls,
//! store commits) runs at `SB_TEST_TIME_SCALE=4`, set only on the
//! `Workspace tests with coverage` step in `.github/workflows/ci.yml`.
//!
//! Production code never sets the variable, and an unset variable means
//! scale `1`, so no production timing default moves.

use std::time::Duration;

/// The environment variable that scales a test's wall-clock budget.
pub const TIME_SCALE_ENV: &str = "SB_TEST_TIME_SCALE";

/// The largest scale [`test_budget`] honours — a typo can make a test wait a
/// little longer, never unbounded.
const MAX_TIME_SCALE: f64 = 10.0;

/// `base` multiplied by the time scale in [`TIME_SCALE_ENV`] (default `1`,
/// clamped to `1..=10`).
///
/// `base` is the budget a test gets on an ordinary machine: the default
/// scale is `1` and the plain `workspace tests` job sets no scale at all, so
/// that job still catches genuine slowness. The instrumented `cargo llvm-cov`
/// runner is 2–4× slower, so the coverage job sets `SB_TEST_TIME_SCALE=4` on
/// its llvm-cov step only. Production code never sets this variable.
///
/// The parse is lenient: an unset, empty or non-numeric value means `1`, a
/// value below `1` is clamped up to `1` and one above `10` down to `10`, so a
/// typo can neither shorten a budget nor turn a test into an unbounded wait.
#[must_use]
pub fn test_budget(base: Duration) -> Duration {
    scale_duration(base, time_scale())
}

/// The configured time scale (`1` when unset or unreadable).
fn time_scale() -> f64 {
    std::env::var(TIME_SCALE_ENV).map_or(1.0, |raw| parse_time_scale(&raw))
}

/// Lenient parse of the env value: anything that is not a finite number in
/// `1..=10` becomes `1` (or the nearer bound).
fn parse_time_scale(raw: &str) -> f64 {
    match raw.trim().parse::<f64>() {
        Ok(scale) if scale.is_finite() => scale.clamp(1.0, MAX_TIME_SCALE),
        _ => 1.0,
    }
}

fn scale_duration(base: Duration, scale: f64) -> Duration {
    if scale <= 1.0 {
        base
    } else {
        base.mul_f64(scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_numeric_or_empty_scale_means_one() {
        assert_eq!(parse_time_scale(""), 1.0);
        assert_eq!(parse_time_scale("   "), 1.0);
        assert_eq!(parse_time_scale("soon"), 1.0);
        assert_eq!(parse_time_scale("NaN"), 1.0);
        assert_eq!(parse_time_scale("inf"), 1.0);
    }

    #[test]
    fn the_scale_is_clamped_to_one_through_ten() {
        assert_eq!(parse_time_scale("0"), 1.0);
        assert_eq!(parse_time_scale("-4"), 1.0);
        assert_eq!(parse_time_scale("0.5"), 1.0);
        assert_eq!(parse_time_scale("1"), 1.0);
        assert_eq!(parse_time_scale("4"), 4.0);
        assert_eq!(parse_time_scale(" 4 "), 4.0);
        assert_eq!(parse_time_scale("2.5"), 2.5);
        assert_eq!(parse_time_scale("10"), 10.0);
        assert_eq!(parse_time_scale("100"), 10.0);
    }

    #[test]
    fn a_scale_of_one_leaves_the_budget_exactly_as_written() {
        assert_eq!(
            scale_duration(Duration::from_millis(250), 1.0),
            Duration::from_millis(250)
        );
        assert_eq!(
            scale_duration(Duration::from_secs(2), 4.0),
            Duration::from_secs(8)
        );
        assert_eq!(scale_duration(Duration::ZERO, 4.0), Duration::ZERO);
    }

    #[test]
    fn the_budget_is_the_configured_scale_and_never_shorter_than_base() {
        let base = Duration::from_millis(250);
        let expected = scale_duration(base, time_scale());
        assert_eq!(test_budget(base), expected);
        assert!(
            test_budget(base) >= base,
            "the helper never shortens a budget"
        );
    }
}
