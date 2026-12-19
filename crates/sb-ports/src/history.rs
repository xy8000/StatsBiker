//! The ride-history read port (BE-34, DATA-03, Q31 = a, Q33 = a).
//!
//! History reads the **finalisation index** (migration 15, BE-32): one row per
//! finalised ride carrying the summary's duration, work and average power, the
//! ride's wall-clock end and the row's content hash. A history listing is one
//! query over `ride_finalisations JOIN ride_headers LEFT JOIN ride_plans`; it
//! never reads the samples and never recomputes a summary, so two hundred
//! stored rides stay responsive to filter and sort (DATA-03).
//!
//! **The use case owns the clock.** `RideHistoryQuery` carries the user's
//! `range` (`Days30` or `All`), the template filter and the sort word, plus
//! the epoch-millisecond `cutoff_epoch_ms` that the use case computes from
//! `ClockPort` for `Days30`. The adapter compares the finalisation row's
//! `ended_at_ms` (the ride's own wall-clock end, `started_at + duration`)
//! against that bound and performs no time arithmetic of its own. `Days30`
//! without a cutoff is a loud store error, never an invented window.
//!
//! **Plan-less rides (Q31 = a).** A ride recorded before v0.2 carries no
//! `ride_plans` row: it stays listed under `All` with `workout_id` and
//! `workout_name` `None` (the UI prints `—`), `has_plan == false`, and it is
//! excluded as soon as a template filter is active. A free ride carries no
//! plan either (`free_ride == true`).
//!
//! **Insert-only rows only.** The port reads: it writes nothing, never updates
//! or deletes a ride row, and no column holds a JSON document (DATA-12, Q20).

use sb_domain::{RideId, Watt, WorkoutId};

use crate::duplicates::MergedSources;
use crate::error::PortError;

/// The date window of the history list (Q33 = a): the 30-day preset or every
/// finalised ride.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryRange {
    /// Rides whose wall-clock end is at or after the cutoff the use case
    /// computed from `ClockPort`.
    Days30,
    /// Every finalised ride.
    All,
}

impl HistoryRange {
    /// The wire word of the range preset (RC-04, Q33 = a): `30d` or `all`.
    pub const fn word(self) -> &'static str {
        match self {
            HistoryRange::Days30 => "30d",
            HistoryRange::All => "all",
        }
    }

    /// Parse the wire word back; any other value is `None` (outside the
    /// contract, refused by the shell before the use case runs).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "30d" => Some(HistoryRange::Days30),
            "all" => Some(HistoryRange::All),
            _ => None,
        }
    }
}

/// The order of the history rows (Q33 = a): newest first (the phone's fixed
/// order and the laptop's default) or oldest first (the laptop sort chip).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistorySort {
    Newest,
    Oldest,
}

impl HistorySort {
    /// The wire word of the sort (RC-04, Q33 = a): `newest` or `oldest`.
    pub const fn word(self) -> &'static str {
        match self {
            HistorySort::Newest => "newest",
            HistorySort::Oldest => "oldest",
        }
    }

    /// Parse the wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "newest" => Some(HistorySort::Newest),
            "oldest" => Some(HistorySort::Oldest),
            _ => None,
        }
    }
}

/// The ride's own sync state word (PLT-05): `localOnly` is the one v0.2 value;
/// `pending` and `synced` arrive with a sync destination in v0.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RideSyncState {
    LocalOnly,
}

impl RideSyncState {
    /// The word the IPC contract and the UI carry (`localOnly`).
    pub const fn word(self) -> &'static str {
        match self {
            RideSyncState::LocalOnly => "localOnly",
        }
    }
}

/// One history request (BE-34, DATA-03, Q33 = a).
///
/// `cutoff_epoch_ms` is the lower bound for `HistoryRange::Days30`, computed by
/// the use case from `ClockPort`; it is `None` for `HistoryRange::All`. The
/// adapter never derives a bound itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RideHistoryQuery {
    /// The range the screen asked for.
    pub range: HistoryRange,
    /// Epoch-millisecond bound for `Days30` (inclusive), computed by the use
    /// case; `None` for `All`.
    pub cutoff_epoch_ms: Option<u64>,
    /// The template filter (a `workout_id`), or `None` for every template.
    pub workout_id: Option<String>,
    /// Newest or oldest first.
    pub sort: HistorySort,
}

