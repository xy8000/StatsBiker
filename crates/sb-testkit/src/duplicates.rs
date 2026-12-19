//! The shared `DuplicatesPort` contract and the in-memory double (BE-41,
//! DATA-07, Q36 = b).
//!
//! [`duplicates_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from `tests/duplicates.rs`); the
//! test at the bottom runs the same suite against [`InMemoryLog`]. The
//! in-memory double mirrors the SQLite adapter's insert-only `ride_merges`
//! rows and applies the same pure rule
//! ([`sb_ports::detect_duplicate_candidates`]) to its own evidence.

use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource,
    Watt, WorkoutTemplate, build_plan, starter_templates,
};
use sb_ports::{
    DuplicateCandidate, DuplicateEvidence, DuplicatesPort, HistoryPort, HistoryRange, HistoryRide,
    HistorySort, PortError, RideHistoryQuery, RideLogPort, RideMerge, detect_duplicate_candidates,
};

use crate::InMemoryLog;

impl DuplicatesPort for InMemoryLog {
    fn duplicate_candidates(&self) -> Result<Vec<DuplicateCandidate>, PortError> {
        let mut evidence = Vec::new();
        for (ride, row) in &self.finalisations {
            if self.merges.iter().any(|merge| merge.ride_id == *ride) {
                continue;
            }
            let header = self
                .headers
                .iter()
                .find(|header| header.ride_id == *ride)
                .ok_or_else(|| {
                    PortError::Store(format!("ride {ride} is finalised without a stored header"))
                })?;
            let mut device_ids: Vec<String> = header
                .devices
                .iter()
                .map(|device| device.device.as_str().to_owned())
                .collect();
            device_ids.sort();
            let sample_count = self
                .samples
                .iter()
                .find(|(id, _)| id == ride)
                .map_or(0, |(_, samples)| samples.len());
            evidence.push(DuplicateEvidence {
                ride_id: ride.clone(),
                started_at_epoch_ms: header.started_at_epoch_ms,
                content_hash: row.content_hash.clone(),
                device_ids,
                sample_count,
            });
        }
        Ok(detect_duplicate_candidates(&evidence))
    }

    fn merge_rides(
        &mut self,
        primary: &RideId,
        duplicate: &RideId,
        merged_at_ms: u64,
    ) -> Result<RideMerge, PortError> {
        if primary == duplicate {
            return Err(PortError::Store(format!(
                "cannot merge ride '{duplicate}' into itself"
            )));
        }
        for ride in [primary, duplicate] {
            if !self.finalised.contains(ride) {
                return Err(PortError::Store(format!(
                    "ride '{ride}' is not finalised and cannot be merged"
                )));
            }
        }
        if let Some(existing) = self.merges.iter().find(|merge| merge.ride_id == *duplicate) {
            return Err(PortError::Store(format!(
                "ride '{duplicate}' is already merged into '{}'",
                existing.merged_into
            )));
        }
        if let Some(existing) = self.merges.iter().find(|merge| merge.ride_id == *primary) {
            return Err(PortError::Store(format!(
                "ride '{primary}' is already merged into '{}'",
                existing.merged_into
            )));
        }
        if let Some(other) = self
            .merges
            .iter()
            .find(|merge| merge.merged_into == *duplicate)
        {
            return Err(PortError::Store(format!(
                "ride '{duplicate}' is the primary of an existing merge with '{}'",
                other.ride_id
            )));
        }
        let merge = RideMerge {
            ride_id: duplicate.clone(),
            merged_into: primary.clone(),
            merged_at_ms,
        };
        self.merges.push(merge.clone());
        Ok(merge)
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).expect("in range")
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).expect("a non-empty id")
}

fn devices(ids: &[&str]) -> Vec<RideDevice> {
    ids.iter()
        .map(|raw| {
            RideDevice::new(
                DeviceId::new(*raw),
                format!("Device {raw}"),
                [DeviceRole::Control, DeviceRole::Power],
            )
        })
        .collect()
}

