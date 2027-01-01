//! BE-60 — the sync run (SYNC-02, SYNC-06, SYNC-07, SYNC-09, D-V4-10, Q50 = c,
//! Q51 = a): enqueue on finish, the switch-on branch, the due run over the
//! upload double, the ladder and `Retry-After`, the auth stop and the audit
//! rows — never the key.
//!
//! The doubles are the testkit's: `InMemoryLog` (ride log, history, duplicates,
//! retention), `InMemorySyncSwitches`, `InMemorySyncQueue`, `InMemorySecrets`,
//! `FakeRideFile` and `FakeUpload` — no network, no adapter, no wall clock.

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, EarlierRidesAnswer, RunCredential, RunStop, SyncRunPorts,
    SyncRunReport, earlier_ride_count, enqueue_earlier_rides, enqueue_if_enabled, run_due,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, ExportFormat, InterventionKind, Metric, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource,
    SyncCredentialState, SyncState, Watt, ride_export,
};
use sb_ports::{
    DeletionReason, PortError, RetentionPort, RideLogPort, Secret, SecretPort, SyncActor,
    SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort, UploadOutcome, UploadReport,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRideFile, FakeUpload, InMemoryLog, InMemorySecrets,
    InMemorySyncQueue, InMemorySyncSwitches,
};

const START_MS: u64 = 1_797_444_000_000;
const DUMMY_KEY: &str = "test-key-not-real";
const ROTATED_KEY: &str = "test-key-rotated-not-real";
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
/// stored content distinct (the content hash covers the samples, not the start).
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
        Self {
            log: InMemoryLog::default(),
            switches: InMemorySyncSwitches::new(),
            queue: InMemorySyncQueue::new(),
            secrets: InMemorySecrets::new(),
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

    fn run(&mut self, credential: &mut RunCredential, now_ms: i64) -> SyncRunReport {
        run_due(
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
            },
            credential,
            now_ms,
        )
        .expect("the due run answers a report")
    }

    fn audit_rows(&self) -> Vec<sb_ports::SyncAuditEntry> {
        self.queue.audit_read(None).unwrap().entries
    }
}

#[test]
fn with_the_switch_off_nothing_is_queued_and_with_it_on_one_queue_row_state_and_audit_row_is_written()
 {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-1797444000000", START_MS, 200);
    let finalised = h.log.finalisation(&ride).unwrap().expect("finalised");
    let now_ms = 1_797_444_010_000;

    // All four switches off (the fresh-store default): nothing is queued, no
    // state row, no audit row, no other port is written.
    assert!(!h.enqueue(ride.as_str(), now_ms).unwrap());
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.ride_state(&ride, DESTINATION).unwrap(), None);
    assert!(h.audit_rows().is_empty());

    // Only `ride upload` counts: the other three on leaves the ride unqueued.
    for kind in [
        SyncSwitchKind::Metadata,
        SyncSwitchKind::PlannedWorkouts,
        SyncSwitchKind::TemplateLibrary,
    ] {
        h.switches.set_sync_switch(DESTINATION, kind, true).unwrap();
    }
    assert!(!h.enqueue(ride.as_str(), now_ms).unwrap());
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);

    // With `ride upload` on: one queue row carrying the ride's start time and
    // content hash, the `queued` state row and one audit row.
    h.ride_upload(true);
    assert!(h.enqueue(ride.as_str(), now_ms).unwrap());
    let row = h
        .queue
        .queue_row(&ride, DESTINATION)
        .unwrap()
        .expect("the queue row reads back");
    assert_eq!(row.destination, DESTINATION);
    assert_eq!(row.queued_at_ms, i64::try_from(START_MS).unwrap());
    assert_eq!(row.attempts, 0);
    assert_eq!(row.next_attempt_at_ms, None);
    assert_eq!(row.state, SyncState::Queued);
    assert_eq!(row.content_hash, finalised.content_hash);

    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Queued);
    assert_eq!(
        state.updated_at_ms,
        i64::try_from(START_MS).unwrap(),
        "the store's enqueue writes the queued instant on the state row"
    );
    assert_eq!(state.remote_id, None);
    assert_eq!(state.uploaded_at_epoch_ms, None);

    let audit = h.audit_rows();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].ride_id, Some(ride.clone()));
    assert_eq!(audit[0].at_ms, now_ms);
    assert_eq!(audit[0].destination, DESTINATION);
    assert_eq!(audit[0].category, "rideUpload");
    assert_eq!(audit[0].event, "queue");
    assert_eq!(audit[0].outcome, "queued");
    assert_eq!(audit[0].http_status, None);
    assert_eq!(audit[0].error_text, None);
    assert_eq!(audit[0].actor, SyncActor::Automatic);

    // A repeat enqueue leaves the row alone and writes no second audit row.
    assert!(!h.enqueue(ride.as_str(), now_ms + 5_000).unwrap());
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 1);
    assert_eq!(h.audit_rows().len(), 1);
    assert_eq!(
        h.queue
            .queue_row(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .queued_at_ms,
        i64::try_from(START_MS).unwrap()
    );
}

