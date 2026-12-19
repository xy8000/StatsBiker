//! The ride-history use case (BE-34, DATA-03, Q33 = a).
//!
//! The core — not the UI and not the store — applies the date window, the
//! template filter and the sort (ADR-0006, Q33 = a). The one piece of time
//! arithmetic the feature needs lives here: for `Days30` the use case reads
//! `ClockPort::epoch_millis` and computes the cutoff (`now - 30 days`) as an
//! epoch-millisecond bound, which it hands to [`HistoryPort::list_rides`]. The
//! adapter compares the stored ride end against that bound and never consults
//! a clock or computes a window itself.
//!
//! The ride list and the template chip come from the finalisation index
//! ([`HistoryPort`]); nothing here reads a sample or recomputes a summary.

use sb_ports::{
    ClockPort, HistoryPort, HistoryRange, HistoryRide, HistorySort, HistoryWorkout,
    RideHistoryQuery,
};

use crate::error::AppError;

/// The 30-day history window (Q33 = a): thirty days of milliseconds.
pub const HISTORY_WINDOW_30_DAYS_MS: u64 = 30 * 24 * 60 * 60 * 1_000;

/// The history request as the caller (the shell command, BE-35) states it:
/// the range preset, the template filter and the sort word. No cutoff yet —
/// the use case computes that from `ClockPort`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryQuery {
    pub range: HistoryRange,
    pub workout_id: Option<String>,
    pub sort: HistorySort,
}

/// The answer of the history use case: the matching rows in the query's sort
/// order and the templates the filter chip offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryListing {
    pub rides: Vec<HistoryRide>,
    pub workouts: Vec<HistoryWorkout>,
}

impl HistoryListing {
    /// How many rides matched (the list is unpaginated in v0.2).
    pub fn matched_count(&self) -> usize {
        self.rides.len()
    }
}

/// The epoch-millisecond lower bound for a history range at `now_epoch_ms`:
/// `now - 30 days` for `Days30` (saturating at zero), `None` for `All`.
pub fn history_cutoff_epoch_ms(range: HistoryRange, now_epoch_ms: u64) -> Option<u64> {
    match range {
        HistoryRange::Days30 => Some(now_epoch_ms.saturating_sub(HISTORY_WINDOW_30_DAYS_MS)),
        HistoryRange::All => None,
    }
}

/// Read the ride history (BE-34, DATA-03): compute the window bound from
/// `ClockPort`, then list the matching finalised rides and the distinct
/// templates over the finalised rides.
pub fn ride_history(
    history: &dyn HistoryPort,
    clock: &dyn ClockPort,
    query: &HistoryQuery,
) -> Result<HistoryListing, AppError> {
    let port_query = RideHistoryQuery {
        range: query.range,
        cutoff_epoch_ms: history_cutoff_epoch_ms(query.range, clock.epoch_millis()),
        workout_id: query.workout_id.clone(),
        sort: query.sort,
    };
    let rides = history.list_rides(&port_query)?;
    let workouts = history.list_workouts()?;
    Ok(HistoryListing { rides, workouts })
}
