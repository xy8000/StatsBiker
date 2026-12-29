//! SYNC-08 §6 (issue 419 BE) — the batch manual sync `sync_rides` over the
//! testkit doubles.
//!
//! The fachliche rules this file secures:
//!
//! * the batch queues **only** the selected rides, at every outbound
//!   destination whose `ride upload` is on, with one queue row, the `queued`
//!   state row and one audit row (`rideUpload` / `queue` / `queued`, actor
//!   `manual`) per ride and destination;
//! * a `failed` ride is reset for repair (`attempts = 0`, no wait) and audited
//!   `repair` / `queued` with actor `manual` — no upload happens here;
//! * a `pending` ride stays queued without a second row or audit row;
//! * `synced`, `conflict` and merged rides are skipped with `alreadySynced`,
//!   `conflict` and `merged`; an unknown or tombstoned ride is skipped
//!   `notFound` and is never queued;
//! * no outbound `ride upload` on stops the batch with `switchOff`; no usable
//!   credential stops it with `authRejected` — `queued: 0`, nothing written;
//! * duplicate ids collapse to one queue row and one audit row and a ride
//!   queued at two destinations is counted once.

use sb_app::{AppError, CREDENTIAL_REFERENCE, SyncRidesOutcome, SyncRidesPorts, sync_rides};
use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_QUEUE, AUDIT_EVENT_REPAIR, AUDIT_OUTCOME_QUEUED,
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncBatchSkip,
    SyncBatchStop, SyncConflictReason, SyncState, Watt,
};
use sb_ports::{
    DeletionReason, DuplicatesPort, RetentionPort, RideLogPort, Secret, SecretPort, SyncActor,
    SyncCredentialsPort, SyncDestination, SyncFailure, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort,
};
use sb_testkit::{
    InMemoryLog, InMemorySecrets, InMemorySyncCredentials, InMemorySyncQueue, InMemorySyncSwitches,
};

const NOW_MS: i64 = 1_800_000_000_000;
const START_MS: u64 = 1_797_444_000_000;
const DUMMY_KEY: &str = "test-key-not-real";
const INTERVALS: SyncDestination = SyncDestination::Intervals;
const STRAVA: SyncDestination = SyncDestination::Strava;

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::Cadence],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// A finalised free ride starting at `start_ms`; `power_w` makes the stored
/// content distinct.
fn seed_free_ride(log: &mut InMemoryLog, id: &str, start_ms: u64, power_w: u16) -> RideId {
    let ride = RideId::new(id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        start_ms,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![device()])
    .with_free_ride();
    log.open_ride(&header).unwrap();
    log.append(&ride, &[sample(1, 0, power_w), sample(2, 1_000, power_w)])
        .unwrap();
    log.append_intervention(
        &ride,
        &RideIntervention::new(
            Millis::from_millis(2_000),
            0,
            InterventionKind::EndedBy(EndedBy::Athlete),
        ),
    )
    .unwrap();
    log.finalise(&ride).unwrap();
    ride
}

/// Everything one batch-sync scenario needs: the ride log, the separate sync
/// queue double, the switches, the credential records, the keystore.
struct Harness {
    log: InMemoryLog,
    queue: InMemorySyncQueue,
    switches: InMemorySyncSwitches,
    records: InMemorySyncCredentials,
    secrets: InMemorySecrets,
}

impl Harness {
    /// `ride upload` on at Intervals.icu with a saved, readable credential —
    /// the configured destination most scenarios start from.
    fn ready() -> Self {
        let mut harness = Self {
            log: InMemoryLog::default(),
            queue: InMemorySyncQueue::new(),
            switches: InMemorySyncSwitches::new(),
            records: InMemorySyncCredentials::new(),
            secrets: InMemorySecrets::new(),
        };
        harness.enable(INTERVALS);
        harness
    }

    fn enable(&mut self, destination: SyncDestination) {
        let reference = sb_app::credential_reference(destination);
        self.switches
            .set_sync_switch(destination, SyncSwitchKind::RideUpload, true)
            .unwrap();
        self.records
            .save_credential_record(destination, &reference, "7f2a", 1)
            .unwrap();
        self.secrets
            .store(&reference, &Secret::new(DUMMY_KEY))
            .unwrap();
    }

