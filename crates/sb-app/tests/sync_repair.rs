//! BE-64 — manual re-sync and repair per ride and destination (SYNC-08,
//! SYNC-05, D-V4-7, D-V4-10): the backoff reset, the audit row with actor
//! `manual`, the immediate upload from the stored record with the stable
//! `external_id`, the repeated repair that answers all-dups and leaves one
//! remote activity, the refused unknown / unfinished / tombstoned / merged
//! ride and the `remoteMissing` repair that records the new remote id.
//!
//! The doubles are the testkit's: `InMemoryLog` (ride log, history,
//! duplicates, retention), `InMemorySyncSwitches`, `InMemorySyncQueue`,
//! `InMemorySecrets`, `FakeRideFile` and `FakeUpload` — no network, no
//! adapter, no wall clock.

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, RunCredential, RunStop, SyncRunPorts, SyncRunReport,
    enqueue_if_enabled, repair, run_due,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncConflictReason,
    SyncState, Watt,
};
use sb_ports::{
    DeletionReason, DuplicatesPort, RetentionPort, RideLogPort, Secret, SecretPort, SyncActor,
    SyncAuditEntry, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
    UploadOutcome, UploadReport,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRideFile, FakeUpload, InMemoryLog, InMemorySecrets,
    InMemorySyncQueue, InMemorySyncSwitches,
};

const START_MS: u64 = 1_797_444_000_000;
const DUMMY_KEY: &str = "test-key-not-real";
const DESTINATION: SyncDestination = SyncDestination::Intervals;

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

/// A finalised free ride starting at `start_ms`; `power_w` makes each ride's
/// stored content distinct (the content hash covers the samples, not the id
/// or the start).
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

/// The doubles and their recorded calls, one harness per test.
struct Harness {
    log: InMemoryLog,
    switches: InMemorySyncSwitches,
    queue: InMemorySyncQueue,
    secrets: InMemorySecrets,
    file: FakeRideFile,
    upload: FakeUpload,
}

impl Harness {
    fn new() -> Self {
        Self::with_secrets(InMemorySecrets::new())
    }

    fn with_unavailable_keystore() -> Self {
        Self::with_secrets(InMemorySecrets::unavailable())
    }

    fn with_secrets(secrets: InMemorySecrets) -> Self {
        Self {
            log: InMemoryLog::default(),
            switches: InMemorySyncSwitches::new(),
            queue: InMemorySyncQueue::new(),
            secrets,
            file: FakeRideFile::new(),
            upload: FakeUpload::new(),
        }
    }

    fn ride_upload(&mut self, on: bool) {
        self.switches
            .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, on)
            .unwrap();
    }

    fn save_key(&mut self, key: &str) {
        self.secrets
            .store(CREDENTIAL_REFERENCE, &Secret::new(key))
            .unwrap();
    }

    fn enqueue(&mut self, ride_id: &str, now_ms: i64) -> Result<bool, AppError> {
        enqueue_if_enabled(
            DESTINATION,
            &self.log,
            &self.switches,
            &mut self.queue,
            ride_id,
            now_ms,
        )
    }

    fn ports(&mut self) -> SyncRunPorts<'_> {
        SyncRunPorts {
            destination: DESTINATION,
            switches: &self.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut self.queue,
            secrets: &self.secrets,
            log: &self.log,
            history: &self.log,
            file: &self.file,
            upload: &self.upload,
        }
    }

    fn run(&mut self, credential: &mut RunCredential, now_ms: i64) -> SyncRunReport {
        run_due(self.ports(), credential, now_ms).expect("the due run answers a report")
    }

    fn repair(
        &mut self,
        credential: &mut RunCredential,
        ride_id: &str,
        now_ms: i64,
    ) -> Result<SyncRunReport, AppError> {
        repair(self.ports(), credential, ride_id, now_ms)
    }

    fn audit_rows(&self) -> Vec<SyncAuditEntry> {
        self.queue.audit_read(None).unwrap().entries
    }
}