#[test]
fn an_unknown_unfinished_or_tombstoned_ride_is_refused_and_nothing_is_queued() {
    let mut h = Harness::new();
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

    let tombstoned = seed_free_ride(&mut h.log, "ride-deleted", START_MS, 210);
    h.log
        .delete_ride(
            &tombstoned,
            true,
            DeletionReason::Athlete,
            START_MS + 10_000,
        )
        .expect("the confirmed delete writes the tombstone");

    h.ride_upload(true);
    for ride_id in ["ride-unknown", unfinished.as_str(), tombstoned.as_str()] {
        let err = h
            .enqueue(ride_id, 1_797_444_010_000)
            .expect_err("only a finalised, stored ride is queued");
        assert!(
            matches!(&err, AppError::RideNotFound(id) if id == ride_id),
            "{ride_id}: got {err:?}"
        );
        assert!(!err.is_retryable());
    }
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    assert!(h.audit_rows().is_empty());
}

#[test]
fn a_due_run_uploads_once_records_synced_with_the_remote_id_and_drops_the_queue_row() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-1797444000000", START_MS, 200);
    let record = h.log.read_record(&ride).unwrap().expect("stored");
    let model = ride_export(&record);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    let mut credential = RunCredential::saved();

    // An unknown credential state makes no request and stops.
    let mut none = RunCredential::none();
    let stopped = h.run(&mut none, 1_797_444_020_000);
    assert_eq!(stopped.stop, Some(RunStop::NoCredential));
    assert_eq!(stopped.attempted, 0);
    assert_eq!(h.upload.call_count(), 0);

    let now_ms = 1_797_444_030_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(
        ran,
        SyncRunReport {
            attempted: 1,
            synced: 1,
            suppressed: 0,
            failed: 0,
            stop: None,
        }
    );

    // One request: the stable external_id, the FIT bytes of the stored ride and
    // the key in its redacted newtype.
    let requests = h.upload.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].destination, DESTINATION);
    assert_eq!(requests[0].ride_id, ride);
    assert_eq!(requests[0].external_id, "statsbiker:ride-1797444000000");
    assert_eq!(requests[0].file_name, "ride-1797444000000.fit");
    assert_eq!(requests[0].name.as_deref(), Some("Free ride"));
    assert_eq!(
        requests[0].fit_bytes,
        FakeRideFile::rendered_bytes(&model, ExportFormat::Fit)
    );
    assert_eq!(requests[0].api_key.expose(), DUMMY_KEY);
    let debug = format!("{:?}", requests[0]);
    assert!(!debug.contains(DUMMY_KEY), "the key never prints: {debug}");

    // The queue row is gone; the ride is synced with the remote id and the time.
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert!(state.remote_id.is_some(), "the remote id is recorded");
    assert_eq!(state.uploaded_at_epoch_ms, Some(now_ms));
    assert_eq!(state.http_status, None);
    assert_eq!(state.error_text, None);

    // The audit log: the queue row and the attempt row, with its timestamp,
    // destination, category, outcome, status and no error text.
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 2);
    let attempt = &audit[1];
    assert_eq!(attempt.ride_id, Some(ride.clone()));
    assert_eq!(attempt.at_ms, now_ms);
    assert_eq!(attempt.destination, DESTINATION);
    assert_eq!(attempt.category, "rideUpload");
    assert_eq!(attempt.event, "upload");
    assert_eq!(attempt.outcome, "uploaded");
    assert_eq!(attempt.http_status, Some(201));
    assert_eq!(attempt.error_text, None);
    assert_eq!(attempt.actor, SyncActor::Automatic);

    // A second run has nothing due: zero further requests.
    let again = h.run(&mut credential, now_ms + 60_000);
    assert_eq!(again.attempted, 0);
    assert_eq!(h.upload.call_count(), 1);
}