    fn sync(&mut self, ids: &[&str]) -> Result<SyncRidesOutcome, AppError> {
        let ids: Vec<String> = ids.iter().map(|id| (*id).to_string()).collect();
        let ports = SyncRidesPorts {
            log: &self.log,
            history: &self.log,
            switches: &self.switches,
            records: &self.records,
            secrets: &self.secrets,
            queue: &mut self.queue,
        };
        sync_rides(ports, &ids, NOW_MS)
    }

    fn audit_for(&self, ride: &RideId) -> Vec<sb_ports::SyncAuditEntry> {
        self.queue.audit_read(Some(ride)).unwrap().entries
    }
}

/// SYNC-08 §6: `sync_rides` queues only the selected rides — one queue row,
/// the `queued` state row and one audit row (`queue` / `queued`, actor
/// `manual`) per ride — and leaves an unselected ride untouched.
#[test]
fn sync08_the_batch_sync_queues_only_the_selected_rides_with_a_manual_audit_row() {
    let mut harness = Harness::ready();
    let r1 = seed_free_ride(&mut harness.log, "ride-1", START_MS, 210);
    let r2 = seed_free_ride(&mut harness.log, "ride-2", START_MS + 60_000, 220);
    let r3 = seed_free_ride(&mut harness.log, "ride-3", START_MS + 120_000, 230);

    let outcome = harness
        .sync(&["ride-1", "ride-2"])
        .expect("the batch sync queues the selection");

    assert_eq!(outcome.queued, 2);
    assert!(outcome.skipped.is_empty());
    assert_eq!(outcome.stop, None);
    for (ride, start) in [(&r1, START_MS), (&r2, START_MS + 60_000)] {
        let job = harness
            .queue
            .queue_row(ride, INTERVALS)
            .unwrap()
            .expect("the ride is queued");
        assert_eq!(job.state, SyncState::Queued);
        assert_eq!(job.attempts, 0);
        assert_eq!(job.next_attempt_at_ms, None);
        assert_eq!(job.queued_at_ms, start as i64, "the ride's own start time");
        assert_eq!(
            harness
                .queue
                .ride_state(ride, INTERVALS)
                .unwrap()
                .map(|state| state.state),
            Some(SyncState::Queued)
        );
        let audit = harness.audit_for(ride);
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].category, AUDIT_CATEGORY_RIDE_UPLOAD);
        assert_eq!(audit[0].event, AUDIT_EVENT_QUEUE);
        assert_eq!(audit[0].outcome, AUDIT_OUTCOME_QUEUED);
        assert_eq!(audit[0].actor, SyncActor::Manual);
        assert_eq!(audit[0].at_ms, NOW_MS);
        assert_eq!(audit[0].destination, INTERVALS);
    }
    assert_eq!(
        harness.queue.queue_row(&r3, INTERVALS).unwrap(),
        None,
        "an unselected ride is never queued"
    );
    assert_eq!(harness.queue.ride_state(&r3, INTERVALS).unwrap(), None);
    assert!(harness.audit_for(&r3).is_empty());
}

/// SYNC-08 §6: a `failed` ride is reset for repair — `attempts = 0`, no wait,
/// state `queued` — audited `repair` / `queued` with actor `manual`; nothing
/// is uploaded by the command.
#[test]
fn sync08_a_failed_ride_is_reset_for_repair_and_audited_repair_queued() {
    let mut harness = Harness::ready();
    let ride = seed_free_ride(&mut harness.log, "ride-1", START_MS, 210);
    harness
        .queue
        .enqueue(&ride, INTERVALS, START_MS as i64, "hash-1")
        .unwrap();
    harness
        .queue
        .mark_uploading(&ride, INTERVALS, 1, NOW_MS - 1)
        .unwrap();
    harness
        .queue
        .record_failure(
            &ride,
            INTERVALS,
            &SyncFailure {
                attempt: 3,
                next_attempt_at_ms: Some(NOW_MS + 3_600_000),
                http_status: Some(500),
                error_text: Some("server error"),
                at_ms: NOW_MS - 1,
            },
        )
        .unwrap();

    let outcome = harness
        .sync(&["ride-1"])
        .expect("the failed ride is repaired");

    assert_eq!(outcome.queued, 1);
    assert!(outcome.skipped.is_empty());
    let job = harness
        .queue
        .queue_row(&ride, INTERVALS)
        .unwrap()
        .expect("the ride is queued again");
    assert_eq!(job.state, SyncState::Queued);
    assert_eq!(job.attempts, 0, "the backoff is reset");
    assert_eq!(job.next_attempt_at_ms, None, "the row is due at once");
    assert_eq!(job.queued_at_ms, START_MS as i64);
    let state = harness
        .queue
        .ride_state(&ride, INTERVALS)
        .unwrap()
        .expect("the state row exists");
    assert_eq!(state.state, SyncState::Queued);
    assert_eq!(
        state.http_status, None,
        "the last attempt's facts are cleared"
    );
    let audit = harness.audit_for(&ride);
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].event, AUDIT_EVENT_REPAIR);
    assert_eq!(audit[0].outcome, AUDIT_OUTCOME_QUEUED);
    assert_eq!(audit[0].actor, SyncActor::Manual);
    assert_eq!(audit[0].category, AUDIT_CATEGORY_RIDE_UPLOAD);
}