#[test]
fn repair_of_a_failed_ride_resets_the_wait_and_uploads_at_once_with_actor_manual() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-repair-failed", START_MS, 210);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    let now_ms = 1_797_444_010_000;
    assert!(h.enqueue(ride.as_str(), now_ms).unwrap());

    // A 429 with `Retry-After: 7200` leaves the row failed behind a 2 h wait.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::RateLimited,
        http_status: Some(429),
        remote_id: None,
        retry_after_s: Some(7_200),
        error_text: Some("429 Too Many Requests".to_string()),
    });
    let mut credential = RunCredential::saved();
    let failed = h.run(&mut credential, now_ms);
    assert_eq!(failed.failed, 1);
    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Failed);
    assert_eq!(row.attempts, 1);
    assert_eq!(row.next_attempt_at_ms, Some(now_ms + 7_200_000));
    assert_eq!(h.upload.call_count(), 1);

    // Repair: the backoff is reset and the upload is attempted at once, with
    // actor `manual` on the audit rows.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Uploaded,
        http_status: Some(201),
        remote_id: Some("i-repair-1".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let repair_ms = now_ms + 5_000;
    let repaired = h
        .repair(&mut credential, ride.as_str(), repair_ms)
        .expect("repair answers a report");
    assert_eq!(repaired.attempted, 1);
    assert_eq!(repaired.synced, 1);
    assert_eq!(repaired.failed, 0);
    assert_eq!(repaired.suppressed, 0);
    assert_eq!(repaired.stop, None);
    assert_eq!(
        h.queue.queue_row(&ride, DESTINATION).unwrap(),
        None,
        "the repaired row synced and left the queue"
    );
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i-repair-1"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(repair_ms));
    assert_eq!(h.upload.call_count(), 2);

    // Both attempts carry the same stable external_id and the same render of
    // the stored record — the local copy, never a cached file.
    let requests = h.upload.requests();
    assert_eq!(
        requests[0].external_id,
        format!("statsbiker:{}", ride.as_str())
    );
    assert_eq!(requests[1].external_id, requests[0].external_id);
    assert_eq!(requests[1].fit_bytes, requests[0].fit_bytes);
    assert!(!requests[1].fit_bytes.is_empty());
    assert_eq!(requests[1].api_key.expose(), DUMMY_KEY);

    // The audit log names the manual actor: the repair row (event `repair`,
    // outcome `queued`) then the attempt row (`upload` / `uploaded`).
    let audit = h.audit_rows();
    assert_eq!(
        audit.len(),
        4,
        "queue row + the failed attempt row + the repair row + the upload row"
    );
    let repair_row = &audit[audit.len() - 2];
    assert_eq!(repair_row.event, "repair");
    assert_eq!(repair_row.outcome, "queued");
    assert_eq!(repair_row.actor, SyncActor::Manual);
    assert_eq!(repair_row.category, "rideUpload");
    assert_eq!(repair_row.http_status, None);
    assert_eq!(repair_row.error_text, None);
    assert_eq!(repair_row.at_ms, repair_ms);
    assert_eq!(repair_row.ride_id.as_ref(), Some(&ride));
    let upload_row = &audit[audit.len() - 1];
    assert_eq!(upload_row.event, "upload");
    assert_eq!(upload_row.outcome, "uploaded");
    assert_eq!(upload_row.actor, SyncActor::Manual);
    assert_eq!(upload_row.http_status, Some(201));
    assert_eq!(upload_row.at_ms, repair_ms);
    for entry in &audit {
        let text = format!("{entry:?}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
}

#[test]
fn a_repair_that_fails_again_restarts_the_ladder_from_the_first_step() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-repair-ladder", START_MS, 211);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    let now_ms = 1_797_444_010_000;
    assert!(h.enqueue(ride.as_str(), now_ms).unwrap());
    let mut credential = RunCredential::saved();

    // Failed with a 2 h wait.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::RateLimited,
        http_status: Some(429),
        remote_id: None,
        retry_after_s: Some(7_200),
        error_text: Some("429 Too Many Requests".to_string()),
    });
    assert_eq!(h.run(&mut credential, now_ms).failed, 1);
    assert_eq!(
        h.queue
            .queue_row(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .next_attempt_at_ms,
        Some(now_ms + 7_200_000)
    );

    // Repair attempts at once; a 500 on that attempt records attempt 1 of the
    // ladder again — a 1 min wait, not the old 2 h wait and not attempt 2.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Retryable,
        http_status: Some(500),
        remote_id: None,
        retry_after_s: None,
        error_text: Some("500 Internal Server Error".to_string()),
    });
    let repair_ms = now_ms + 1_000;
    let reported = h
        .repair(&mut credential, ride.as_str(), repair_ms)
        .expect("repair answers a report");
    assert_eq!(reported.failed, 1);
    assert_eq!(reported.synced, 0);
    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Failed);
    assert_eq!(row.attempts, 1, "the attempt count restarted at zero");
    assert_eq!(
        row.next_attempt_at_ms,
        Some(repair_ms + 60_000),
        "the first ladder step (1 min) applies again (D-V4-10)"
    );
    let due = h.queue.due(DESTINATION, repair_ms + 60_000).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].ride_id, ride);
    let audit = h.audit_rows();
    let last = audit.last().expect("the failed repair attempt row");
    assert_eq!(last.event, "upload");
    assert_eq!(last.outcome, "failed");
    assert_eq!(last.http_status, Some(500));
    assert_eq!(last.actor, SyncActor::Manual);
    assert_eq!(h.upload.call_count(), 2);
}