#[test]
fn an_already_synced_answer_keeps_its_remote_id_and_its_own_outcome() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-already", START_MS, 220);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::AlreadySynced,
        http_status: Some(200),
        remote_id: Some("i-existing".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let mut credential = RunCredential::saved();

    let ran = h.run(&mut credential, 1_797_444_020_000);
    assert_eq!(ran.synced, 1);
    assert_eq!(ran.failed, 0);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i-existing"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(1_797_444_020_000));
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].outcome, "alreadySynced");
    assert_eq!(audit[1].http_status, Some(200));
}

#[test]
fn a_429_retry_after_wins_over_the_ladder_and_nothing_is_due_before_its_instant() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-429", START_MS, 230);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::RateLimited,
        http_status: Some(429),
        remote_id: None,
        retry_after_s: Some(7_200),
        error_text: Some("HTTP 429 Too Many Requests: retry after 7200".to_string()),
    });
    let mut credential = RunCredential::saved();

    let now_ms = 1_797_444_020_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 1);
    assert_eq!(ran.synced, 0);
    assert_eq!(ran.failed, 1);
    assert_eq!(ran.stop, None, "a rate limit does not stop the queue");

    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Failed);
    assert_eq!(row.attempts, 1);
    assert_eq!(row.next_attempt_at_ms, Some(now_ms + 7_200_000));
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Failed);
    assert_eq!(state.http_status, Some(429));
    assert_eq!(
        state.error_text.as_deref(),
        Some("HTTP 429 Too Many Requests: retry after 7200")
    );
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].outcome, "rateLimited");
    assert_eq!(audit[1].http_status, Some(429));
    assert_eq!(audit[1].at_ms, now_ms);

    // One millisecond before the server's instant: nothing is attempted.
    let early = h.run(&mut credential, now_ms + 7_199_999);
    assert_eq!(early.attempted, 0);
    assert_eq!(h.upload.call_count(), 1);

    // At the instant the row is due again, with the same external_id.
    let resumed = h.run(&mut credential, now_ms + 7_200_000);
    assert_eq!(resumed.attempted, 1);
    assert_eq!(resumed.synced, 1);
    assert_eq!(h.upload.call_count(), 2);
    let requests = h.upload.requests();
    assert_eq!(requests[1].external_id, requests[0].external_id);
    assert_eq!(requests[1].external_id, "statsbiker:ride-429");
}

#[test]
fn the_ladder_walks_one_minute_to_six_hours_and_holds_at_six_hours() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-ladder", START_MS, 240);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    let mut credential = RunCredential::saved();

    let steps_ms: [i64; 6] = [
        60_000, 300_000, 1_800_000, 7_200_000, 21_600_000, 21_600_000,
    ];
    let mut now_ms = 1_797_444_020_000;
    for (index, step_ms) in steps_ms.iter().enumerate() {
        h.upload.push_answer(UploadReport {
            outcome: UploadOutcome::Retryable,
            http_status: Some(503),
            remote_id: None,
            retry_after_s: None,
            error_text: Some("HTTP 503 Service Unavailable".to_string()),
        });
        let attempt = u32::try_from(index + 1).unwrap();
        let ran = h.run(&mut credential, now_ms);
        assert_eq!(ran.attempted, 1, "attempt {attempt}");
        assert_eq!(ran.failed, 1, "attempt {attempt}");
        let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
        assert_eq!(row.attempts, attempt);
        assert_eq!(row.state, SyncState::Failed);
        assert_eq!(
            row.next_attempt_at_ms,
            Some(now_ms + step_ms),
            "attempt {attempt} waits its ladder step"
        );
        now_ms += step_ms;
    }
    assert_eq!(h.upload.call_count(), 6);
    for request in h.upload.requests() {
        assert_eq!(request.external_id, "statsbiker:ride-ladder");
    }
    // The audit carries one attempt row per try, each with its status.
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 7);
    assert!(audit[1..].iter().all(|row| row.outcome == "failed"
        && row.http_status == Some(503)
        && row.category == "rideUpload"
        && row.event == "upload"
        && row.actor == SyncActor::Automatic));
}