impl RideHistoryQuery {
    /// The epoch-ms bound the adapter applies to `ride_finalisations.ended_at_ms`:
    /// `Some(cutoff)` for a `Days30` query, `None` for `All`.
    ///
    /// A `Days30` query without a cutoff is refused as a loud store error —
    /// the use case must compute the bound from `ClockPort` (BE-34).
    pub fn resolved_cutoff(&self) -> Result<Option<u64>, PortError> {
        match (self.range, self.cutoff_epoch_ms) {
            (HistoryRange::All, _) => Ok(None),
            (HistoryRange::Days30, Some(cutoff)) => Ok(Some(cutoff)),
            (HistoryRange::Days30, None) => Err(PortError::Store(
                "history query: the 30-day window needs a cutoff epoch-ms bound".to_string(),
            )),
        }
    }
}

/// One finalised ride as the history list reads it from the finalisation index
/// (BE-34, DATA-03). Every statistic the ride lacked is `None` (`N.A.`), never
/// a zero (WKT-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRide {
    pub ride_id: RideId,
    /// Wall-clock start of the ride, epoch milliseconds.
    pub started_at_epoch_ms: u64,
    /// The executed plan's workout id; `None` on a plan-less or free ride.
    pub workout_id: Option<WorkoutId>,
    /// The executed plan's workout name; `None` on a plan-less or free ride.
    pub workout_name: Option<String>,
    /// Ride duration in milliseconds, from the finalisation index.
    pub duration_ms: u64,
    /// Work over the ride in kilojoules, `None` with no power stored.
    pub work_kj: Option<u32>,
    /// Average power over the ride, `None` with no power stored.
    pub avg_power_w: Option<Watt>,
    /// The ride's own sync state word (`localOnly` in v0.2).
    pub sync_state: RideSyncState,
    /// The ride was a free ride (WKT-26): no plan, no template.
    pub free_ride: bool,
    /// The ride carries an executed plan (Q31 = a: `false` for a plan-less
    /// pre-v0.2 ride and for a free ride).
    pub has_plan: bool,
    /// Duplicate ride ids merged into this row (DATA-07, BE-41): empty unless
    /// a merge folded duplicates under this ride; UI-26's merged row names
    /// both sources.
    pub merged_from: Vec<String>,
}

/// One template the history's template chip offers (DATA-03): a distinct
/// `(workout_id, workout_name)` over the finalised rides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryWorkout {
    pub workout_id: WorkoutId,
    pub workout_name: String,
}

/// The ride-history read port (BE-34, DATA-03). Read-only; the adapter owns the
/// query over the finalisation index and performs no summary recomputation and
/// no time arithmetic.
pub trait HistoryPort {
    /// The finalised rides matching `query`, in the query's sort order, read
    /// from the finalisation index in one query with no per-row summary
    /// recompute.
    ///
    /// Only rides with a finalisation row are listed: an interrupted ride is
    /// absent. A `workout_id` filter matches the stored plan's `workout_id`
    /// and therefore excludes plan-less and free rides; plan-less rides appear
    /// under `All` with no template filter and `workout_name == None`.
    /// `Days30` compares the finalisation row's `ended_at_ms` against the
    /// cutoff the use case passed; a missing cutoff is a loud store error.
    ///
    /// A ride merged under a primary (BE-41, DATA-07) is hidden from the
    /// listing; the primary stays and carries the duplicate ids in its
    /// `merged_from`.
    fn list_rides(&self, query: &RideHistoryQuery) -> Result<Vec<HistoryRide>, PortError>;

    /// The distinct templates over the finalised rides, ordered by
    /// `workout_name` then `workout_id`. A template that only exists on an
    /// unfinished ride is not offered. Duplicates hidden by a merge (BE-41)
    /// are not offered either.
    fn list_workouts(&self) -> Result<Vec<HistoryWorkout>, PortError>;

    /// The merge rows naming `ride` (BE-41, DATA-07): the duplicate ids merged
    /// into it and, when it is itself a duplicate, the primary it was merged
    /// into. Both sides of a merge therefore name the other source; an
    /// unmerged ride answers the empty value.
    fn merged_sources(&self, ride: &RideId) -> Result<MergedSources, PortError>;
}