#[test]
fn a_never_uploaded_finalised_ride_is_queued_and_uploaded_and_a_second_repair_answers_all_dups() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-repair-never", START_MS, 220);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    let now_ms = 1_797_444_010_000;
    let mut credential = RunCredential::saved();

    // No state row and no queue row before the repair.
    assert_eq!(h.queue.ride_state(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);

    // The first repair queues the finalised ride and uploads it: FakeUpload's
    // own de-duplication rule creates the activity on the first request.
    let first = h
        .repair(&mut credential, ride.as_str(), now_ms)
        .expect("repair answers a report");
    assert_eq!(first.attempted, 1);
    assert_eq!(first.synced, 1);
    assert_eq!(h.upload.call_count(), 1);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    let remote_id = state.remote_id.clone().expect("the remote id is recorded");
    assert_eq!(state.uploaded_at_epoch_ms, Some(now_ms));
    let audit = h.audit_rows();
    assert_eq!(audit[0].event, "repair");
    assert_eq!(audit[0].actor, SyncActor::Manual);
    assert_eq!(audit[1].event, "upload");
    assert_eq!(audit[1].outcome, "uploaded");
    assert_eq!(audit[1].actor, SyncActor::Manual);

    // A second repair sends the same `external_id` again; the destination
    // answers all-dups with the same remote id → `synced`, still one remote
    // activity and the upload instant of the first upload stays (D-V4-7).
    let second_ms = now_ms + 60_000;
    let second = h
        .repair(&mut credential, ride.as_str(), second_ms)
        .expect("the second repair answers a report");
    assert_eq!(second.attempted, 1);
    assert_eq!(second.synced, 1);
    assert_eq!(second.suppressed, 0, "a manual re-sync is not suppressed");
    let requests = h.upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].external_id,
        format!("statsbiker:{}", ride.as_str())
    );
    assert_eq!(requests[1].external_id, requests[0].external_id);
    assert_eq!(requests[1].fit_bytes, requests[0].fit_bytes);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(remote_id.as_str()));
    assert_eq!(
        state.uploaded_at_epoch_ms,
        Some(now_ms),
        "the same remote id keeps the instant of the first upload"
    );
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 4, "two repair rows and two attempt rows");
    assert_eq!(audit[2].event, "repair");
    assert_eq!(audit[2].actor, SyncActor::Manual);
    assert_eq!(audit[3].event, "upload");
    assert_eq!(audit[3].outcome, "alreadySynced");
    assert_eq!(audit[3].actor, SyncActor::Manual);
    assert_eq!(audit[3].http_status, Some(200));

    // A later due run makes no further request: one queue row less, nothing
    // due, no new activity.
    let later = h.run(&mut credential, second_ms + 3_600_000);
    assert_eq!(later.attempted, 0);
    assert!(h.queue.due(DESTINATION, i64::MAX).unwrap().is_empty());
    assert_eq!(h.upload.call_count(), 2);
}

