//! The shared `RetentionPort` contract and the in-memory double (BE-42,
//! DATA-09, NFR-15, Q29 = a, Q30 = a).
//!
//! [`retention_port_contract`] is the suite every adapter runs against its
//! real store (the SQLite adapter calls it from `tests/retention.rs`); the
//! test at the bottom runs the same suite against [`InMemoryLog`]. The
//! in-memory double mirrors the SQLite adapter's insert-only `ride_deletions`
//! tombstones and removes a deleted ride's rows across every one of its ride
//! tables in one step.

use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource,
    SyncConflictReason, Watt, WorkoutTemplate, build_plan, months_before_epoch_ms,
    starter_templates,
};
use sb_ports::{
    DeletionReason, DuplicatesPort, HistoryPort, HistoryRange, HistoryRide, HistorySort, PortError,
    RetentionPolicy, RetentionPort, RetentionPreview, RetentionPreviewQuery, RideDeletion,
    RideHistoryQuery, RideLogPort, SyncActor, SyncAuditEntry, SyncConflictField, SyncDestination,
    SyncQueuePort,
};

use crate::InMemoryLog;

impl RetentionPort for InMemoryLog {
    fn retention_preview(
        &self,
        query: &RetentionPreviewQuery,
    ) -> Result<RetentionPreview, PortError> {
        let Some(cutoff) = query.resolved_cutoff()? else {
            return Ok(RetentionPreview {
                policy: query.policy,
                eligible: Vec::new(),
            });
        };
        let mut rows: Vec<(u64, &RideId)> = self
            .finalisations
            .iter()
            .filter(|(ride, fin)| {
                fin.ended_at_ms < cutoff
                    && !self
                        .deletions
                        .iter()
                        .any(|deletion| deletion.ride_id == *ride)
            })
            .map(|(ride, fin)| (fin.ended_at_ms, ride))
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.as_str().cmp(b.1.as_str())));
        Ok(RetentionPreview {
            policy: query.policy,
            eligible: rows.into_iter().map(|(_, ride)| ride.clone()).collect(),
        })
    }

    fn delete_ride(
        &mut self,
        ride: &RideId,
        confirmed: bool,
        reason: DeletionReason,
        deleted_at_ms: u64,
    ) -> Result<RideDeletion, PortError> {
        if !confirmed {
            return Err(PortError::Store(format!(
                "delete_ride refused: ride '{ride}' is deleted only after the explicit confirmation"
            )));
        }
        if let Some(existing) = self
            .deletions
            .iter()
            .find(|deletion| deletion.ride_id == *ride)
        {
            return Err(PortError::Store(format!(
                "ride '{ride}' was already deleted at {} and cannot be deleted twice",
                existing.deleted_at_ms
            )));
        }
        let Some(record) = self.read_record(ride)? else {
            return Err(PortError::Store(format!(
                "ride '{ride}' is not stored and cannot be deleted"
            )));
        };
        let content_hash = sb_domain::content_hash(&record);
        // Every ride table of the double, in one step: the tombstone lands
        // only when the whole deletion can run. The ride's working sync rows
        // (queue, state, conflicts) go with it; the audit rows stay (BE-67).
        self.rides.retain(|id| id != ride);
        self.sync.clear_ride_rows(ride);
        self.finalised.retain(|id| id != ride);
        self.headers.retain(|header| header.ride_id != *ride);
        self.interventions.retain(|(id, _)| id != ride);
        self.samples.retain(|(id, _)| id != ride);
        self.gaps.retain(|(id, _)| id != ride);
        self.connection_entries.retain(|(id, _)| id != ride);
        self.plans.retain(|(id, _)| id != ride);
        self.finalisations.retain(|(id, _)| id != ride);
        self.hr_zone_times.retain(|(id, _)| id != ride);
        self.merges
            .retain(|merge| merge.ride_id != *ride && merge.merged_into != *ride);
        let deletion = RideDeletion {
            ride_id: ride.clone(),
            deleted_at_ms,
            reason,
            content_hash,
        };
        self.deletions.push(deletion.clone());
        Ok(deletion)
    }

    fn ride_deletion(&self, ride: &RideId) -> Result<Option<RideDeletion>, PortError> {
        Ok(self
            .deletions
            .iter()
            .find(|deletion| deletion.ride_id == *ride)
            .cloned())
    }

    /// The double models no cluster replication tombstones, so there is
    /// nothing to prune (Q60).
    fn prune_replication_tombstones(
        &mut self,
        _cutoff_epoch_ms: Option<u64>,
    ) -> Result<u32, PortError> {
        Ok(0)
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

/// Seed one planned ride on `template` and finalise it.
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

fn preview_query(policy: RetentionPolicy, cutoff_epoch_ms: Option<u64>) -> RetentionPreviewQuery {
    RetentionPreviewQuery {
        policy,
        cutoff_epoch_ms,
    }
}

fn eligible_ids(preview: &RetentionPreview) -> Vec<&str> {
    preview.eligible.iter().map(|ride| ride.as_str()).collect()
}

/// Why a refused delete must be a loud, permanent store error.
fn assert_refused<T: std::fmt::Debug>(result: Result<T, PortError>, needle: &str) {
    let error = result.expect_err("the delete must be refused");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent(), "{error:?}");
    assert!(
        error.to_string().contains(needle),
        "expected {needle:?} in {error}"
    );
}