#[test]
fn a_401_turns_the_credential_rejected_stops_the_queue_and_the_same_external_id_resumes_after_rotation()
 {
    let mut h = Harness::new();
    let first = seed_free_ride(&mut h.log, "ride-a", START_MS, 250);
    let second = seed_free_ride(&mut h.log, "ride-b", START_MS + 60_000, 260);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(first.as_str(), 1_797_444_010_000).unwrap());
    assert!(h.enqueue(second.as_str(), 1_797_444_010_000).unwrap());
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::AuthRejected,
        http_status: Some(401),
        remote_id: None,
        retry_after_s: None,
        error_text: Some(format!(
            "HTTP 401 Unauthorized: API_KEY:{DUMMY_KEY} rejected"
        )),
    });
    let mut credential = RunCredential::saved();

    let now_ms = 1_797_444_020_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 1, "the queue stops at the first refusal");
    assert_eq!(ran.failed, 1);
    assert_eq!(ran.synced, 0);
    assert_eq!(ran.stop, Some(RunStop::AuthRejected));
    assert_eq!(
        credential.state,
        SyncCredentialState::Rejected,
        "a 401 turns the credential rejected"
    );
    assert_eq!(h.upload.call_count(), 1, "no further request in the pass");

    // One audit row for the refusal; the queue rows stay queued with no next
    // attempt, the refused one carrying the attempt count and the status.
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 3, "two queue rows and one auth row");
    let auth = &audit[2];
    assert_eq!(auth.ride_id, Some(first.clone()));
    assert_eq!(auth.at_ms, now_ms);
    assert_eq!(auth.destination, DESTINATION);
    assert_eq!(auth.category, "rideUpload");
    assert_eq!(auth.event, "auth");
    assert_eq!(auth.outcome, "authRejected");
    assert_eq!(auth.http_status, Some(401));
    assert_eq!(auth.actor, SyncActor::Automatic);
    let error_text = auth.error_text.clone().expect("the error text is recorded");
    assert!(error_text.contains("401 Unauthorized"), "{error_text}");
    assert!(
        !error_text.contains(DUMMY_KEY),
        "the key never reaches the audit log: {error_text}"
    );

    for ride in [&first, &second] {
        let row = h
            .queue
            .queue_row(ride, DESTINATION)
            .unwrap()
            .expect("the row stays queued");
        assert_eq!(row.state, SyncState::Queued);
        assert_eq!(row.next_attempt_at_ms, None, "no automatic next attempt");
    }
    assert_eq!(
        h.queue
            .queue_row(&first, DESTINATION)
            .unwrap()
            .unwrap()
            .attempts,
        1
    );
    assert_eq!(
        h.queue
            .queue_row(&second, DESTINATION)
            .unwrap()
            .unwrap()
            .attempts,
        0
    );
    let state = h.queue.ride_state(&first, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Queued);
    assert_eq!(state.http_status, Some(401));
    assert!(
        state
            .error_text
            .as_deref()
            .is_some_and(|text| !text.contains(DUMMY_KEY)),
        "the key never reaches the stored state: {state:?}"
    );

    // With the rejected credential the next run makes no request at all.
    let stayed = h.run(&mut credential, now_ms + 60_000);
    assert_eq!(stayed.attempted, 0);
    assert_eq!(stayed.stop, Some(RunStop::CredentialRejected));
    assert_eq!(h.upload.call_count(), 1);

    // Replace the key: the same rows resume with the same external_id; the
    // destination answers "already synced" for the ride it may already hold.
    credential.state = SyncCredentialState::Saved;
    h.save_key(ROTATED_KEY);
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::AlreadySynced,
        http_status: Some(200),
        remote_id: Some("i-already".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let resumed = h.run(&mut credential, now_ms + 120_000);
    assert_eq!(resumed.attempted, 2);
    assert_eq!(resumed.synced, 2);
    assert_eq!(resumed.stop, None);
    let requests = h.upload.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].external_id, "statsbiker:ride-a");
    assert_eq!(
        requests[1].external_id, requests[0].external_id,
        "the resumed attempt sends the same external_id"
    );
    assert_eq!(requests[1].api_key.expose(), ROTATED_KEY);
    assert_eq!(requests[2].external_id, "statsbiker:ride-b");
    assert_eq!(
        h.queue
            .ride_state(&first, DESTINATION)
            .unwrap()
            .unwrap()
            .remote_id
            .as_deref(),
        Some("i-already")
    );
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);

    // Every audit row ever written is free of the key.
    for row in h.audit_rows() {
        let debug = format!("{row:?}");
        assert!(!debug.contains(DUMMY_KEY), "{debug}");
        assert!(!debug.contains(ROTATED_KEY), "{debug}");
    }
}

