//! History: the ride history read contract (RC-04)

use sb_app::{HistoryListing, HistoryRide, HistoryWorkout};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The request of `ride_history` (DATA-03, Q33 = a): the range filter, the
/// template filter and the sort word, all applied by the core — the UI sends
/// the words and does no date arithmetic and no sorting itself (ADR-0006).
///
/// `range` is `30d` (the 30-day preset) or `all`; `workoutId` names the
/// template the template chip selects and is `null` for every template (a
/// plan-less ride only matches the `all` range with no template filter,
/// Q31 = a); `sort` is `newest` or `oldest` — the laptop's `SORT: NEWEST`
/// chip toggles between them, the phone always sends `newest`. The words are
/// the lower-case string literals `30d`, `all`, `newest` and `oldest`, like
/// `setpoint` — never an enum object; any other value is outside the contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryQueryDto {
    /// `30d` (the 30-day window) or `all` (Q33 = a).
    pub range: String,
    /// The template filter: a `workoutId`, or `null` for every template.
    pub workout_id: Option<String>,
    /// `newest` or `oldest` (Q33 = a).
    pub sort: String,
}

/// One row of the ride history (DATA-03; UI-25 phone list, UI-26 laptop L12
/// table).
///
/// The row is one finalised ride read from the finalisation index (BE-34), so
/// listing never recomputes a summary. Every statistic whose source the ride
/// lacked is `null` — `N.A.` on screen, never a zero (WKT-23). A pre-v0.2
/// plan-less ride (Q31 = a) carries `workoutId`/`workoutName` `null` (the UI
/// prints `—`), `hasPlan: false`, and appears only under `all` with no
/// template filter; a free ride carries no plan either.
///
/// `syncState` is the ride's own sync state (PLT-05, D-V4-9): one of the five
/// ride-level words `localOnly`, `pending`, `synced`, `conflict` or `failed`
/// — never the summary's destination [`SyncStateDto`] (that one carries the
/// destination-level words and stays `notConfigured` until a destination is
/// configured).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryRideDto {
    /// The ride id: UI-25 opens this ride's 05 Summary from it, UI-26 opens L11.
    pub ride_id: String,
    /// Wall-clock start of the ride, epoch milliseconds: UI-25's month header
    /// and date line, UI-26's DATE column.
    pub started_at_epoch_ms: i64,
    /// The executed plan's workout id; `null` on a plan-less ride (Q31 = a).
    pub workout_id: Option<String>,
    /// The executed plan's workout name; `null` on a plan-less ride, printed
    /// `—` (UI-25 row line, UI-26 WORKOUT column).
    pub workout_name: Option<String>,
    /// The ride's duration, milliseconds (UI-25 row line, UI-26 DURATION column).
    pub duration_ms: i64,
    /// Work over the ride, kJ; `null` with no power source (`N.A.`), never 0
    /// (UI-25 row line, UI-26 WORK column).
    pub work_kj: Option<u32>,
    /// Average power over the ride, watts; `null` with no power source
    /// (`N.A.`), never 0 (UI-26 AVG W column).
    pub avg_power_w: Option<u16>,
    /// The ride's own sync state (PLT-05, D-V4-9): one of the five ride-level
    /// words `localOnly`, `pending`, `synced`, `conflict` or `failed` — never
    /// the summary's destination [`SyncStateDto`] (UI-25's `local only` row
    /// word, UI-26's SYNC column).
    pub sync_state: &'static str,
    /// The ride was a free ride (WKT-26): no plan and no template.
    pub free_ride: bool,
    /// Whether the ride carries an executed plan (Q31 = a: `false` for a
    /// pre-v0.2 plan-less ride and for a free ride); UI-25 and UI-26 read it
    /// beside `freeRide` to show the template or `—`.
    pub has_plan: bool,
    /// The duplicate ride ids merged into this row (DATA-07); empty unless
    /// merged (BE-41 fills it) — UI-26's merged row names both sources.
    pub merged_from: Vec<String>,
    /// The outbound destinations that hold a remote copy of this ride
    /// (DATA-09, SYNC-13, issue 419): the destination words (`intervals`,
    /// `strava`) whose stored state is `synced` with a non-blank remote id, in
    /// the contract order. The batch delete dialog offers `Also delete in
    /// Intervals.icu (N of M synced)` from it; empty when the ride has no
    /// remote copy. Filled by the shell's `ride_history` read from the
    /// `sb_app::remote_targets` use case — the history port keeps the rows.
    pub remote_targets: Vec<&'static str>,
}

