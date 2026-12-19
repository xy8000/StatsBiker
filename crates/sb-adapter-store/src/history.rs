//! The SQLite ride-history adapter (BE-34, DATA-03, Q31 = a, Q33 = a).
//!
//! One query over the finalisation index — `ride_finalisations JOIN
//! ride_headers LEFT JOIN ride_plans` — returns every history row with its
//! stored `duration_ms`, `work_kj` and `avg_power_w`; no sample is read and no
//! summary is recomputed, so a listing of two hundred rides stays a single
//! indexed query. The query never returns a ride without a finalisation row
//! (an interrupted ride is absent), keeps plan-less and free rides under `All`
//! with no workout name, and excludes them as soon as a template filter is
//! active. The adapter does no time arithmetic: the `Days30` bound arrives as
//! an epoch-millisecond cutoff computed by the use case from `ClockPort` and
//! is compared against the finalisation row's `ended_at_ms` (the ride's own
//! wall-clock end). The index of migration 15 carries every history value;
//! migration 17's `ride_merges` table hides a merged duplicate and fills the
//! primary's `mergedFrom` (BE-41, DATA-07).

use rusqlite::{OptionalExtension, params};
use sb_domain::{RideId, Watt, WorkoutId};
use sb_ports::{
    HistoryPort, HistoryRide, HistorySort, HistoryWorkout, MergedSources, PortError,
    RideHistoryQuery, RideSyncState,
};

use crate::db::{SqliteStore, db_error};

const SELECT_HISTORY_NEWEST: &str = "SELECT h.ride_id, h.started_at_ms, p.workout_id, \
     p.workout_name, f.duration_ms, f.work_kj, f.avg_power_w, h.free_ride, \
     p.ride_id IS NOT NULL \
     FROM ride_finalisations f \
     JOIN ride_headers h ON h.ride_id = f.ride_id \
     LEFT JOIN ride_plans p ON p.ride_id = f.ride_id \
     WHERE (?1 IS NULL OR f.ended_at_ms >= ?1) \
     AND (?2 IS NULL OR p.workout_id = ?2) \
     AND NOT EXISTS (SELECT 1 FROM ride_merges m WHERE m.ride_id = f.ride_id) \
     AND NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = f.ride_id) \
     ORDER BY h.started_at_ms DESC, h.ride_id DESC";

const SELECT_HISTORY_OLDEST: &str = "SELECT h.ride_id, h.started_at_ms, p.workout_id, \
     p.workout_name, f.duration_ms, f.work_kj, f.avg_power_w, h.free_ride, \
     p.ride_id IS NOT NULL \
     FROM ride_finalisations f \
     JOIN ride_headers h ON h.ride_id = f.ride_id \
     LEFT JOIN ride_plans p ON p.ride_id = f.ride_id \
     WHERE (?1 IS NULL OR f.ended_at_ms >= ?1) \
     AND (?2 IS NULL OR p.workout_id = ?2) \
     AND NOT EXISTS (SELECT 1 FROM ride_merges m WHERE m.ride_id = f.ride_id) \
     AND NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = f.ride_id) \
     ORDER BY h.started_at_ms ASC, h.ride_id ASC";

const SELECT_WORKOUTS: &str = "SELECT DISTINCT p.workout_id, p.workout_name \
     FROM ride_finalisations f \
     JOIN ride_plans p ON p.ride_id = f.ride_id \
     WHERE NOT EXISTS (SELECT 1 FROM ride_merges m WHERE m.ride_id = f.ride_id) \
     AND NOT EXISTS (SELECT 1 FROM ride_deletions d WHERE d.ride_id = f.ride_id) \
     ORDER BY p.workout_name ASC, p.workout_id ASC";

/// The duplicates merged into one primary, in merge order (then ride id) —
/// the `mergedFrom` of the primary's history row (BE-41, DATA-07).
const SELECT_MERGED_FROM: &str =
    "SELECT ride_id FROM ride_merges WHERE merged_into = ?1 ORDER BY merged_at_ms ASC, ride_id ASC";

/// The primary a duplicate ride was merged into, when it is one (BE-41).
const SELECT_MERGED_INTO: &str = "SELECT merged_into FROM ride_merges WHERE ride_id = ?1";

fn corrupt(column: &str, value: impl std::fmt::Display) -> PortError {
    PortError::Store(format!("corrupt ride history {column}: {value}"))
}