/// SYNC-08 §6: a pending ride (`queued` or `uploading`) stays queued — no
/// second queue row, no rewritten timestamp and no second audit row.
#[test]
fn sync08_a_pending_ride_stays_queued_without_a_duplicate_row_or_audit() {
    let mut harness = Harness::ready();
    let ride = seed_free_ride(&mut harness.log, "ride-1", START_MS, 210);
    harness
        .queue
        .enqueue(&ride, INTERVALS, START_MS as i64, "hash-1")
        .unwrap();
    harness
        .queue
        .mark_uploading(&ride, INTERVALS, 1, NOW_MS - 5)
        .unwrap();

    let outcome = harness
        .sync(&["ride-1"])
        .expect("the pending ride stays queued");

    assert_eq!(outcome.queued, 1);
    assert!(outcome.skipped.is_empty());
    let job = harness
        .queue
        .queue_row(&ride, INTERVALS)
        .unwrap()
        .expect("the queue row is still there");
    assert_eq!(job.queued_at_ms, START_MS as i64);
    assert_eq!(job.attempts, 1, "the attempt count is untouched");
    assert_eq!(job.state, SyncState::Uploading);
    assert!(
        harness.audit_for(&ride).is_empty(),
        "a pending ride gets no second audit row"
    );
}

/// SYNC-08 §6: `synced`, `conflict` and merged rides are skipped with
/// `alreadySynced`, `conflict` and `merged` and nothing is queued for them.
#[test]
fn sync08_synced_conflict_and_merged_rides_are_skipped_with_their_reason() {
    let mut harness = Harness::ready();
    let synced = seed_free_ride(&mut harness.log, "ride-synced", START_MS, 210);
    harness
        .queue
        .record_uploaded(&synced, INTERVALS, "i55751783", NOW_MS - 100)
        .unwrap();
    let conflict = seed_free_ride(&mut harness.log, "ride-conflict", START_MS + 60_000, 220);
    harness
        .queue
        .record_conflict(
            &conflict,
            INTERVALS,
            SyncConflictReason::RemoteMissing,
            &[],
            NOW_MS - 100,
        )
        .unwrap();
    let primary = seed_free_ride(&mut harness.log, "ride-primary", START_MS + 120_000, 230);
    let duplicate = seed_free_ride(&mut harness.log, "ride-dup", START_MS + 180_000, 240);
    harness
        .log
        .merge_rides(&primary, &duplicate, START_MS + 200_000)
        .unwrap();

    let outcome = harness
        .sync(&["ride-synced", "ride-conflict", "ride-dup"])
        .expect("the batch skips all three");

    assert_eq!(outcome.queued, 0);
    assert_eq!(
        outcome
            .skipped
            .iter()
            .map(|skip| (skip.ride_id.as_str(), skip.reason))
            .collect::<Vec<_>>(),
        vec![
            ("ride-synced", SyncBatchSkip::AlreadySynced),
            ("ride-conflict", SyncBatchSkip::Conflict),
            ("ride-dup", SyncBatchSkip::Merged),
        ]
    );
    assert!(
        harness
            .queue
            .queue_row(&synced, INTERVALS)
            .unwrap()
            .is_none()
    );
    assert!(
        harness
            .queue
            .queue_row(&conflict, INTERVALS)
            .unwrap()
            .is_none()
    );
    assert!(
        harness
            .queue
            .queue_row(&duplicate, INTERVALS)
            .unwrap()
            .is_none()
    );
    assert!(harness.audit_for(&synced).is_empty());
    assert!(harness.audit_for(&conflict).is_empty());
    assert!(harness.audit_for(&duplicate).is_empty());
}

