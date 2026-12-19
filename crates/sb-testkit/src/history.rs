//! The shared `HistoryPort` contract and the in-memory double (BE-34,
//! DATA-03, Q31 = a, Q33 = a).
//!
//! [`history_port_contract`] is the suite every adapter runs against its real
//! store (the SQLite adapter calls it from `tests/history.rs`); the test at the
//! bottom runs the same suite against [`InMemoryLog`], so the double and the
//! database adapter cannot drift apart without failing a test. Every point
//! builds a fresh log so the checks do not depend on order.

use sb_domain::{
    ControlMode, DeviceId, EndedBy, InterventionKind, Metric, Millis, PlanChecksum, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    WorkoutTemplate, build_plan, starter_templates,
};
use sb_ports::{
    Finalised, HistoryPort, HistoryRange, HistoryRide, HistorySort, HistoryWorkout, MergedSources,
    PortError, RideHistoryQuery, RideLogPort, RideSyncState,
};

use crate::InMemoryLog;

impl HistoryPort for InMemoryLog {
    fn list_rides(&self, query: &RideHistoryQuery) -> Result<Vec<HistoryRide>, PortError> {
        let cutoff = query.resolved_cutoff()?;
        let mut rides: Vec<HistoryRide> = Vec::new();
        for (ride, fin) in &self.finalisations {
            if self.merges.iter().any(|merge| merge.ride_id == *ride) {
                continue;
            }
            if cutoff.is_some_and(|bound| fin.ended_at_ms < bound) {
                continue;
            }
            let header = self.headers.iter().find(|header| header.ride_id == *ride);
            let Some(header) = header else {
                return Err(PortError::Store(format!(
                    "ride {ride} is finalised without a stored header"
                )));
            };
            let plan = self
                .plans
                .iter()
                .find(|(id, _)| id == ride)
                .map(|(_, plan)| plan);
            if let Some(filter) = query.workout_id.as_deref() {
                match plan {
                    Some(plan) if plan.workout_id.as_str() == filter => {}
                    _ => continue,
                }
            }
            rides.push(HistoryRide {
                ride_id: ride.clone(),
                started_at_epoch_ms: header.started_at_epoch_ms,
                workout_id: plan.map(|plan| plan.workout_id.clone()),
                workout_name: plan.map(|plan| plan.workout_name.clone()),
                duration_ms: fin.duration_ms,
                work_kj: fin.work_kj,
                avg_power_w: fin.avg_power_w,
                sync_state: RideSyncState::LocalOnly,
                free_ride: header.free_ride,
                has_plan: plan.is_some(),
                merged_from: self.merged_from(ride),
            });
        }
        rides.sort_by(|a, b| {
            let order = a
                .started_at_epoch_ms
                .cmp(&b.started_at_epoch_ms)
                .then_with(|| a.ride_id.as_str().cmp(b.ride_id.as_str()));
            match query.sort {
                HistorySort::Newest => order.reverse(),
                HistorySort::Oldest => order,
            }
        });
        Ok(rides)
    }