/// One template the history's template chip offers (DATA-03): a distinct
/// workout id and name over the finalised rides (BE-34's `list_workouts`), so
/// UI-25 and UI-26 build the chip from the templates that actually have rides.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryWorkoutDto {
    /// The template's workout id — the value a `HistoryQueryDto.workoutId`
    /// filter sends (UI-25 and UI-26 template chip).
    pub workout_id: String,
    /// The template's workout name as the chip prints it (UI-25, UI-26).
    pub workout_name: String,
}

/// The answer of `ride_history` (DATA-03): the rides matching the query, the
/// templates the filter chip offers and how many rides matched.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct HistoryDto {
    /// The matched rows in the query's sort order (UI-25 list, UI-26 table);
    /// empty when nothing matches.
    pub rides: Vec<HistoryRideDto>,
    /// The templates the filter chip offers (UI-25 and UI-26 template chip):
    /// distinct over the finalised rides.
    pub workouts: Vec<HistoryWorkoutDto>,
    /// How many rides the query matched: UI-25 and UI-26 turn their
    /// `No rides match` empty state and list on it. The list is unpaginated
    /// in v0.2, so this is `rides.len()`.
    pub matched_count: usize,
}

// --- Data actions: duplicates, retention and delete (RC-07, DATA-07, DATA-09) ---

/// The history use case's answer (BE-34 use case, BE-35 command) mapped into
/// the RC-04 contract: one [`HistoryRideDto`] per finalised ride in the
/// query's sort order, the distinct templates for the chip, and
/// `matchedCount = rides.len()`. Every field is copied from the use case
/// unchanged — the core already applied the window, the template filter and
/// the sort, and the ride's own sync word (`localOnly`) is the port's.
pub fn history_dto(listing: &HistoryListing) -> HistoryDto {
    HistoryDto {
        rides: listing.rides.iter().map(history_ride_dto).collect(),
        workouts: listing.workouts.iter().map(history_workout_dto).collect(),
        matched_count: listing.matched_count(),
    }
}

fn history_ride_dto(ride: &HistoryRide) -> HistoryRideDto {
    HistoryRideDto {
        ride_id: ride.ride_id.as_str().to_owned(),
        started_at_epoch_ms: i64::try_from(ride.started_at_epoch_ms).unwrap_or(i64::MAX),
        workout_id: ride
            .workout_id
            .as_ref()
            .map(|workout_id| workout_id.as_str().to_owned()),
        workout_name: ride.workout_name.clone(),
        duration_ms: i64::try_from(ride.duration_ms).unwrap_or(i64::MAX),
        work_kj: ride.work_kj,
        avg_power_w: ride.avg_power_w.map(|watts| watts.value()),
        sync_state: ride.sync_state.word(),
        free_ride: ride.free_ride,
        has_plan: ride.has_plan,
        merged_from: ride.merged_from.clone(),
        // The history port answers no sync facts; the shell's `ride_history`
        // fills `remote_targets` from the `sb_app::remote_targets` use case
        // (issue 419) on the same rows it fills `sync_state` on.
        remote_targets: Vec::new(),
    }
}

fn history_workout_dto(workout: &HistoryWorkout) -> HistoryWorkoutDto {
    HistoryWorkoutDto {
        workout_id: workout.workout_id.as_str().to_owned(),
        workout_name: workout.workout_name.clone(),
    }
}

// --- Sync surface mapping (BE-62: sync_status, sync_audit, ride facts) -----