#[test]
fn a_repaired_ride_after_remote_missing_records_the_new_remote_id() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-repair-missing", START_MS, 230);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    let now_ms = 1_797_444_010_000;
    assert!(h.enqueue(ride.as_str(), now_ms).unwrap());
    let mut credential = RunCredential::saved();

    // The first upload records the old remote id.
    let uploaded = h.run(&mut credential, now_ms);
    assert_eq!(uploaded.synced, 1);
    let old = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(old.state, SyncState::Synced);
    let old_remote_id = old.remote_id.clone().expect("the old remote id");

    // The remote copy is gone: the conflict state with `remote_missing` and no
    // queue row (BE-65's record, written through the BE-58 port).
    h.queue
        .record_conflict(
            &ride,
            DESTINATION,
            SyncConflictReason::RemoteMissing,
            &[],
            now_ms + 1_000,
        )
        .unwrap();
    let conflicted = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(conflicted.state, SyncState::Conflict);
    assert!(conflicted.remote_missing);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(
        h.queue.due(DESTINATION, i64::MAX).unwrap().len(),
        0,
        "a conflicted ride is not attempted automatically"
    );

    // Repair is the path that re-uploads it: the destination creates a new
    // remote activity and the new remote id is recorded with its own instant.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Uploaded,
        http_status: Some(201),
        remote_id: Some("i-repaired-new".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let repair_ms = now_ms + 5_000;
    let repaired = h
        .repair(&mut credential, ride.as_str(), repair_ms)
        .expect("repair answers a report");
    assert_eq!(repaired.attempted, 1);
    assert_eq!(repaired.synced, 1);
    assert_ne!(old_remote_id, "i-repaired-new");
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i-repaired-new"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(repair_ms));
    assert!(!state.remote_missing, "the missing flag is cleared");
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    let requests = h.upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].external_id,
        format!("statsbiker:{}", ride.as_str()),
        "the repair sends the same stable external_id"
    );
    let audit = h.audit_rows();
    let last = audit.last().expect("the repair attempt row");
    assert_eq!(last.event, "upload");
    assert_eq!(last.outcome, "uploaded");
    assert_eq!(last.actor, SyncActor::Manual);
    assert_eq!(last.http_status, Some(201));
}

#[test]
fn repair_refuses_an_unknown_unfinished_tombstoned_or_merged_ride_and_writes_nothing() {
    let mut h = Harness::new();
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    let mut credential = RunCredential::saved();
    let now_ms = 1_797_444_010_000;

    // Unknown ride id.
    let err = h
        .repair(&mut credential, "ride-unknown", now_ms)
        .expect_err("an unknown ride is refused");
    assert!(
        matches!(&err, AppError::RideNotFound(id) if id == "ride-unknown"),
        "got {err:?}"
    );
    assert!(!err.is_retryable());

    // Unfinished (no finalisation index row).
    let unfinished = RideId::new("ride-unfinished").unwrap();
    let header = RideHeader::at_start(
        unfinished.clone(),
        START_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![device()])
    .with_free_ride();
    h.log.open_ride(&header).unwrap();
    h.log.append(&unfinished, &[sample(1, 0, 200)]).unwrap();
    let err = h
        .repair(&mut credential, unfinished.as_str(), now_ms)
        .expect_err("an unfinished ride is refused");
    assert!(
        matches!(&err, AppError::RideNotFound(id) if id == "ride-unfinished"),
        "got {err:?}"
    );

    // Tombstoned: a finalised ride removed through the confirmed delete path.
    let deleted = seed_free_ride(&mut h.log, "ride-deleted", START_MS, 211);
    h.log
        .delete_ride(&deleted, true, DeletionReason::Athlete, START_MS + 10_000)
        .expect("the confirmed delete writes the tombstone");
    let err = h
        .repair(&mut credential, deleted.as_str(), now_ms)
        .expect_err("a tombstoned ride is refused");
    assert!(
        matches!(&err, AppError::RideNotFound(id) if id == "ride-deleted"),
        "got {err:?}"
    );

    // Merged duplicate: the primary is the ride that uploads.
    let primary = seed_free_ride(&mut h.log, "ride-primary", START_MS, 212);
    let duplicate = seed_free_ride(&mut h.log, "ride-duplicate", START_MS + 1_000, 212);
    h.log
        .merge_rides(&primary, &duplicate, START_MS + 20_000)
        .expect("the duplicate merges into the primary");
    let err = h
        .repair(&mut credential, duplicate.as_str(), now_ms)
        .expect_err("a merged duplicate is refused");
    assert!(
        matches!(&err, AppError::RideMerged { ride, into } if ride == "ride-duplicate" && into == "ride-primary"),
        "got {err:?}"
    );

    // An invalid ride id is the domain's refusal.
    let err = h
        .repair(&mut credential, "", now_ms)
        .expect_err("an empty ride id is refused");
    assert!(matches!(err, AppError::Domain(_)), "got {err:?}");

    // None of the refused repairs queued a row, wrote an audit row or sent a
    // request.
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    assert!(h.audit_rows().is_empty());
    assert_eq!(h.upload.call_count(), 0);
    for id in [
        "ride-unknown",
        "ride-unfinished",
        "ride-deleted",
        "ride-duplicate",
    ] {
        let ride = RideId::new(id).unwrap();
        assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
        assert_eq!(h.queue.ride_state(&ride, DESTINATION).unwrap(), None);
    }
}