fn header(ride: &str, started_at_epoch_ms: u64, device_ids: &[&str]) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(devices(device_ids))
    .with_free_ride()
}

fn sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// Seed one free ride with the given header, samples and end marker, then
/// finalise it.
fn seed<L: RideLogPort>(log: &mut L, header: &RideHeader, samples: &[Sample], ended_at_ms: i64) {
    let ride = header.ride_id.clone();
    log.open_ride(header).expect("open ride");
    if !samples.is_empty() {
        log.append(&ride, samples).expect("append samples");
    }
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(ended_at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .expect("end marker");
    log.finalise(&ride).expect("finalise");
}

/// Seed one planned ride on `template` with the given header, samples and end
/// marker, then finalise it.
fn seed_planned<L: RideLogPort>(
    log: &mut L,
    header: &RideHeader,
    template: &WorkoutTemplate,
    samples: &[Sample],
    ended_at_ms: i64,
) {
    let ride = header.ride_id.clone();
    let plan = build_plan(template, None).expect("a valid plan");
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let mut planned_header = header.clone();
    planned_header.free_ride = false;
    planned_header.plan_checksum = Some(plan.checksum());
    log.open_planned_ride(&planned_header, &snapshot)
        .expect("open planned ride");
    if !samples.is_empty() {
        log.append(&ride, samples).expect("append samples");
    }
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(ended_at_ms),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .expect("end marker");
    log.finalise(&ride).expect("finalise");
}

fn all_rides(log: &dyn HistoryPort) -> Vec<HistoryRide> {
    log.list_rides(&RideHistoryQuery {
        range: HistoryRange::All,
        cutoff_epoch_ms: None,
        workout_id: None,
        sort: HistorySort::Newest,
    })
    .expect("history listing")
}

/// Why a refused merge must be a loud, permanent store error.
fn assert_refused(result: Result<RideMerge, PortError>, needle: &str) {
    let error = result.expect_err("the merge must be refused");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent(), "{error:?}");
    assert!(
        error.to_string().contains(needle),
        "expected {needle:?} in {error}"
    );
}