/// SYNC-08 §6: an unknown or tombstoned ride is skipped `notFound` and is
/// never queued — a tombstoned ride has no finalisation row left.
#[test]
fn sync08_an_unknown_or_tombstoned_ride_is_skipped_not_found_and_never_queued() {
    let mut harness = Harness::ready();
    let deleted = seed_free_ride(&mut harness.log, "ride-deleted", START_MS, 210);
    harness
        .log
        .delete_ride(&deleted, true, DeletionReason::Athlete, START_MS + 5_000)
        .unwrap();

    let outcome = harness
        .sync(&["ride-deleted", "ride-never-existed"])
        .expect("the unknown and the tombstoned ride are skipped");

    assert_eq!(outcome.queued, 0);
    assert_eq!(outcome.stop, None);
    assert_eq!(
        outcome
            .skipped
            .iter()
            .map(|skip| (skip.ride_id.as_str(), skip.reason))
            .collect::<Vec<_>>(),
        vec![
            ("ride-deleted", SyncBatchSkip::NotFound),
            ("ride-never-existed", SyncBatchSkip::NotFound),
        ]
    );
    assert!(
        harness
            .queue
            .queue_row(&deleted, INTERVALS)
            .unwrap()
            .is_none()
    );
    assert!(
        harness
            .queue
            .ride_state(&deleted, INTERVALS)
            .unwrap()
            .is_none()
    );
    assert!(harness.queue.audit_read(None).unwrap().entries.is_empty());
}

/// SYNC-08 §6, SYNC-16: with `ride upload` off at every outbound destination
/// the batch stops with `switchOff` — `queued: 0`, nothing queued, no audit.
#[test]
fn sync08_switch_off_stops_the_batch_with_switch_off_and_queues_nothing() {
    let mut harness = Harness {
        log: InMemoryLog::default(),
        queue: InMemorySyncQueue::new(),
        switches: InMemorySyncSwitches::new(),
        records: InMemorySyncCredentials::new(),
        secrets: InMemorySecrets::new(),
    };
    let ride = seed_free_ride(&mut harness.log, "ride-1", START_MS, 210);

    let outcome = harness
        .sync(&["ride-1"])
        .expect("the batch stops at the switch");

    assert_eq!(outcome.stop, Some(SyncBatchStop::SwitchOff));
    assert_eq!(outcome.stop.map(SyncBatchStop::word), Some("switchOff"));
    assert_eq!(outcome.queued, 0);
    assert!(outcome.skipped.is_empty());
    assert!(harness.queue.queue_row(&ride, INTERVALS).unwrap().is_none());
    assert!(harness.queue.audit_read(None).unwrap().entries.is_empty());
}

/// SYNC-08 §6, SYNC-09: an active destination without a usable credential
/// (`none`, `rejected`, or a record whose key is gone) stops the whole batch
/// with `authRejected` — `queued: 0`, nothing queued, nothing audited.
#[test]
fn sync08_without_a_usable_credential_the_batch_stops_auth_rejected_and_queues_nothing() {
    // No credential record at all.
    let mut none = Harness::ready();
    let ride = seed_free_ride(&mut none.log, "ride-1", START_MS, 210);
    none.records.clear_credential_record(INTERVALS).unwrap();
    let outcome = none
        .sync(&["ride-1"])
        .expect("no credential stops the batch");
    assert_eq!(outcome.stop, Some(SyncBatchStop::AuthRejected));
    assert_eq!(outcome.stop.map(SyncBatchStop::word), Some("authRejected"));
    assert_eq!(outcome.queued, 0);
    assert!(outcome.skipped.is_empty());
    assert!(none.queue.queue_row(&ride, INTERVALS).unwrap().is_none());
    assert!(none.queue.audit_read(None).unwrap().entries.is_empty());

    // A rejected credential.
    let mut rejected = Harness::ready();
    let ride = seed_free_ride(&mut rejected.log, "ride-1", START_MS, 210);
    rejected.records.mark_rejected(INTERVALS).unwrap();
    let outcome = rejected
        .sync(&["ride-1"])
        .expect("a rejected key stops the batch");
    assert_eq!(outcome.stop, Some(SyncBatchStop::AuthRejected));
    assert_eq!(outcome.queued, 0);
    assert!(
        rejected
            .queue
            .queue_row(&ride, INTERVALS)
            .unwrap()
            .is_none()
    );

    // A saved record whose key is not in the keystore.
    let mut lost = Harness::ready();
    let ride = seed_free_ride(&mut lost.log, "ride-1", START_MS, 210);
    lost.secrets.delete(CREDENTIAL_REFERENCE).unwrap();
    let outcome = lost.sync(&["ride-1"]).expect("a lost key stops the batch");
    assert_eq!(outcome.stop, Some(SyncBatchStop::AuthRejected));
    assert_eq!(outcome.queued, 0);
    assert!(lost.queue.queue_row(&ride, INTERVALS).unwrap().is_none());
}

