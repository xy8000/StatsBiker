//! BE-80 — the Strava ride upload behind the same queue (SYNC-11): the second
//! destination has its own switches row, its own queue and state rows, its own
//! keystore reference and its own upload adapter (one `UploadPort` per
//! destination); the upload id the adapter answers is recorded as the remote
//! id and the ride is `synced`; a 429 with the destination's rate-limit answer
//! sets the wait and the next due run after that instant retries with the same
//! `external_id`; a 401 stops that destination's queue only; no key reaches an
//! audit row or a state row.
//!
//! The doubles are the testkit's (`InMemoryLog`, `InMemorySyncSwitches`,
//! `InMemorySyncQueue`, `InMemorySyncCredentials`, `InMemorySecrets`,
//! `FakeRideFile`, `FakeUpload`): no network, no adapter, no wall clock.

use sb_app::{
    EarlierRidesAnswer, RunCredential, RunStop, SyncRunPorts, SyncRunReport, credential_reference,
    credential_state, credential_state_for, earlier_ride_count, enqueue_earlier_rides,
    enqueue_if_enabled, mark_rejected_for, run_due, set_credential_for,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncCredentialState,
    SyncState, Watt,
};
use sb_ports::{
    RideLogPort, Secret, SecretPort, SyncActor, SyncDestination, SyncQueuePort, SyncSwitchKind,
    SyncSwitchesPort, UploadOutcome, UploadReport,
};
use sb_testkit::{
    DEFAULT_FIELD_MAPPINGS, FakeRideFile, FakeUpload, InMemoryLog, InMemorySecrets,
    InMemorySyncCredentials, InMemorySyncQueue, InMemorySyncSwitches,
};

const START_MS: u64 = 1_797_444_000_000;
const DUMMY_TOKEN: &str = "test-token-not-real";
const STRAVA: SyncDestination = SyncDestination::Strava;
const INTERVALS: SyncDestination = SyncDestination::Intervals;
/// The upload id the fake Strava answer names (the remote id of SYNC-11).
const UPLOAD_ID: &str = "2847193642";

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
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
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::Cadence],
    )])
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
    records: InMemorySyncCredentials,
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
            records: InMemorySyncCredentials::new(),
            secrets: InMemorySecrets::new(),
            file: FakeRideFile::new(),
            upload: FakeUpload::new(),
        }
    }

    fn strava_ride_upload(&mut self, on: bool) {
        self.switches
            .set_sync_switch(STRAVA, SyncSwitchKind::RideUpload, on)
            .unwrap();
    }

    /// Save one destination's credential through the core's own call: the
    /// key in the keystore under `statsbiker.sync.<destination>`, the record
    /// with the last four characters.
    fn save_key_for(&mut self, destination: SyncDestination, now_ms: i64) {
        let view = set_credential_for(
            destination,
            &mut self.secrets,
            &mut self.records,
            &Secret::new(DUMMY_TOKEN),
            now_ms,
        )
        .expect("the credential saves in the in-memory keystore");
        assert_eq!(view.state, SyncCredentialState::Saved);
    }

    fn enqueue_for(&mut self, destination: SyncDestination, ride_id: &str, now_ms: i64) -> bool {
        enqueue_if_enabled(
            destination,
            &self.log,
            &self.switches,
            &mut self.queue,
            ride_id,
            now_ms,
        )
        .unwrap()
    }

    fn run_for(
        &mut self,
        destination: SyncDestination,
        credential: &mut RunCredential,
        now_ms: i64,
    ) -> SyncRunReport {
        run_due(
            SyncRunPorts {
                destination,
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
fn the_strava_destination_is_queued_under_its_own_switch_and_synced_with_the_upload_id() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-strava-0001", START_MS, 210);
    let now_ms = 1_797_444_010_000;

    // The Strava switches row is its own: the Intervals.icu switches off.
    assert!(!h.enqueue_for(STRAVA, ride.as_str(), now_ms));
    assert_eq!(h.queue.queue_row(&ride, STRAVA).unwrap(), None);

    h.strava_ride_upload(true);
    assert!(
        h.enqueue_for(STRAVA, ride.as_str(), now_ms),
        "the Strava switch enqueues the ride for Strava"
    );
    assert!(
        !h.enqueue_for(INTERVALS, ride.as_str(), now_ms),
        "the Intervals.icu switch is still off: nothing is queued there"
    );
    let row = h
        .queue
        .queue_row(&ride, STRAVA)
        .unwrap()
        .expect("one queue row for Strava");
    assert_eq!(row.destination, STRAVA);
    assert_eq!(row.queued_at_ms, i64::try_from(START_MS).unwrap());
    assert_eq!(h.queue.queue_row(&ride, INTERVALS).unwrap(), None);
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].destination, STRAVA);
    assert_eq!(audit[0].event, "queue");
    assert_eq!(audit[0].actor, SyncActor::Automatic);

    // The Strava key lives under its own keystore reference; the Intervals.icu
    // credential stays `none`.
    assert_eq!(credential_reference(STRAVA), "statsbiker.sync.strava");
    assert_eq!(credential_reference(INTERVALS), "statsbiker.sync.intervals");
    h.save_key_for(STRAVA, now_ms);
    assert_eq!(
        credential_state_for(STRAVA, &h.records, &h.secrets)
            .unwrap()
            .state,
        SyncCredentialState::Saved
    );
    assert_eq!(
        credential_state(&h.records, &h.secrets).unwrap().state,
        SyncCredentialState::None,
        "the Intervals.icu credential is a different one"
    );
    assert!(h.secrets.read("statsbiker.sync.strava").unwrap().is_some());

    // The Strava adapter's answer: the upload id is the remote id.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Uploaded,
        http_status: Some(201),
        remote_id: Some(UPLOAD_ID.to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let mut credential = RunCredential::saved();
    let report = h.run_for(STRAVA, &mut credential, now_ms + 1_000);
    assert_eq!(report.attempted, 1);
    assert_eq!(report.synced, 1);
    assert_eq!(report.failed, 0);
    assert_eq!(report.stop, None);

    let state = h
        .queue
        .ride_state(&ride, STRAVA)
        .unwrap()
        .expect("the Strava state row");
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(UPLOAD_ID));
    assert_eq!(state.uploaded_at_epoch_ms, Some(now_ms + 1_000));
    assert_eq!(h.queue.queue_row(&ride, STRAVA).unwrap(), None);
    assert_eq!(
        h.queue.ride_state(&ride, INTERVALS).unwrap(),
        None,
        "the Intervals.icu destination is untouched"
    );

    // One request, to the Strava destination, with the stable external_id and
    // the credential as a Secret.
    assert_eq!(h.upload.call_count(), 1);
    let requests = h.upload.requests();
    assert_eq!(requests[0].destination, STRAVA);
    assert_eq!(requests[0].external_id, "statsbiker:ride-strava-0001");
    assert_eq!(requests[0].api_key.expose(), DUMMY_TOKEN);

    // The audit rows of the attempt carry the Strava destination and no key.
    let audit = h.audit_rows();
    let upload_row = audit
        .iter()
        .find(|row| row.event == "upload")
        .expect("the upload audit row");
    assert_eq!(upload_row.destination, STRAVA);
    assert_eq!(upload_row.outcome, "uploaded");
    assert_eq!(upload_row.http_status, Some(201));
    for row in &audit {
        let text = format!(
            "{} {} {} {:?}",
            row.destination.word(),
            row.category,
            row.event,
            row.error_text
        );
        assert!(!text.contains(DUMMY_TOKEN), "{text}");
    }
    let state_text = format!("{:?}", h.queue.ride_state(&ride, STRAVA).unwrap());
    assert!(!state_text.contains(DUMMY_TOKEN), "{state_text}");
}