#[test]
fn a_permanent_answer_fails_the_ride_with_no_automatic_next_attempt() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-422", START_MS, 270);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Permanent,
        http_status: Some(422),
        remote_id: None,
        retry_after_s: None,
        error_text: Some("HTTP 422 Unprocessable Entity".to_string()),
    });
    let mut credential = RunCredential::saved();

    let now_ms = 1_797_444_020_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 1);
    assert_eq!(ran.failed, 1);
    assert_eq!(ran.stop, None);
    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Failed);
    assert_eq!(row.next_attempt_at_ms, None);
    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Failed);
    assert_eq!(state.http_status, Some(422));
    let audit = h.audit_rows();
    assert_eq!(audit[1].outcome, "failed");
    assert_eq!(audit[1].http_status, Some(422));
    assert_eq!(
        audit[1].error_text.as_deref(),
        Some("HTTP 422 Unprocessable Entity")
    );
    // Issue 781: the destination-answer failure is one structured ring entry.
    let recorded = sb_ports::failure_snapshot();
    assert!(
        recorded.iter().any(|entry| {
            entry.scope == sb_ports::FailureScope::Sync
                && entry.operation == sb_ports::FailureOperation::Upload
                && entry.error_class == "app"
                && entry.detail == "HTTP 422 Unprocessable Entity"
                && entry.entity_kind == "ride"
                && entry.entity_id == "ride-422"
        }),
        "the answer failure is in the ring: {recorded:?}"
    );

    // Never due again by itself — a day later still nothing.
    let later = h.run(&mut credential, now_ms + 86_400_000);
    assert_eq!(later.attempted, 0);
    assert_eq!(h.upload.call_count(), 1);
}