    fn list_workouts(&self) -> Result<Vec<HistoryWorkout>, PortError> {
        let mut pairs: Vec<(String, String)> = Vec::new();
        for (ride, _) in &self.finalisations {
            if self.merges.iter().any(|merge| merge.ride_id == *ride) {
                continue;
            }
            if let Some((_, plan)) = self.plans.iter().find(|(id, _)| id == ride) {
                let pair = (
                    plan.workout_name.clone(),
                    plan.workout_id.as_str().to_string(),
                );
                if !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
        pairs.sort();
        pairs
            .into_iter()
            .map(|(workout_name, raw_id)| {
                let workout_id = sb_domain::WorkoutId::new(raw_id.clone())
                    .map_err(|error| PortError::Store(format!("invalid workout id: {error}")))?;
                Ok(HistoryWorkout {
                    workout_id,
                    workout_name,
                })
            })
            .collect()
    }

    fn merged_sources(&self, ride: &RideId) -> Result<MergedSources, PortError> {
        let merged_into = self
            .merges
            .iter()
            .find(|merge| merge.ride_id == *ride)
            .map(|merge| merge.merged_into.clone());
        let mut merges: Vec<&sb_ports::RideMerge> = self
            .merges
            .iter()
            .filter(|merge| merge.merged_into == *ride)
            .collect();
        merges.sort_by(|a, b| {
            a.merged_at_ms
                .cmp(&b.merged_at_ms)
                .then_with(|| a.ride_id.as_str().cmp(b.ride_id.as_str()))
        });
        Ok(MergedSources {
            merged_from: merges
                .into_iter()
                .map(|merge| merge.ride_id.clone())
                .collect(),
            merged_into,
        })
    }
}

impl InMemoryLog {
    /// The duplicates merged into `ride`, in merge order (then ride id) — the
    /// `mergedFrom` of the primary's history row (BE-41, DATA-07).
    fn merged_from(&self, ride: &RideId) -> Vec<String> {
        let mut merges: Vec<&sb_ports::RideMerge> = self
            .merges
            .iter()
            .filter(|merge| merge.merged_into == *ride)
            .collect();
        merges.sort_by(|a, b| {
            a.merged_at_ms
                .cmp(&b.merged_at_ms)
                .then_with(|| a.ride_id.as_str().cmp(b.ride_id.as_str()))
        });
        merges
            .into_iter()
            .map(|merge| merge.ride_id.as_str().to_owned())
            .collect()
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).expect("a non-empty id")
}

fn header(raw: &str, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride_id(raw),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
}

fn sample() -> Sample {
    Sample {
        seq: 1,
        at: Millis::from_millis(0),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(200)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Append one power sample and the end marker at `duration_ms`, then finalise.
fn finish<L: RideLogPort>(log: &mut L, ride: &RideId, duration_ms: i64) -> Finalised {
    log.append(ride, &[sample()]).expect("one sample");
    log.append_intervention(
        ride,
        &RideIntervention::new(
            Millis::from_millis(duration_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .expect("end marker");
    log.finalise(ride).expect("finalise")
}

fn seed_planned<L: RideLogPort>(
    log: &mut L,
    raw: &str,
    started_at_epoch_ms: u64,
    duration_ms: i64,
    template: &WorkoutTemplate,
) -> Finalised {
    let ride = ride_id(raw);
    let plan = build_plan(template, None).expect("a valid plan");
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let mut ride_header = header(raw, started_at_epoch_ms);
    ride_header.plan_checksum = Some(plan.checksum());
    log.open_planned_ride(&ride_header, &snapshot)
        .expect("a planned ride opens");
    finish(log, &ride, duration_ms)
}

fn seed_free<L: RideLogPort>(
    log: &mut L,
    raw: &str,
    started_at_epoch_ms: u64,
    duration_ms: i64,
) -> Finalised {
    let ride = ride_id(raw);
    let ride_header = header(raw, started_at_epoch_ms).with_free_ride();
    log.open_ride(&ride_header).expect("a free ride opens");
    finish(log, &ride, duration_ms)
}

/// A plan-less ride: opened without a `ride_plans` row (Q31 = a). The header
/// carries the placeholder checksum `open_ride` accepts for a non-free ride;
/// no plan is stored, so the history row has `has_plan == false`.
fn seed_planless<L: RideLogPort>(
    log: &mut L,
    raw: &str,
    started_at_epoch_ms: u64,
    duration_ms: i64,
) -> Finalised {
    let ride = ride_id(raw);
    let ride_header = header(raw, started_at_epoch_ms)
        .with_plan_checksum(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap());
    log.open_ride(&ride_header).expect("a plan-less ride opens");
    finish(log, &ride, duration_ms)
}

fn query(
    range: HistoryRange,
    cutoff_epoch_ms: Option<u64>,
    workout_id: Option<&str>,
    sort: HistorySort,
) -> RideHistoryQuery {
    RideHistoryQuery {
        range,
        cutoff_epoch_ms,
        workout_id: workout_id.map(str::to_string),
        sort,
    }
}

fn ids(rides: &[HistoryRide]) -> Vec<&str> {
    rides.iter().map(|ride| ride.ride_id.as_str()).collect()
}

/// The `HistoryPort` contract (BE-34). `fresh` returns a new, empty store that
/// implements both the ride log and the history port.
pub fn history_port_contract<L>(mut fresh: impl FnMut() -> L)
where
    L: RideLogPort + HistoryPort,
{
    const NOW_MS: u64 = 1_800_000_000_000;
    const DAY_MS: u64 = 86_400_000;
    let cutoff = NOW_MS - 30 * DAY_MS;
    let templates = starter_templates();

    // 1. An empty store lists no rides and no templates, and a Days30 query
    //    without the cutoff the use case must supply is a loud store error.
    {
        let log = fresh();
        assert!(
            log.list_rides(&query(HistoryRange::All, None, None, HistorySort::Newest))
                .unwrap()
                .is_empty()
        );
        assert!(log.list_workouts().unwrap().is_empty());
        let missing_cutoff = query(HistoryRange::Days30, None, None, HistorySort::Newest);
        let error = log
            .list_rides(&missing_cutoff)
            .expect_err("Days30 without a cutoff is refused");
        assert!(matches!(error, PortError::Store(_)));
    }

    // 2. Only finalised rides are listed; filters and sort come from the
    //    finalisation index, distinct of anything the record would recompute.
    {
        let mut log = fresh();
        // Recent planned rides on two templates; a free ride; an old planned
        // ride outside the 30-day window; an old plan-less (pre-v0.2) ride; a
        // ride that ended exactly at the cutoff (included by the inclusive
        // bound).
        let finished = [
            (
                "ride-r1",
                seed_planned(
                    &mut log,
                    "ride-r1",
                    NOW_MS - 5 * DAY_MS,
                    600_000,
                    &templates[0],
                ),
            ),
            (
                "ride-r3",
                seed_planned(&mut log, "ride-r3", NOW_MS - DAY_MS, 300_000, &templates[1]),
            ),
            (
                "ride-r2",
                seed_free(&mut log, "ride-r2", NOW_MS - 3 * DAY_MS, 120_000),
            ),
            (
                "ride-r5",
                seed_planned(
                    &mut log,
                    "ride-r5",
                    NOW_MS - 40 * DAY_MS,
                    600_000,
                    &templates[0],
                ),
            ),
            (
                "ride-r4",
                seed_planless(&mut log, "ride-r4", NOW_MS - 40 * DAY_MS + 1_000, 60_000),
            ),
            (
                "ride-r7",
                seed_planned(
                    &mut log,
                    "ride-r7",
                    cutoff - 300_000,
                    300_000,
                    &templates[1],
                ),
            ),
        ];
        // An interrupted ride (opened, never finalised) stays absent from the
        // list and its template is not offered by list_workouts.
        let unfinished = ride_id("ride-r6");
        let plan = build_plan(&templates[2], None).unwrap();
        let snapshot = RidePlanSnapshot::from_plan(&plan);
        let mut unfinished_header = header("ride-r6", NOW_MS - 2 * DAY_MS);
        unfinished_header.plan_checksum = Some(plan.checksum());
        log.open_planned_ride(&unfinished_header, &snapshot)
            .unwrap();

        let all_newest = log
            .list_rides(&query(HistoryRange::All, None, None, HistorySort::Newest))
            .unwrap();
        assert_eq!(
            ids(&all_newest),
            vec![
                "ride-r3", "ride-r2", "ride-r1", "ride-r7", "ride-r4", "ride-r5"
            ],
            "only finalised rides listed, newest first"
        );
        assert!(!ids(&all_newest).contains(&unfinished.as_str()));

        let all_oldest = log
            .list_rides(&query(HistoryRange::All, None, None, HistorySort::Oldest))
            .unwrap();
        assert_eq!(
            ids(&all_oldest),
            vec![
                "ride-r5", "ride-r4", "ride-r7", "ride-r1", "ride-r2", "ride-r3"
            ],
            "oldest first is the exact reverse order"
        );

        let days30 = log
            .list_rides(&query(
                HistoryRange::Days30,
                Some(cutoff),
                None,
                HistorySort::Newest,
            ))
            .unwrap();
        assert_eq!(
            ids(&days30),
            vec!["ride-r3", "ride-r2", "ride-r1", "ride-r7"],
            "the 30-day window excludes rides ended before the cutoff and includes the bound"
        );

        let template0 = log
            .list_rides(&query(
                HistoryRange::All,
                None,
                Some(templates[0].id.as_str()),
                HistorySort::Newest,
            ))
            .unwrap();
        assert_eq!(
            ids(&template0),
            vec!["ride-r1", "ride-r5"],
            "a template filter matches the stored workout id and excludes rides without a plan"
        );

        let template1_days30 = log
            .list_rides(&query(
                HistoryRange::Days30,
                Some(cutoff),
                Some(templates[1].id.as_str()),
                HistorySort::Newest,
            ))
            .unwrap();
        assert_eq!(ids(&template1_days30), vec!["ride-r3", "ride-r7"]);

        let by_id = |raw: &str| {
            all_newest
                .iter()
                .find(|ride| ride.ride_id.as_str() == raw)
                .unwrap_or_else(|| panic!("{raw} is listed"))
        };
        let r1 = by_id("ride-r1");
        let fin_r1 = finished
            .iter()
            .find(|(raw, _)| *raw == "ride-r1")
            .map(|(_, fin)| fin)
            .unwrap();
        assert_eq!(r1.duration_ms, fin_r1.duration_ms);
        assert_eq!(r1.work_kj, fin_r1.work_kj);
        assert_eq!(r1.avg_power_w, fin_r1.avg_power_w);
        assert_eq!(r1.avg_power_w, Some(watts(200)));
        assert_eq!(
            r1.workout_id.as_ref().map(|id| id.as_str()),
            Some(templates[0].id.as_str())
        );
        assert_eq!(r1.workout_name.as_deref(), Some(templates[0].name.as_str()));
        assert!(r1.has_plan && !r1.free_ride);
        assert_eq!(r1.sync_state, RideSyncState::LocalOnly);
        assert_eq!(r1.sync_state.word(), "localOnly");
        assert!(r1.merged_from.is_empty());

        let r2 = by_id("ride-r2");
        assert!(!r2.has_plan && r2.free_ride);
        assert_eq!(r2.workout_id, None);
        assert_eq!(r2.workout_name, None);

        let r4 = by_id("ride-r4");
        assert!(!r4.has_plan && !r4.free_ride);
        assert_eq!(r4.workout_id, None);
        assert_eq!(
            r4.workout_name, None,
            "plan-less rides carry no workout name"
        );
        assert_eq!(r4.duration_ms, 60_000);

        let workouts = log.list_workouts().unwrap();
        let mut expected_workouts = vec![
            HistoryWorkout {
                workout_id: templates[0].id.clone(),
                workout_name: templates[0].name.clone(),
            },
            HistoryWorkout {
                workout_id: templates[1].id.clone(),
                workout_name: templates[1].name.clone(),
            },
        ];
        expected_workouts.sort_by(|a, b| {
            a.workout_name
                .cmp(&b.workout_name)
                .then_with(|| a.workout_id.as_str().cmp(b.workout_id.as_str()))
        });
        assert_eq!(
            workouts, expected_workouts,
            "list_workouts is distinct over finalised rides and omits the unfinished ride's template"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_in_memory_log_passes_the_history_port_contract() {
        history_port_contract(InMemoryLog::default);
    }
}