#[test]
fn a_429_with_the_rate_limit_answer_sets_the_wait_and_the_next_due_run_retries() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-strava-429", START_MS, 220);
    h.strava_ride_upload(true);
    let now_ms = 1_797_444_010_000;
    assert!(h.enqueue_for(STRAVA, ride.as_str(), now_ms));
    h.save_key_for(STRAVA, now_ms);

    // The destination's rate-limit answer: 429 with the wait the adapter read
    // out of the answer (235 s — the next quarter-hour window of the scripted
    // `Date` header, longer than the ladder's 1 min).
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::RateLimited,
        http_status: Some(429),
        remote_id: None,
        retry_after_s: Some(235),
        error_text: Some("429 Too Many Requests".to_string()),
    });
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::Uploaded,
        http_status: Some(201),
        remote_id: Some(UPLOAD_ID.to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let mut credential = RunCredential::saved();

    let first = h.run_for(STRAVA, &mut credential, now_ms);
    assert_eq!(first.attempted, 1);
    assert_eq!(first.failed, 1);
    assert_eq!(first.synced, 0);
    let state = h.queue.ride_state(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Failed);
    assert_eq!(state.http_status, Some(429));
    let row = h.queue.queue_row(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(row.attempts, 1);
    assert_eq!(
        row.next_attempt_at_ms,
        Some(now_ms + 235_000),
        "the rate-limit wait (235 s) wins over the ladder's 1 min"
    );
    assert_eq!(row.state, SyncState::Failed);
    let audit = h.audit_rows();
    let rate_limited = audit
        .iter()
        .find(|entry| entry.outcome == "rateLimited")
        .expect("the rate-limited audit row");
    assert_eq!(rate_limited.destination, STRAVA);
    assert_eq!(rate_limited.http_status, Some(429));

    // A due run before the wait elapsed makes no request.
    let early = h.run_for(STRAVA, &mut credential, now_ms + 234_999);
    assert_eq!(early.attempted, 0);
    assert_eq!(h.upload.call_count(), 1);

    // The due run at the wait retries with the same external_id and syncs.
    let second = h.run_for(STRAVA, &mut credential, now_ms + 235_000);
    assert_eq!(second.attempted, 1);
    assert_eq!(second.synced, 1);
    let state = h.queue.ride_state(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(UPLOAD_ID));
    assert_eq!(state.uploaded_at_epoch_ms, Some(now_ms + 235_000));
    assert_eq!(h.queue.queue_row(&ride, STRAVA).unwrap(), None);

    let requests = h.upload.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].external_id, requests[1].external_id);
    assert_eq!(requests[1].external_id, "statsbiker:ride-strava-429");
    assert!(requests.iter().all(|request| request.destination == STRAVA));
}