/// The `RetentionPort` contract (BE-42, DATA-09, NFR-15; BE-67, SYNC-13).
/// `fresh` returns a new, empty store that implements the ride log, the
/// history read port, the duplicates port, the retention port and the sync
/// queue/state port — the one store the confirmed delete cleans in one step.
pub fn retention_port_contract<L>(mut fresh: impl FnMut() -> L)
where
    L: RideLogPort + HistoryPort + DuplicatesPort + RetentionPort + SyncQueuePort,
{
    const NOW_MS: u64 = 1_800_000_000_000;
    const DAY_MS: u64 = 86_400_000;

    // 1. An empty store: keepForever counts 0 without a cutoff, a months
    //    policy without the use case's cutoff is a loud store error, and with
    //    a cutoff an empty store has no eligible ride.
    {
        let log = fresh();
        let keep = log
            .retention_preview(&preview_query(RetentionPolicy::KeepForever, None))
            .expect("keepForever preview");
        assert_eq!(keep.policy, RetentionPolicy::KeepForever);
        assert_eq!(keep.ride_count(), 0);
        assert!(keep.eligible.is_empty());

        let error = log
            .retention_preview(&preview_query(RetentionPolicy::Months12, None))
            .expect_err("a months policy without a cutoff is refused");
        assert!(matches!(error, PortError::Store(_)), "got {error:?}");
        assert!(error.is_permanent());
        assert!(error.to_string().contains("cutoff"), "{error}");

        let cutoff = months_before_epoch_ms(NOW_MS, 12);
        assert_eq!(
            log.retention_preview(&preview_query(RetentionPolicy::Months12, Some(cutoff)))
                .expect("empty months12 preview")
                .ride_count(),
            0
        );
        assert_eq!(
            log.ride_deletion(&ride_id("ride-unknown")).unwrap(),
            None,
            "an unknown ride has no tombstone"
        );
    }

    // 2. The preview counts finalised rides whose stored wall-clock end lies
    //    strictly before the cutoff: the 13-month-old ride is eligible for
    //    12 months, the 5-month-old one is not; 6 months counts the 13- and
    //    the 8.5-month-old rides; the default counts none; an unfinished old
    //    ride is never counted.
    {
        let mut log = fresh();
        // 13 months old (about 396 days), ended 60 s after its start.
        seed(
            &mut log,
            &header("ride-13m", NOW_MS - 396 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        // About 8.5 months old (260 days).
        seed(
            &mut log,
            &header("ride-8m", NOW_MS - 260 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 205)],
            60_000,
        );
        // 5 months old (about 152 days).
        seed(
            &mut log,
            &header("ride-5m", NOW_MS - 152 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 210)],
            60_000,
        );
        // An old ride that was never finalised: not eligible.
        let unfinished = ride_id("ride-open-old");
        log.open_ride(&header("ride-open-old", NOW_MS - 500 * DAY_MS, &["kickr"]))
            .unwrap();
        log.append(&unfinished, &[sample(1, 0, 220)]).unwrap();

        let keep = log
            .retention_preview(&preview_query(RetentionPolicy::KeepForever, None))
            .unwrap();
        assert_eq!(
            keep.ride_count(),
            0,
            "NFR-15: keepForever makes no ride eligible"
        );
        assert!(keep.eligible.is_empty());

        let cutoff12 = months_before_epoch_ms(NOW_MS, 12);
        let months12 = log
            .retention_preview(&preview_query(RetentionPolicy::Months12, Some(cutoff12)))
            .unwrap();
        assert_eq!(months12.policy, RetentionPolicy::Months12);
        assert_eq!(
            eligible_ids(&months12),
            vec!["ride-13m"],
            "only the ride older than 12 months is counted; the unfinished one is not"
        );
        assert_eq!(months12.ride_count(), 1);

        let cutoff6 = months_before_epoch_ms(NOW_MS, 6);
        let months6 = log
            .retention_preview(&preview_query(RetentionPolicy::Months6, Some(cutoff6)))
            .unwrap();
        assert_eq!(months6.policy, RetentionPolicy::Months6);
        assert_eq!(
            eligible_ids(&months6),
            vec!["ride-13m", "ride-8m"],
            "the 13- and 8.5-month-old rides are older than 6 months, oldest first; the 5-month-old one is not"
        );

        // NFR-15: previewing never deletes anything.
        let rides = all_rides(&log);
        assert_eq!(rides.len(), 3, "the preview deleted nothing");
        assert_eq!(log.ride_deletion(&ride_id("ride-13m")).unwrap(), None);
    }

    // 3. The cutoff is a strict bound: a ride ending exactly at the cutoff
    //    instant is not older than the window; one millisecond earlier is.
    {
        let mut log = fresh();
        let cutoff = NOW_MS - 100 * DAY_MS;
        // ride-at ends at exactly `cutoff`: started 60 s earlier, runs 60 s.
        seed(
            &mut log,
            &header("ride-at", cutoff - 60_000, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        // ride-before ends one millisecond earlier.
        seed(
            &mut log,
            &header("ride-before", cutoff - 60_001, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        let preview = log
            .retention_preview(&preview_query(RetentionPolicy::Months12, Some(cutoff)))
            .unwrap();
        assert_eq!(
            eligible_ids(&preview),
            vec!["ride-before"],
            "strictly older than the cutoff"
        );
    }

    // 4. An unconfirmed delete is refused and changes nothing.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", NOW_MS - 10 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        let before = log
            .read_record(&ride_id("ride-a"))
            .unwrap()
            .expect("stored");
        let fin_before = log.finalisation(&ride_id("ride-a")).unwrap();
        assert_refused(
            log.delete_ride(&ride_id("ride-a"), false, DeletionReason::Athlete, NOW_MS),
            "confirmation",
        );
        assert_eq!(
            log.read_record(&ride_id("ride-a"))
                .unwrap()
                .expect("stored"),
            before,
            "an unconfirmed delete changes nothing"
        );
        assert_eq!(log.finalisation(&ride_id("ride-a")).unwrap(), fin_before);
        assert_eq!(log.ride_deletion(&ride_id("ride-a")).unwrap(), None);
        assert_eq!(all_rides(&log).len(), 1);
    }

    // 5. A confirmed delete removes the ride from history, the record reader
    //    (detail and export), the finalisation index and the preview, leaves
    //    its tombstone and every other ride intact, and refuses a second
    //    delete of the same ride or a delete of an unknown one.
    {
        let templates = starter_templates();
        let mut log = fresh();
        seed_planned(
            &mut log,
            &header("ride-a", NOW_MS - 400 * DAY_MS, &["kickr"]),
            &templates[0],
            &[sample(1, 0, 200)],
            60_000,
        );
        seed_planned(
            &mut log,
            &header("ride-b", NOW_MS - 10 * DAY_MS, &["kickr"]),
            &templates[1],
            &[sample(1, 0, 230)],
            60_000,
        );
        let ride_a = ride_id("ride-a");
        let ride_b = ride_id("ride-b");
        let fin_a = log.finalisation(&ride_a).unwrap().expect("finalised");
        let record_b = log.read_record(&ride_b).unwrap().expect("stored");
        let samples_b = log.read(&ride_b).unwrap();
        let fin_b = log.finalisation(&ride_b).unwrap().expect("finalised");

        let deletion = log
            .delete_ride(&ride_a, true, DeletionReason::Athlete, NOW_MS)
            .expect("the confirmed delete succeeds");
        assert_eq!(deletion.ride_id, ride_a);
        assert_eq!(deletion.deleted_at_ms, NOW_MS);
        assert_eq!(deletion.reason, DeletionReason::Athlete);
        assert_eq!(deletion.reason.word(), "athlete");
        assert_eq!(
            deletion.content_hash, fin_a.content_hash,
            "the tombstone keeps the content hash of the deleted ride"
        );
        assert_eq!(
            log.ride_deletion(&ride_a).unwrap(),
            Some(deletion.clone()),
            "the tombstone outlives the rows"
        );

        // Gone from every read: history, templates, detail/export, finalisation,
        // HR-zone times, merges and the preview.
        let rides = all_rides(&log);
        assert_eq!(rides.len(), 1, "history shows only the other ride");
        assert_eq!(rides[0].ride_id, ride_b);
        let workouts = log.list_workouts().unwrap();
        assert_eq!(
            workouts.len(),
            1,
            "the deleted ride's template is no longer offered"
        );
        assert_eq!(workouts[0].workout_id, templates[1].id);
        assert_eq!(log.finalisation(&ride_a).unwrap(), None);
        assert_eq!(log.read_record(&ride_a).unwrap(), None);
        assert!(log.read(&ride_a).unwrap().is_empty());
        assert!(log.hr_zone_times(&ride_a).unwrap().is_empty());
        assert_eq!(
            log.merged_sources(&ride_a).unwrap(),
            sb_ports::MergedSources::default()
        );
        let cutoff12 = months_before_epoch_ms(NOW_MS, 12);
        assert_eq!(
            log.retention_preview(&preview_query(RetentionPolicy::Months12, Some(cutoff12)))
                .unwrap()
                .ride_count(),
            0,
            "a deleted ride is not counted again"
        );

        // Every other ride is untouched.
        assert_eq!(log.read_record(&ride_b).unwrap().expect("stored"), record_b);
        assert_eq!(log.read(&ride_b).unwrap(), samples_b);
        assert_eq!(log.finalisation(&ride_b).unwrap(), Some(fin_b));

        // A second delete is refused and leaves the tombstone as it was.
        assert_refused(
            log.delete_ride(&ride_a, true, DeletionReason::Athlete, NOW_MS + 1),
            "already deleted",
        );
        assert_eq!(
            log.ride_deletion(&ride_a).unwrap(),
            Some(deletion),
            "the refused second delete wrote nothing"
        );
        assert_refused(
            log.delete_ride(
                &ride_id("ride-missing"),
                true,
                DeletionReason::Athlete,
                NOW_MS,
            ),
            "not stored",
        );
    }

    // 6. A retention-reason delete is stored with its reason word.
    {
        let mut log = fresh();
        seed(
            &mut log,
            &header("ride-a", NOW_MS - 400 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        let deletion = log
            .delete_ride(&ride_id("ride-a"), true, DeletionReason::Retention, NOW_MS)
            .expect("the retention delete succeeds");
        assert_eq!(deletion.reason, DeletionReason::Retention);
        assert_eq!(deletion.reason.word(), "retention");
        assert_eq!(
            log.ride_deletion(&ride_id("ride-a")).unwrap(),
            Some(deletion)
        );
    }

    // 7. Merge rows naming the ride on either side go with it: deleting the
    //    duplicate frees the primary, deleting the primary re-lists the
    //    duplicate as a ride of its own.
    {
        let mut log = fresh();
        let start = NOW_MS - 20 * DAY_MS;
        seed(
            &mut log,
            &header("ride-primary", start, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        seed(
            &mut log,
            &header("ride-dup", start, &["kickr"]),
            &[sample(1, 0, 210)],
            60_000,
        );
        let primary = ride_id("ride-primary");
        let duplicate = ride_id("ride-dup");
        log.merge_rides(&primary, &duplicate, NOW_MS - 1_000)
            .expect("merge the pair");
        // Deleting the duplicate leaves the primary listed without mergedFrom.
        log.delete_ride(&duplicate, true, DeletionReason::Athlete, NOW_MS)
            .expect("delete the merged duplicate");
        let rides = all_rides(&log);
        assert_eq!(rides.len(), 1);
        assert_eq!(rides[0].ride_id, primary);
        assert!(
            rides[0].merged_from.is_empty(),
            "the merge row naming the deleted duplicate is gone"
        );
        assert_eq!(
            log.merged_sources(&primary).unwrap(),
            sb_ports::MergedSources::default()
        );
        assert!(log.ride_deletion(&duplicate).unwrap().is_some());

        // A fresh pair: deleting the primary re-lists the duplicate.
        seed(
            &mut log,
            &header("ride-primary-2", start, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        seed(
            &mut log,
            &header("ride-dup-2", start, &["kickr"]),
            &[sample(1, 0, 220)],
            60_000,
        );
        let primary2 = ride_id("ride-primary-2");
        let duplicate2 = ride_id("ride-dup-2");
        log.merge_rides(&primary2, &duplicate2, NOW_MS - 1_000)
            .expect("merge the second pair");
        log.delete_ride(&primary2, true, DeletionReason::Athlete, NOW_MS)
            .expect("delete the primary");
        let rides = all_rides(&log);
        let listed: Vec<&str> = rides.iter().map(|ride| ride.ride_id.as_str()).collect();
        assert!(
            listed.contains(&"ride-dup-2"),
            "the duplicate is listed again"
        );
        let re_listed = rides
            .iter()
            .find(|ride| ride.ride_id == duplicate2)
            .expect("listed");
        assert!(re_listed.merged_from.is_empty());
        assert_eq!(
            log.merged_sources(&duplicate2).unwrap(),
            sb_ports::MergedSources::default(),
            "the merge row naming the deleted primary is gone"
        );
    }

    // 8. An unfinished ride can be deleted too: it stops being offered by
    //    `unfinished_ride` and its record is gone.
    {
        let mut log = fresh();
        let open = ride_id("ride-open");
        log.open_ride(&header("ride-open", NOW_MS - 5 * DAY_MS, &["kickr"]))
            .unwrap();
        log.append(&open, &[sample(1, 0, 200)]).unwrap();
        assert_eq!(log.unfinished_ride().unwrap(), Some(open.clone()));
        let deletion = log
            .delete_ride(&open, true, DeletionReason::Athlete, NOW_MS)
            .expect("delete the unfinished ride");
        assert!(deletion.content_hash.starts_with("fnv1a64:"));
        assert_eq!(log.unfinished_ride().unwrap(), None);
        assert_eq!(log.read_record(&open).unwrap(), None);
        assert!(all_rides(&log).is_empty());
    }

    // 9. A confirmed delete also clears the ride's working sync rows in the
    //    same step (BE-67, SYNC-13, ADR-0023): a queued ride loses its queue
    //    and state row, a conflicted ride loses its state, conflict row and
    //    insert-only field evidence, no due read lists either afterwards, the
    //    tombstone stays and the append-only audit rows remain.
    {
        const DESTINATION: SyncDestination = SyncDestination::Intervals;
        let now = i64::try_from(NOW_MS).unwrap();
        let mut log = fresh();

        let queued = ride_id("ride-queued-sync");
        seed(
            &mut log,
            &header("ride-queued-sync", NOW_MS - 10 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 200)],
            60_000,
        );
        log.enqueue(&queued, DESTINATION, now - 1_000, "fnv1a64:queued")
            .unwrap();
        log.audit_append(&SyncAuditEntry {
            ride_id: Some(queued.clone()),
            at_ms: now,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "queue".to_string(),
            outcome: "queued".to_string(),
            http_status: None,
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();

        let conflicted = ride_id("ride-conflict-sync");
        seed(
            &mut log,
            &header("ride-conflict-sync", NOW_MS - 10 * DAY_MS, &["kickr"]),
            &[sample(1, 0, 210)],
            60_000,
        );
        log.record_conflict(
            &conflicted,
            DESTINATION,
            SyncConflictReason::RemoteEdited,
            &[SyncConflictField {
                field: "name".to_string(),
                local_value: "Sweet Spot".to_string(),
                remote_value: "Sweet Spot (edited)".to_string(),
            }],
            now,
        )
        .unwrap();
        log.audit_append(&SyncAuditEntry {
            ride_id: Some(conflicted.clone()),
            at_ms: now,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "conflict".to_string(),
            outcome: "remoteEdited".to_string(),
            http_status: Some(200),
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .unwrap();

        assert!(log.queue_row(&queued, DESTINATION).unwrap().is_some());
        assert!(log.ride_state(&queued, DESTINATION).unwrap().is_some());
        assert!(log.conflict(&conflicted, DESTINATION).unwrap().is_some());
        assert!(log.ride_state(&conflicted, DESTINATION).unwrap().is_some());

        log.delete_ride(&queued, true, DeletionReason::Athlete, NOW_MS)
            .expect("delete the queued ride");
        assert_eq!(log.queue_row(&queued, DESTINATION).unwrap(), None);
        assert_eq!(log.ride_state(&queued, DESTINATION).unwrap(), None);
        assert!(log.ride_deletion(&queued).unwrap().is_some());
        assert!(
            !log.due(DESTINATION, now + 3_600_000)
                .unwrap()
                .iter()
                .any(|job| job.ride_id == queued),
            "a deleted ride is never due again"
        );

        log.delete_ride(&conflicted, true, DeletionReason::Athlete, NOW_MS)
            .expect("delete the conflicted ride");
        assert_eq!(log.queue_row(&conflicted, DESTINATION).unwrap(), None);
        assert_eq!(log.ride_state(&conflicted, DESTINATION).unwrap(), None);
        assert_eq!(log.conflict(&conflicted, DESTINATION).unwrap(), None);
        assert!(log.ride_deletion(&conflicted).unwrap().is_some());
        assert_eq!(log.pending_count(DESTINATION).unwrap(), 0);

        // The audit rows are the ride's sync history and stay; no other ride
        // is touched.
        let queued_audit = log.audit_read(Some(&queued)).unwrap();
        assert_eq!(queued_audit.total_count, 2);
        assert_eq!(queued_audit.entries.len(), 1);
        assert_eq!(queued_audit.entries[0].event, "queue");
        let conflict_audit = log.audit_read(Some(&conflicted)).unwrap();
        assert_eq!(conflict_audit.entries.len(), 1);
        assert_eq!(conflict_audit.entries[0].event, "conflict");
    }
}

#[test]
fn the_in_memory_double_passes_the_retention_port_contract() {
    retention_port_contract(InMemoryLog::default);
}