impl HistoryPort for SqliteStore {
    fn list_rides(&self, query: &RideHistoryQuery) -> Result<Vec<HistoryRide>, PortError> {
        let cutoff = query
            .resolved_cutoff()?
            .map(|ms| i64::try_from(ms).map_err(|_| corrupt("cutoff_epoch_ms", ms)))
            .transpose()?;
        let workout_filter = query.workout_id.as_deref();
        let sql = match query.sort {
            HistorySort::Newest => SELECT_HISTORY_NEWEST,
            HistorySort::Oldest => SELECT_HISTORY_OLDEST,
        };
        let mut stmt = self.conn().prepare(sql).map_err(db_error)?;
        let mut merged_from_stmt = self.conn().prepare(SELECT_MERGED_FROM).map_err(db_error)?;
        let rows = stmt
            .query_map(params![cutoff, workout_filter], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                ))
            })
            .map_err(db_error)?;
        let mut rides = Vec::new();
        for row in rows {
            let (
                ride_id_raw,
                started,
                workout_id_raw,
                workout_name,
                duration,
                work,
                avg_power,
                free_ride,
                has_plan,
            ) = row.map_err(db_error)?;
            let ride_id =
                RideId::new(ride_id_raw.clone()).map_err(|_| corrupt("ride_id", &ride_id_raw))?;
            let started_at_epoch_ms = u64::try_from(started)
                .map_err(|_| corrupt("ride_headers.started_at_ms", started))?;
            let workout_id = workout_id_raw
                .map(|raw| {
                    WorkoutId::new(raw.clone())
                        .map_err(|error| corrupt("ride_plans.workout_id", error))
                })
                .transpose()?;
            let duration_ms = u64::try_from(duration)
                .map_err(|_| corrupt("ride_finalisations.duration_ms", duration))?;
            let work_kj = work
                .map(|value| {
                    u32::try_from(value).map_err(|_| corrupt("ride_finalisations.work_kj", value))
                })
                .transpose()?;
            let avg_power_w = avg_power
                .map(|value| {
                    let watts = u16::try_from(value)
                        .map_err(|_| corrupt("ride_finalisations.avg_power_w", value))?;
                    Watt::new(watts)
                        .map_err(|error| corrupt("ride_finalisations.avg_power_w", error))
                })
                .transpose()?;
            let free_ride = match free_ride {
                0 => false,
                1 => true,
                other => return Err(corrupt("ride_headers.free_ride", other)),
            };
            let has_plan = match has_plan {
                0 => false,
                1 => true,
                other => return Err(corrupt("ride_plans.ride_id", other)),
            };
            let merged_from: Vec<String> = merged_from_stmt
                .query_map(params![ride_id.as_str()], |row| row.get::<_, String>(0))
                .map_err(db_error)?
                .collect::<Result<_, _>>()
                .map_err(db_error)?;
            rides.push(HistoryRide {
                ride_id,
                started_at_epoch_ms,
                workout_id,
                workout_name,
                duration_ms,
                work_kj,
                avg_power_w,
                sync_state: RideSyncState::LocalOnly,
                free_ride,
                has_plan,
                merged_from,
            });
        }
        Ok(rides)
    }

    fn list_workouts(&self) -> Result<Vec<HistoryWorkout>, PortError> {
        let mut stmt = self.conn().prepare(SELECT_WORKOUTS).map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        let mut workouts = Vec::new();
        for row in rows {
            let (workout_id_raw, workout_name) = row.map_err(db_error)?;
            let workout_id = WorkoutId::new(workout_id_raw.clone())
                .map_err(|error| corrupt("ride_plans.workout_id", error))?;
            workouts.push(HistoryWorkout {
                workout_id,
                workout_name,
            });
        }
        Ok(workouts)
    }

    fn merged_sources(&self, ride: &RideId) -> Result<MergedSources, PortError> {
        let mut from_stmt = self.conn().prepare(SELECT_MERGED_FROM).map_err(db_error)?;
        let merged_from: Vec<String> = from_stmt
            .query_map(params![ride.as_str()], |row| row.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<_, _>>()
            .map_err(db_error)?;
        let merged_from = merged_from
            .into_iter()
            .map(|raw| RideId::new(raw.clone()).map_err(|_| corrupt("ride_merges.ride_id", &raw)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut into_stmt = self.conn().prepare(SELECT_MERGED_INTO).map_err(db_error)?;
        let merged_into_raw: Option<String> = into_stmt
            .query_row(params![ride.as_str()], |row| row.get(0))
            .optional()
            .map_err(db_error)?;
        let merged_into = merged_into_raw
            .map(|raw| {
                RideId::new(raw.clone()).map_err(|_| corrupt("ride_merges.merged_into", &raw))
            })
            .transpose()?;
        Ok(MergedSources {
            merged_from,
            merged_into,
        })
    }
}