/// SYNC-08 §6, SYNC-11: the batch queues at every outbound destination whose
/// `ride upload` is on — one audit row per ride and destination — counts the
/// ride once, and a ride queued at one destination is not reported as skipped
/// because another destination already holds it.
#[test]
fn sync08_the_batch_sync_queues_every_outbound_destination_with_ride_upload_on() {
    let mut harness = Harness::ready();
    harness.enable(STRAVA);
    let ride = seed_free_ride(&mut harness.log, "ride-1", START_MS, 210);

    let outcome = harness
        .sync(&["ride-1"])
        .expect("both destinations queue the ride");

    assert_eq!(
        outcome.queued, 1,
        "the ride counts once for two destinations"
    );
    assert!(outcome.skipped.is_empty());
    for destination in [INTERVALS, STRAVA] {
        assert!(
            harness
                .queue
                .queue_row(&ride, destination)
                .unwrap()
                .is_some(),
            "{destination:?} queues the ride"
        );
    }
    let audit = harness.audit_for(&ride);
    assert_eq!(audit.len(), 2, "one audit row per ride and destination");
    assert!(audit.iter().all(|entry| entry.actor == SyncActor::Manual));

    // Synced at Intervals.icu, local-only at Strava: the ride is queued at
    // Strava and therefore neither skipped nor counted twice.
    let partial = seed_free_ride(&mut harness.log, "ride-2", START_MS + 60_000, 220);
    harness
        .queue
        .record_uploaded(&partial, INTERVALS, "i55751784", NOW_MS - 100)
        .unwrap();
    let outcome = harness
        .sync(&["ride-2"])
        .expect("Strava still queues the ride");
    assert_eq!(outcome.queued, 1);
    assert!(outcome.skipped.is_empty());
    assert!(harness.queue.queue_row(&partial, STRAVA).unwrap().is_some());
    assert!(
        harness
            .queue
            .queue_row(&partial, INTERVALS)
            .unwrap()
            .is_none()
    );

    // Synced at both: skipped once with `alreadySynced`.
    let both = seed_free_ride(&mut harness.log, "ride-3", START_MS + 120_000, 230);
    harness
        .queue
        .record_uploaded(&both, INTERVALS, "i55751785", NOW_MS - 100)
        .unwrap();
    harness
        .queue
        .record_uploaded(&both, STRAVA, "s-4711", NOW_MS - 100)
        .unwrap();
    let outcome = harness.sync(&["ride-3"]).expect("both hold the ride");
    assert_eq!(outcome.queued, 0);
    assert_eq!(
        outcome
            .skipped
            .iter()
            .map(|skip| (skip.ride_id.as_str(), skip.reason))
            .collect::<Vec<_>>(),
        vec![("ride-3", SyncBatchSkip::AlreadySynced)]
    );
}

/// SYNC-08 §6: duplicate ids collapse to one queue row and one audit row.
#[test]
fn sync08_duplicate_ids_collapse_to_one_queue_row_and_one_audit_row() {
    let mut harness = Harness::ready();
    let ride = seed_free_ride(&mut harness.log, "ride-1", START_MS, 210);

    let outcome = harness
        .sync(&["ride-1", "ride-1"])
        .expect("the duplicate id is queued once");

    assert_eq!(outcome.queued, 1);
    assert!(outcome.skipped.is_empty());
    assert!(harness.queue.queue_row(&ride, INTERVALS).unwrap().is_some());
    assert_eq!(harness.audit_for(&ride).len(), 1);
}