#[test]
fn a_failed_render_retries_on_the_ladder_and_a_vanished_ride_stops_without_a_request() {
    // A transient render failure: the attempt never reaches the destination and
    // the ladder retries it.
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-render", START_MS, 280);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    h.file.fail_next(PortError::Disconnected(
        "the FIT writer dropped".to_string(),
    ));
    let mut credential = RunCredential::saved();

    let now_ms = 1_797_444_020_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 1);
    assert_eq!(ran.failed, 1);
    assert_eq!(h.upload.call_count(), 0, "nothing reached the destination");
    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Failed);
    assert_eq!(row.next_attempt_at_ms, Some(now_ms + 60_000));
    assert!(
        h.queue
            .ride_state(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .error_text
            .as_deref()
            .is_some_and(|text| text.contains("the FIT writer dropped"))
    );
    assert_eq!(h.audit_rows()[1].outcome, "failed");
    // Issue 781: the failed attempt is one structured ring entry — the class is
    // the error's short word, the detail the queue row's error text.
    let recorded = sb_ports::failure_snapshot();
    assert!(
        recorded.iter().any(|entry| {
            entry.scope == sb_ports::FailureScope::Sync
                && entry.operation == sb_ports::FailureOperation::Upload
                && entry.error_class == "disconnected"
                && entry.detail.contains("the FIT writer dropped")
                && entry.entity_kind == "ride"
                && entry.entity_id == "ride-render"
        }),
        "the render failure is in the ring: {recorded:?}"
    );

    // A permanent render error (a store failure) schedules no further attempt.
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-render-fatal", START_MS, 285);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    h.file
        .fail_next(PortError::Store("the FIT writer refused".to_string()));
    let mut credential = RunCredential::saved();
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.failed, 1);
    assert_eq!(h.upload.call_count(), 0);
    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Failed);
    assert_eq!(row.next_attempt_at_ms, None);

    // A ride that vanished after it was queued (deleted) is ignored by the
    // runner: zero requests, no failed state, no audit row, its stale queue
    // and state rows dropped (BE-67, SYNC-13).
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-ghost", START_MS, 290);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    h.log
        .delete_ride(&ride, true, DeletionReason::Athlete, 1_797_444_015_000)
        .expect("the confirmed delete");
    let mut credential = RunCredential::saved();
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 0);
    assert_eq!(ran.failed, 0);
    assert_eq!(h.upload.call_count(), 0);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.ride_state(&ride, DESTINATION).unwrap(), None);
    assert_eq!(
        h.audit_rows().len(),
        1,
        "only the original queue row; the ignored tombstone writes no audit row"
    );
    let later = h.run(&mut credential, now_ms + 3_600_000);
    assert_eq!(later.attempted, 0);
    assert_eq!(h.upload.call_count(), 0);
}

#[test]
fn switching_ride_upload_off_keeps_the_queue_rows_and_stops_the_attempts() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-keep", START_MS, 300);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    let mut credential = RunCredential::saved();

    // Off again: the row stays queued and nothing is attempted (Q51 = a).
    h.ride_upload(false);
    let stopped = h.run(&mut credential, 1_797_444_020_000);
    assert_eq!(stopped.attempted, 0);
    assert_eq!(stopped.stop, Some(RunStop::SwitchOff));
    assert_eq!(h.upload.call_count(), 0);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 1);
    let row = h.queue.queue_row(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Queued);
    assert_eq!(row.next_attempt_at_ms, None);
    assert_eq!(h.audit_rows().len(), 1, "only the queue row was written");

    // Back on: the same row uploads with its original timestamp.
    h.ride_upload(true);
    let resumed = h.run(&mut credential, 1_797_444_030_000);
    assert_eq!(resumed.attempted, 1);
    assert_eq!(resumed.synced, 1);
    let requests = h.upload.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].external_id, "statsbiker:ride-keep");
    assert_eq!(requests[0].ride_id, ride);
    assert_eq!(
        h.queue
            .ride_state(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .uploaded_at_epoch_ms,
        Some(1_797_444_030_000)
    );
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
}

#[test]
fn an_absent_unavailable_or_rejected_credential_makes_no_request() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-cred", START_MS, 310);
    h.ride_upload(true);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    let now_ms = 1_797_444_020_000;

    // `none`: no credential saved.
    let mut none = RunCredential::none();
    assert_eq!(h.run(&mut none, now_ms).stop, Some(RunStop::NoCredential));

    // `saved` but the keystore holds no key under the reference.
    let mut saved = RunCredential::saved();
    assert_eq!(h.run(&mut saved, now_ms).stop, Some(RunStop::NoCredential));

    // The keystore is unavailable on this build: nothing is attempted.
    h.save_key(DUMMY_KEY);
    h.secrets.set_available(false);
    let stopped = h.run(&mut saved, now_ms);
    assert_eq!(stopped.attempted, 0);
    assert_eq!(stopped.stop, Some(RunStop::KeystoreUnavailable));
    h.secrets.set_available(true);

    // `rejected`: the destination stopped until a key is replaced.
    let mut rejected = RunCredential::rejected();
    assert_eq!(
        h.run(&mut rejected, now_ms).stop,
        Some(RunStop::CredentialRejected)
    );

    assert_eq!(h.upload.call_count(), 0, "no credential, no request");
    assert_eq!(
        h.queue
            .queue_row(&ride, DESTINATION)
            .unwrap()
            .unwrap()
            .state,
        SyncState::Queued
    );
    assert_eq!(h.audit_rows().len(), 1);
}