/// The `DuplicatesPort` contract (BE-41, DATA-07). `fresh` returns a new,
/// empty store that implements the ride log, the history read port and the
/// duplicate port.
pub fn duplicates_port_contract<L>(mut fresh: impl FnMut() -> L)
where
    L: RideLogPort + HistoryPort + DuplicatesPort,
{
    const START_MS: u64 = 1_800_000_000_000;

    // 1. An empty store has no candidate.
    {
        let log = fresh();
        assert!(log.duplicate_candidates().unwrap().is_empty());
    }

    // 2. Same start and same device set with different samples:
    //    `sameStartAndDevices`; the primary is the smaller ride id.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", START_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        seed(
            &mut log,
            &header("ride-b", START_MS, &["kickr"]),
            &[sample(1, 0, 210), sample(2, 1_000, 220)],
            2_000,
        );
        let candidates = log.duplicate_candidates().unwrap();
        assert_eq!(candidates.len(), 1, "exactly one candidate pair");
        let candidate = &candidates[0];
        assert_eq!(candidate.primary_ride_id.as_str(), "ride-a");
        assert_eq!(candidate.duplicate_ride_id.as_str(), "ride-b");
        assert_eq!(candidate.reason.word(), "sameStartAndDevices");
        assert_eq!(candidate.started_at_epoch_ms, START_MS);
        assert_eq!(candidate.device_ids, vec!["kickr".to_string()]);
        assert_eq!(candidate.primary_sample_count, 1);
        assert_eq!(candidate.duplicate_sample_count, 2);
        assert!(candidate.content_hash.starts_with("fnv1a64:"));
        let primary_hash = log
            .finalisation(&ride_id("ride-a"))
            .unwrap()
            .expect("finalised")
            .content_hash;
        assert_eq!(candidate.content_hash, primary_hash);
    }

    // 3. Equal content hash with a different start: `sameContentHash`.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", START_MS, &["kickr", "hr-strap"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        seed(
            &mut log,
            &header("ride-b", START_MS + 5_000, &["kickr", "hr-strap"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        let candidates = log.duplicate_candidates().unwrap();
        assert_eq!(candidates.len(), 1, "same content, different start");
        let candidate = &candidates[0];
        assert_eq!(candidate.primary_ride_id.as_str(), "ride-a");
        assert_eq!(candidate.duplicate_ride_id.as_str(), "ride-b");
        assert_eq!(candidate.reason.word(), "sameContentHash");
        assert_eq!(
            candidate.started_at_epoch_ms, START_MS,
            "the candidate names the primary's start"
        );
        assert_eq!(
            candidate.device_ids,
            vec!["hr-strap".to_string(), "kickr".to_string()],
            "the device ids are the primary's, sorted"
        );
        let hash_a = log
            .finalisation(&ride_id("ride-a"))
            .unwrap()
            .unwrap()
            .content_hash;
        let hash_b = log
            .finalisation(&ride_id("ride-b"))
            .unwrap()
            .unwrap()
            .content_hash;
        assert_eq!(hash_a, hash_b, "equal stored content hash");
        assert_eq!(candidate.content_hash, hash_a);
    }

    // 4. Same start but a different device set (and different content) is not
    //    a candidate.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", START_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        seed(
            &mut log,
            &header("ride-b", START_MS, &["kickr", "hr-strap"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        assert!(
            log.duplicate_candidates().unwrap().is_empty(),
            "same start with a different device set is not a duplicate"
        );
    }

    // 5. Only finalised rides are compared: an unfinished ride with the same
    //    start and devices is not a candidate.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", START_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        let unfinished = ride_id("ride-b");
        log.open_ride(&header("ride-b", START_MS, &["kickr"]))
            .unwrap();
        log.append(&unfinished, &[sample(1, 0, 200)]).unwrap();
        assert!(log.duplicate_candidates().unwrap().is_empty());
    }

    // 6. Merge keeps both raw logs byte-identical, hides the duplicate from
    //    history, names it on the primary and refuses a second merge.
    {
        let mut log = fresh();
        let primary = ride_id("ride-a");
        let duplicate = ride_id("ride-b");
        seed(
            &mut log,
            &header("ride-a", START_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        seed(
            &mut log,
            &header("ride-b", START_MS, &["kickr"]),
            &[sample(1, 0, 210), sample(2, 1_000, 220)],
            2_000,
        );
        let primary_record = log.read_record(&primary).unwrap().expect("stored");
        let duplicate_record = log.read_record(&duplicate).unwrap().expect("stored");
        let duplicate_samples = log.read(&duplicate).unwrap();
        let duplicate_finalisation = log.finalisation(&duplicate).unwrap().expect("finalised");

        let merge = log
            .merge_rides(&primary, &duplicate, 5_000_000)
            .expect("merge the pair");
        assert_eq!(merge.ride_id, duplicate);
        assert_eq!(merge.merged_into, primary);
        assert_eq!(merge.merged_at_ms, 5_000_000);

        assert_eq!(
            log.read_record(&primary).unwrap().expect("stored"),
            primary_record,
            "the primary record is untouched"
        );
        assert_eq!(
            log.read_record(&duplicate).unwrap().expect("stored"),
            duplicate_record,
            "the duplicate record is untouched — no delete, copy or resample"
        );
        assert_eq!(
            log.read(&duplicate).unwrap(),
            duplicate_samples,
            "the duplicate's raw samples are byte-identical"
        );
        assert_eq!(
            log.finalisation(&duplicate).unwrap().expect("finalised"),
            duplicate_finalisation,
            "the duplicate stays addressable by id"
        );

        let rides = all_rides(&log);
        assert_eq!(rides.len(), 1, "history shows one row for the pair");
        assert_eq!(rides[0].ride_id, primary);
        assert_eq!(
            rides[0].merged_from,
            vec![duplicate.as_str().to_owned()],
            "the primary names the duplicate in mergedFrom"
        );

        let primary_sources = log.merged_sources(&primary).unwrap();
        assert_eq!(primary_sources.merged_from, vec![duplicate.clone()]);
        assert_eq!(primary_sources.merged_into, None);
        let duplicate_sources = log.merged_sources(&duplicate).unwrap();
        assert!(duplicate_sources.merged_from.is_empty());
        assert_eq!(duplicate_sources.merged_into, Some(primary.clone()));
        assert_eq!(
            log.merged_sources(&ride_id("ride-unknown")).unwrap(),
            sb_ports::MergedSources::default(),
            "an unmerged ride answers the empty value"
        );

        assert!(
            log.duplicate_candidates().unwrap().is_empty(),
            "a merged duplicate is not a candidate again"
        );
        assert_refused(
            log.merge_rides(&primary, &duplicate, 6_000_000),
            "already merged",
        );
        assert_eq!(
            log.merged_sources(&primary).unwrap(),
            primary_sources,
            "the refused second merge wrote nothing"
        );
    }

    // 7. Merge refusals: self, unknown, unfinalised, a duplicate as primary,
    //    merging into a duplicate.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", START_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        seed(
            &mut log,
            &header("ride-a-copy", START_MS + 9_000, &["kickr"]),
            &[sample(1, 0, 200)],
            1_000,
        );
        let unfinished = ride_id("ride-open");
        log.open_ride(&header("ride-open", START_MS + 20_000, &["kickr"]))
            .unwrap();
        let a = ride_id("ride-a");
        let copy = ride_id("ride-a-copy");

        assert_refused(log.merge_rides(&a, &a, 1), "into itself");
        assert_refused(
            log.merge_rides(&a, &ride_id("ride-missing"), 1),
            "not finalised",
        );
        assert_refused(log.merge_rides(&a, &unfinished, 1), "not finalised");
        assert_refused(log.merge_rides(&unfinished, &a, 1), "not finalised");

        log.merge_rides(&a, &copy, 2_000).expect("merge the pair");
        assert_refused(log.merge_rides(&copy, &a, 3_000), "already merged");
        assert_refused(log.merge_rides(&copy, &a, 3_000), "already merged");
    }

    // 8. A duplicate's template is hidden from the template chip; a merge of
    //    two distinct templates removes only the hidden ride's template.
    {
        let templates = starter_templates();
        let mut log = fresh();
        seed_planned(
            &mut log,
            &header("ride-p-a", START_MS, &["kickr"]),
            &templates[0],
            &[sample(1, 0, 200)],
            1_000,
        );
        seed_planned(
            &mut log,
            &header("ride-p-b", START_MS, &["kickr"]),
            &templates[1],
            &[sample(1, 0, 230)],
            900,
        );
        let workouts = log.list_workouts().unwrap();
        assert_eq!(
            workouts.len(),
            2,
            "both templates are offered before the merge"
        );

        log.merge_rides(&ride_id("ride-p-a"), &ride_id("ride-p-b"), 4_000)
            .expect("merge the planned pair");
        let workouts = log.list_workouts().unwrap();
        assert_eq!(
            workouts.len(),
            1,
            "the merged duplicate's template is not offered"
        );
        assert_eq!(workouts[0].workout_id, templates[0].id);
        let rides = all_rides(&log);
        assert_eq!(rides.len(), 1);
        assert_eq!(rides[0].merged_from, vec!["ride-p-b".to_string()]);
    }
}

#[test]
fn the_in_memory_double_passes_the_duplicates_port_contract() {
    duplicates_port_contract(InMemoryLog::default);
}