#[test]
fn a_401_on_strava_stops_that_destination_and_turns_only_its_credential_rejected() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-strava-401", START_MS, 230);
    let other = seed_free_ride(&mut h.log, "ride-strava-401-b", START_MS + 60_000, 231);
    h.strava_ride_upload(true);
    let now_ms = 1_797_444_010_000;
    assert!(h.enqueue_for(STRAVA, ride.as_str(), now_ms));
    assert!(h.enqueue_for(STRAVA, other.as_str(), now_ms));
    h.save_key_for(STRAVA, now_ms);
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::AuthRejected,
        http_status: Some(401),
        remote_id: None,
        retry_after_s: None,
        error_text: Some("401 Unauthorized".to_string()),
    });
    let mut credential = RunCredential::saved();
    let report = h.run_for(STRAVA, &mut credential, now_ms);
    assert_eq!(report.stop, Some(RunStop::AuthRejected));
    assert_eq!(
        h.upload.call_count(),
        1,
        "an auth refusal stops the queue: the second ride is not attempted"
    );
    assert_eq!(
        credential.state,
        SyncCredentialState::Rejected,
        "the run reports the rejected credential"
    );
    // The queue rows stay queued with no next attempt, the state row carries
    // the 401.
    let row = h.queue.queue_row(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(row.state, SyncState::Queued);
    assert_eq!(row.next_attempt_at_ms, None);
    let state = h.queue.ride_state(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Queued);
    assert_eq!(state.http_status, Some(401));
    let audit = h.audit_rows();
    let auth = audit
        .iter()
        .find(|entry| entry.event == "auth")
        .expect("the auth audit row");
    assert_eq!(auth.destination, STRAVA);
    assert_eq!(auth.outcome, "authRejected");

    // The shell persists the rejected word for that destination only.
    let rejected = mark_rejected_for(STRAVA, &mut h.records).expect("the rejection records");
    assert_eq!(rejected.state, SyncCredentialState::Rejected);
    assert_eq!(
        credential_state(&h.records, &h.secrets).unwrap().state,
        SyncCredentialState::None
    );
}

#[test]
fn earlier_rides_and_their_prompt_count_per_destination() {
    let mut h = Harness::new();
    let _a = seed_free_ride(&mut h.log, "ride-early-a", START_MS, 240);
    let _b = seed_free_ride(&mut h.log, "ride-early-b", START_MS + 60_000, 241);
    let now_ms = 1_797_445_000_000;

    assert_eq!(earlier_ride_count(STRAVA, &h.log, &h.queue).unwrap(), 2);
    assert_eq!(earlier_ride_count(INTERVALS, &h.log, &h.queue).unwrap(), 2);

    // The Strava switch on: the earlier rides are queued for Strava only, so
    // the Strava prompt counts none left and the Intervals.icu prompt still
    // sees both.
    h.strava_ride_upload(true);
    let queued = enqueue_earlier_rides(
        STRAVA,
        EarlierRidesAnswer::Upload,
        &h.log,
        &h.log,
        &h.switches,
        &mut h.queue,
        now_ms,
    )
    .unwrap();
    assert_eq!(queued, 2);
    assert_eq!(earlier_ride_count(STRAVA, &h.log, &h.queue).unwrap(), 0);
    assert_eq!(earlier_ride_count(INTERVALS, &h.log, &h.queue).unwrap(), 2);
    assert_eq!(h.queue.pending_count(STRAVA).unwrap(), 2);
    assert_eq!(h.queue.pending_count(INTERVALS).unwrap(), 0);
    assert!(
        h.audit_rows()
            .iter()
            .all(|row| row.destination == STRAVA && row.actor == SyncActor::Manual)
    );
}

#[test]
fn marking_the_strava_credential_rejected_leaves_the_intervals_icu_record_alone() {
    let mut h = Harness::new();
    let now_ms = 1_797_444_010_000;
    // No Strava record yet: marking it rejected is a loud store error.
    assert!(mark_rejected_for(STRAVA, &mut h.records).is_err());
    h.save_key_for(STRAVA, now_ms);
    assert_eq!(
        credential_state_for(STRAVA, &h.records, &h.secrets)
            .unwrap()
            .state,
        SyncCredentialState::Saved
    );
    assert_eq!(
        credential_state_for(INTERVALS, &h.records, &h.secrets)
            .unwrap()
            .state,
        SyncCredentialState::None
    );
    let rejected = mark_rejected_for(STRAVA, &mut h.records).expect("the rejection records");
    assert_eq!(rejected.state, SyncCredentialState::Rejected);
    assert_eq!(
        credential_state_for(INTERVALS, &h.records, &h.secrets)
            .unwrap()
            .state,
        SyncCredentialState::None
    );
    // The key itself never appears in the view's Debug.
    let debug = format!("{rejected:?}");
    assert!(!debug.contains(DUMMY_TOKEN), "{debug}");
}