#[test]
fn the_switch_on_prompt_counts_the_earlier_rides_and_upload_queues_them_oldest_first() {
    let mut h = Harness::new();
    let first = seed_free_ride(&mut h.log, "ride-early", START_MS, 320);
    let second = seed_free_ride(&mut h.log, "ride-middle", START_MS + 120_000, 330);
    let third = seed_free_ride(&mut h.log, "ride-late", START_MS + 240_000, 340);
    let now_ms = 1_797_445_000_000;

    // Three finalised rides with no sync state: the N of `Upload the N earlier
    // rides?` (Q50 = c).
    assert_eq!(
        earlier_ride_count(DESTINATION, &h.log, &h.queue).unwrap(),
        3
    );

    // While `ride upload` is off nothing is queued even if the answer is Upload.
    let queued = enqueue_earlier_rides(
        DESTINATION,
        EarlierRidesAnswer::Upload,
        &h.log,
        &h.log,
        &h.switches,
        &mut h.queue,
        now_ms,
    )
    .unwrap();
    assert_eq!(queued, 0);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);

    // Switch on: the athlete answers `Keep local` — nothing is queued.
    h.ride_upload(true);
    let kept = enqueue_earlier_rides(
        DESTINATION,
        EarlierRidesAnswer::KeepLocal,
        &h.log,
        &h.log,
        &h.switches,
        &mut h.queue,
        now_ms,
    )
    .unwrap();
    assert_eq!(kept, 0);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    assert!(h.audit_rows().is_empty());

    // A ride finished while the switch is on is not part of the earlier set.
    let fourth = seed_free_ride(&mut h.log, "ride-now", START_MS + 360_000, 350);
    assert!(h.enqueue(fourth.as_str(), now_ms).unwrap());
    assert_eq!(
        earlier_ride_count(DESTINATION, &h.log, &h.queue).unwrap(),
        3
    );

    // The answer `Upload` queues the three earlier rides, oldest first, each
    // with one queue row carrying its own start time and one manual audit row.
    let queued = enqueue_earlier_rides(
        DESTINATION,
        EarlierRidesAnswer::Upload,
        &h.log,
        &h.log,
        &h.switches,
        &mut h.queue,
        now_ms,
    )
    .unwrap();
    assert_eq!(queued, 3);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 4);
    assert_eq!(
        earlier_ride_count(DESTINATION, &h.log, &h.queue).unwrap(),
        0
    );

    let due: Vec<String> = h
        .queue
        .due(DESTINATION, now_ms)
        .unwrap()
        .into_iter()
        .map(|job| job.ride_id.as_str().to_string())
        .collect();
    assert_eq!(
        due,
        vec!["ride-early", "ride-middle", "ride-late", "ride-now"],
        "oldest start first"
    );
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 4);
    let early = audit
        .iter()
        .find(|row| row.ride_id == Some(first.clone()))
        .expect("the early ride was queued");
    assert_eq!(early.event, "queue");
    assert_eq!(early.outcome, "queued");
    assert_eq!(early.actor, SyncActor::Manual);
    assert_eq!(early.at_ms, now_ms);
    assert_eq!(
        audit
            .iter()
            .find(|row| row.ride_id == Some(fourth.clone()))
            .expect("the finish path row")
            .actor,
        SyncActor::Automatic
    );

    // Each earlier ride was queued with its own start time.
    for (ride, start_ms) in [
        (&first, START_MS),
        (&second, START_MS + 120_000),
        (&third, START_MS + 240_000),
    ] {
        let row = h.queue.queue_row(ride, DESTINATION).unwrap().unwrap();
        assert_eq!(row.queued_at_ms, i64::try_from(start_ms).unwrap());
        assert_eq!(row.attempts, 0);
        assert_eq!(row.state, SyncState::Queued);
    }

    // A second `Upload` answer has nothing left to queue.
    let again = enqueue_earlier_rides(
        DESTINATION,
        EarlierRidesAnswer::Upload,
        &h.log,
        &h.log,
        &h.switches,
        &mut h.queue,
        now_ms + 1_000,
    )
    .unwrap();
    assert_eq!(again, 0);
    // And a synced ride never returns to the earlier set.
    h.save_key(DUMMY_KEY);
    let mut credential = RunCredential::saved();
    let ran = h.run(&mut credential, now_ms + 2_000);
    assert_eq!(ran.synced, 4);
    assert_eq!(
        earlier_ride_count(DESTINATION, &h.log, &h.queue).unwrap(),
        0
    );
}