#[test]
fn repair_queues_nothing_and_sends_nothing_while_the_switch_is_off_or_the_credential_is_unusable() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-repair-prelude", START_MS, 240);
    let now_ms = 1_797_444_010_000;

    // `ride upload` off: nothing queued, no audit row, no request (Q51 = a).
    let mut credential = RunCredential::saved();
    let off = h
        .repair(&mut credential, ride.as_str(), now_ms)
        .expect("switch off answers a report");
    assert_eq!(off.stop, Some(RunStop::SwitchOff));
    assert_eq!(off.attempted, 0);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    assert!(h.audit_rows().is_empty());
    assert_eq!(h.upload.call_count(), 0);

    // Switch on: no credential, a rejected credential and a saved record
    // without its key all stop without a request or a queue row (SYNC-09).
    h.ride_upload(true);
    let none = h
        .repair(&mut RunCredential::none(), ride.as_str(), now_ms)
        .expect("no credential answers a report");
    assert_eq!(none.stop, Some(RunStop::NoCredential));
    let rejected = h
        .repair(&mut RunCredential::rejected(), ride.as_str(), now_ms)
        .expect("a rejected credential answers a report");
    assert_eq!(rejected.stop, Some(RunStop::CredentialRejected));
    let without_key = h
        .repair(&mut RunCredential::saved(), ride.as_str(), now_ms)
        .expect("an empty keystore answers a report");
    assert_eq!(without_key.stop, Some(RunStop::NoCredential));
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    assert!(h.audit_rows().is_empty());
    assert_eq!(h.upload.call_count(), 0);

    // An unavailable keystore stops the same way.
    let mut unavailable = Harness::with_unavailable_keystore();
    let ride_unavailable =
        seed_free_ride(&mut unavailable.log, "ride-repair-keystore", START_MS, 241);
    unavailable.ride_upload(true);
    let stop = unavailable
        .repair(
            &mut RunCredential::saved(),
            ride_unavailable.as_str(),
            now_ms,
        )
        .expect("an unavailable keystore answers a report");
    assert_eq!(stop.stop, Some(RunStop::KeystoreUnavailable));
    assert_eq!(unavailable.queue.pending_count(DESTINATION).unwrap(), 0);
    assert!(unavailable.audit_rows().is_empty());
    assert_eq!(unavailable.upload.call_count(), 0);

    // With the key saved the same repair goes through: queued, audited with
    // actor `manual`, uploaded and synced.
    h.save_key(DUMMY_KEY);
    let repaired = h
        .repair(&mut credential, ride.as_str(), now_ms)
        .expect("repair answers a report");
    assert_eq!(repaired.attempted, 1);
    assert_eq!(repaired.synced, 1);
    assert_eq!(repaired.stop, None);
    assert_eq!(h.upload.call_count(), 1);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
}