#[test]
fn the_manual_run_attempts_a_waiting_row_early_and_records_actor_manual() {
    use sb_app::{attempt_ride_now, run_now};
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-manual", START_MS, 240);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_444_010_000).unwrap());
    // First attempt fails with a 429 that waits 2 h.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::RateLimited,
        http_status: Some(429),
        remote_id: None,
        retry_after_s: Some(7_200),
        error_text: Some("HTTP 429 Too Many Requests".to_string()),
    });
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Uploaded,
        http_status: Some(201),
        remote_id: Some("i-manual".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let mut credential = RunCredential::saved();
    let now_ms = 1_797_444_020_000;
    assert_eq!(h.run(&mut credential, now_ms).failed, 1);

    // One minute later the automatic run has nothing due; `sync_now` attempts
    // the waiting row anyway and records actor `manual`.
    let manual = run_now(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &h.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut h.queue,
            secrets: &h.secrets,
            log: &h.log,
            history: &h.log,
            file: &h.file,
            upload: &h.upload,
        },
        &mut credential,
        now_ms + 60_000,
    )
    .expect("the manual run answers a report");
    assert_eq!(manual.attempted, 1);
    assert_eq!(manual.synced, 1);
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    let audit = h.audit_rows();
    let last = audit.last().expect("the manual attempt wrote an audit row");
    assert_eq!(last.outcome, "uploaded");
    assert_eq!(last.actor, SyncActor::Manual);
    assert_eq!(last.at_ms, now_ms + 60_000);

    // With `ride upload` off the manual run attempts nothing (Q51 = a).
    let second = seed_free_ride(&mut h.log, "ride-manual-off", START_MS + 1, 250);
    assert!(h.enqueue(second.as_str(), now_ms + 61_000).unwrap());
    h.ride_upload(false);
    let before = h.upload.call_count();
    let refused = run_now(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &h.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut h.queue,
            secrets: &h.secrets,
            log: &h.log,
            history: &h.log,
            file: &h.file,
            upload: &h.upload,
        },
        &mut credential,
        now_ms + 62_000,
    )
    .unwrap();
    assert_eq!(refused.attempted, 0);
    assert_eq!(refused.stop, Some(RunStop::SwitchOff));
    assert_eq!(h.upload.call_count(), before);
    assert!(h.queue.queue_row(&second, DESTINATION).unwrap().is_some());

    // `attempt_ride_now` attempts the kept row of that one ride only once the
    // switch is on again.
    h.ride_upload(true);
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Uploaded,
        http_status: Some(201),
        remote_id: Some("i-repair".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let repaired = attempt_ride_now(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &h.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut h.queue,
            secrets: &h.secrets,
            log: &h.log,
            history: &h.log,
            file: &h.file,
            upload: &h.upload,
        },
        &mut credential,
        second.as_str(),
        now_ms + 63_000,
    )
    .unwrap();
    assert_eq!(repaired.attempted, 1);
    assert_eq!(repaired.synced, 1);
    let last = h.audit_rows().pop().unwrap();
    assert_eq!(last.actor, SyncActor::Manual);

    // An unknown ride id is refused by the domain.
    let mut credential = RunCredential::saved();
    let err = attempt_ride_now(
        SyncRunPorts {
            destination: DESTINATION,
            switches: &h.switches,
            field_mapping: &DEFAULT_FIELD_MAPPINGS,
            queue: &mut h.queue,
            secrets: &h.secrets,
            log: &h.log,
            history: &h.log,
            file: &h.file,
            upload: &h.upload,
        },
        &mut credential,
        "",
        now_ms + 64_000,
    )
    .expect_err("an empty ride id is refused");
    assert!(matches!(err, AppError::Domain(_)), "got {err:?}");
}
