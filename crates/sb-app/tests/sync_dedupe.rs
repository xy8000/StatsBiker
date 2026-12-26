//! BE-63 — duplicate suppression before upload (SYNC-04, SYNC-03, SYNC-02,
//! D-V4-9, D-V4-10): a ride already `synced` is never uploaded twice, a
//! re-recorded duplicate with the same content hash is suppressed with zero
//! requests and recorded `synced` naming the other ride's remote id with one
//! audit row, the server's 200 all-dups answer records `alreadySynced` with
//! the remote id from the body and claims no new activity, and the state the
//! screens see is the visible already-synced word (`synced`, not `localOnly`).
//!
//! The doubles are the testkit's: `InMemoryLog` (ride log, history, duplicates,
//! retention), `InMemorySyncSwitches`, `InMemorySyncQueue`, `InMemorySecrets`,
//! `FakeRideFile` and `FakeUpload` — no network, no adapter, no wall clock.

use sb_app::{
    AppError, CREDENTIAL_REFERENCE, RunCredential, Suppressed, SyncRunPorts, SyncRunReport,
    enqueue_if_enabled, run_due, run_now, suppress_duplicate,
};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, RideSyncWord, Sample, SourceId, StartModeSource,
    SyncState, Watt, projected_ride_sync_word, ride_sync_word,
};
use sb_ports::{
    RideLogPort, Secret, SecretPort, SyncActor, SyncDestination, SyncJob, SyncQueuePort,
    SyncSwitchKind, SyncSwitchesPort, UploadOutcome, UploadReport,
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
/// or the start), so two rides with the same `power_w` are the re-recorded
/// duplicate of each other.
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
        run_due(self.ports(), credential, now_ms).expect("the due run answers a report")
    }

    fn run_now(&mut self, credential: &mut RunCredential, now_ms: i64) -> SyncRunReport {
        run_now(self.ports(), credential, now_ms).expect("the manual run answers a report")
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

    fn audit_rows(&self) -> Vec<sb_ports::SyncAuditEntry> {
        self.queue.audit_read(None).unwrap().entries
    }

    fn content_hash(&self, ride: &RideId) -> String {
        self.log
            .finalisation(ride)
            .unwrap()
            .expect("the ride is finalised")
            .content_hash
    }
}

#[test]
fn a_re_recorded_duplicate_with_the_same_content_hash_is_suppressed_without_a_request() {
    let mut h = Harness::new();
    let original = seed_free_ride(&mut h.log, "ride-original", START_MS, 240);
    // The same recorded content under another ride id and another start: the
    // BE-41 content hash ignores identity and start time, so the two equal.
    let duplicate = seed_free_ride(&mut h.log, "ride-duplicate", START_MS + 3_600_000, 240);
    let duplicate_hash = h.content_hash(&duplicate);
    assert_eq!(
        h.content_hash(&original),
        duplicate_hash,
        "a re-recorded ride hashes the same as its original"
    );

    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    let mut credential = RunCredential::saved();

    // The original uploads: one request, `synced` with its remote id.
    assert!(h.enqueue(original.as_str(), 1_797_448_000_000).unwrap());
    let first = h.run(&mut credential, 1_797_448_010_000);
    assert_eq!(first.attempted, 1);
    assert_eq!(first.synced, 1);
    assert_eq!(first.suppressed, 0);
    assert_eq!(h.upload.call_count(), 1);
    let original_state = h.queue.ride_state(&original, DESTINATION).unwrap().unwrap();
    assert_eq!(original_state.state, SyncState::Synced);
    let remote_id = original_state
        .remote_id
        .clone()
        .expect("the original's remote id is recorded");

    // The re-recorded duplicate is queued and then suppressed: zero further
    // requests, recorded `synced` naming the original's remote id, one audit
    // row.
    assert!(h.enqueue(duplicate.as_str(), 1_797_448_020_000).unwrap());
    let now_ms = 1_797_448_030_000;
    let second = h.run(&mut credential, now_ms);
    assert_eq!(second.attempted, 0, "the duplicate is never attempted");
    assert_eq!(second.synced, 0);
    assert_eq!(second.suppressed, 1);
    assert_eq!(second.failed, 0);
    assert_eq!(
        h.upload.call_count(),
        1,
        "the destination saw only the original"
    );

    // The queue row is dropped; the state names the original's remote id.
    assert_eq!(h.queue.queue_row(&duplicate, DESTINATION).unwrap(), None);
    assert_eq!(h.queue.pending_count(DESTINATION).unwrap(), 0);
    let state = h
        .queue
        .ride_state(&duplicate, DESTINATION)
        .unwrap()
        .unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(remote_id.as_str()));
    assert_eq!(
        state.uploaded_at_epoch_ms,
        Some(now_ms),
        "the instant the core recorded the suppression"
    );
    assert_eq!(state.http_status, None, "no request, no HTTP status");
    assert_eq!(state.error_text, None);
    assert_eq!(state.content_hash.as_deref(), Some(duplicate_hash.as_str()));
    // The visible state is the already-synced one (`synced`, not `localOnly`).
    assert_eq!(
        projected_ride_sync_word(true, Some(state.state)),
        RideSyncWord::Synced
    );
    assert_eq!(ride_sync_word(Some(state.state)), RideSyncWord::Synced);

    // The audit log: queue + upload for the original, queue + suppression for
    // the duplicate.
    let audit = h.audit_rows();
    assert_eq!(audit.len(), 4);
    let suppressed = &audit[3];
    assert_eq!(suppressed.ride_id, Some(duplicate.clone()));
    assert_eq!(suppressed.at_ms, now_ms);
    assert_eq!(suppressed.destination, DESTINATION);
    assert_eq!(suppressed.category, "rideUpload");
    assert_eq!(suppressed.event, "sameContentHash");
    assert_eq!(suppressed.outcome, "suppressed");
    assert_eq!(suppressed.http_status, None);
    assert_eq!(suppressed.actor, SyncActor::Automatic);
    let detail = suppressed.error_text.as_deref().unwrap_or_default();
    assert!(
        detail.contains(original.as_str()),
        "the suppression row names the ride whose copy is already there: {detail}"
    );
    assert!(!detail.contains(DUMMY_KEY), "the key never reaches a row");
    // No audit row claims a new activity for the duplicate.
    assert!(
        audit
            .iter()
            .all(|row| row.outcome != "uploaded" || row.ride_id != Some(duplicate.clone())),
        "no row claims the duplicate was uploaded"
    );

    // A later due run and a manual `sync_now` make zero further requests and
    // leave the suppressed state as it is.
    let later = h.run(&mut credential, now_ms + 3_600_000);
    assert_eq!(later.attempted, 0);
    assert_eq!(later.suppressed, 0);
    assert_eq!(h.upload.call_count(), 1);
    let manual = h.run_now(&mut credential, now_ms + 3_610_000);
    assert_eq!(manual.attempted, 0);
    assert_eq!(manual.suppressed, 0);
    assert_eq!(h.upload.call_count(), 1);
    assert_eq!(
        h.queue
            .ride_state(&duplicate, DESTINATION)
            .unwrap()
            .unwrap(),
        state
    );
}

#[test]
fn two_duplicates_queued_together_upload_once_and_suppress_the_second() {
    let mut h = Harness::new();
    let first = seed_free_ride(&mut h.log, "ride-a-duplicate", START_MS, 250);
    let second = seed_free_ride(&mut h.log, "ride-b-duplicate", START_MS + 60_000, 250);
    assert_eq!(h.content_hash(&first), h.content_hash(&second));
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);

    assert!(h.enqueue(first.as_str(), 1_797_448_000_000).unwrap());
    assert!(h.enqueue(second.as_str(), 1_797_448_001_000).unwrap());
    let mut credential = RunCredential::saved();
    let now_ms = 1_797_448_010_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 1, "the older ride is uploaded once");
    assert_eq!(ran.synced, 1);
    assert_eq!(ran.suppressed, 1, "the younger duplicate is suppressed");
    assert_eq!(ran.failed, 0);
    assert_eq!(h.upload.call_count(), 1);
    assert_eq!(h.upload.requests()[0].ride_id, first);

    let first_state = h.queue.ride_state(&first, DESTINATION).unwrap().unwrap();
    let second_state = h.queue.ride_state(&second, DESTINATION).unwrap().unwrap();
    assert_eq!(first_state.state, SyncState::Synced);
    assert_eq!(second_state.state, SyncState::Synced);
    assert_eq!(second_state.remote_id, first_state.remote_id);
    assert_eq!(second_state.uploaded_at_epoch_ms, Some(now_ms));
    assert!(h.queue.queue_rows(DESTINATION).unwrap().is_empty());

    let audit = h.audit_rows();
    assert_eq!(
        audit.len(),
        4,
        "two queue rows, one upload, one suppression"
    );
    let suppressed: Vec<&sb_ports::SyncAuditEntry> = audit
        .iter()
        .filter(|row| row.outcome == "suppressed")
        .collect();
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].ride_id, Some(second.clone()));
    assert_eq!(suppressed[0].event, "sameContentHash");
    assert_eq!(suppressed[0].actor, SyncActor::Automatic);
}

#[test]
fn a_different_content_hash_is_not_suppressed() {
    let mut h = Harness::new();
    let first = seed_free_ride(&mut h.log, "ride-content-a", START_MS, 260);
    let other = seed_free_ride(&mut h.log, "ride-content-b", START_MS + 60_000, 261);
    assert_ne!(h.content_hash(&first), h.content_hash(&other));
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);

    assert!(h.enqueue(first.as_str(), 1_797_448_000_000).unwrap());
    assert!(h.enqueue(other.as_str(), 1_797_448_001_000).unwrap());
    let mut credential = RunCredential::saved();
    let ran = h.run(&mut credential, 1_797_448_010_000);
    assert_eq!(ran.attempted, 2, "different content uploads on its own");
    assert_eq!(ran.synced, 2);
    assert_eq!(ran.suppressed, 0);
    assert_eq!(h.upload.call_count(), 2);
    let first_state = h.queue.ride_state(&first, DESTINATION).unwrap().unwrap();
    let other_state = h.queue.ride_state(&other, DESTINATION).unwrap().unwrap();
    assert_eq!(first_state.state, SyncState::Synced);
    assert_eq!(other_state.state, SyncState::Synced);
    assert_ne!(
        first_state.remote_id, other_state.remote_id,
        "each content gets its own remote activity"
    );
    assert!(
        h.audit_rows().iter().all(|row| row.outcome != "suppressed"),
        "nothing was suppressed"
    );
}

#[test]
fn a_ride_already_synced_is_never_uploaded_twice_and_a_stale_queue_row_is_cleared() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-synced", START_MS, 270);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_448_000_000).unwrap());
    let mut credential = RunCredential::saved();
    let now_ms = 1_797_448_010_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.synced, 1);
    assert_eq!(h.upload.call_count(), 1);
    let synced = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(synced.state, SyncState::Synced);
    assert!(synced.remote_id.is_some());

    // (a) A stale queue row beside the `synced` state (a row that survived a
    // crash or a foreign write): the duplicate check clears the row, keeps
    // the synced state and remote id, makes no request and writes no audit
    // row — the run asks the same check for every job before its attempt.
    let job = SyncJob {
        ride_id: ride.clone(),
        destination: DESTINATION,
        queued_at_ms: i64::try_from(START_MS).unwrap(),
        attempts: 0,
        next_attempt_at_ms: None,
        state: SyncState::Queued,
        content_hash: h.content_hash(&ride),
    };
    let audit_before = h.audit_rows().len();
    let suppressed =
        suppress_duplicate(&mut h.queue, &job, now_ms + 1_000, SyncActor::Automatic).unwrap();
    assert_eq!(suppressed, Some(Suppressed::AlreadySynced));
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(
        h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap(),
        synced,
        "the synced state, remote id and upload instant stay untouched"
    );
    assert_eq!(
        h.audit_rows().len(),
        audit_before,
        "no audit row for an already-synced ride"
    );
    assert_eq!(h.upload.call_count(), 1);

    // A second due run has nothing to do: zero requests.
    let again = h.run(&mut credential, now_ms + 3_600_000);
    assert_eq!(again.attempted, 0);
    assert_eq!(again.suppressed, 0);
    assert_eq!(h.upload.call_count(), 1);
    assert_eq!(
        h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap(),
        synced
    );
}

#[test]
fn the_destinations_all_dups_answer_records_already_synced_with_the_remote_id_from_the_body() {
    let mut h = Harness::new();
    let ride = seed_free_ride(&mut h.log, "ride-server-dup", START_MS, 280);
    h.ride_upload(true);
    h.save_key(DUMMY_KEY);
    assert!(h.enqueue(ride.as_str(), 1_797_448_000_000).unwrap());
    // The server answers 200 all-dups: its file-hash/`external_id`
    // de-duplication found the ride already there.
    h.upload.push_answer(UploadReport {
        outcome: UploadOutcome::AlreadySynced,
        http_status: Some(200),
        remote_id: Some("i-from-body".to_string()),
        retry_after_s: None,
        error_text: None,
    });
    let mut credential = RunCredential::saved();
    let now_ms = 1_797_448_010_000;
    let ran = h.run(&mut credential, now_ms);
    assert_eq!(ran.attempted, 1, "the server's answer is an attempt");
    assert_eq!(ran.synced, 1);
    assert_eq!(
        ran.suppressed, 0,
        "the all-dups answer is the destination's own de-duplication, not a local suppression"
    );
    assert_eq!(h.upload.call_count(), 1);

    let state = h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i-from-body"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(now_ms));
    assert_eq!(h.queue.queue_row(&ride, DESTINATION).unwrap(), None);
    assert_eq!(
        projected_ride_sync_word(true, Some(state.state)),
        RideSyncWord::Synced
    );

    let audit = h.audit_rows();
    assert_eq!(audit.len(), 2);
    let row = &audit[1];
    assert_eq!(row.ride_id, Some(ride.clone()));
    assert_eq!(row.event, "upload");
    assert_eq!(row.outcome, "alreadySynced");
    assert_eq!(row.http_status, Some(200));
    assert_eq!(row.actor, SyncActor::Automatic);
    assert!(
        audit.iter().all(|entry| entry.outcome != "uploaded"),
        "no row claims a new activity was created"
    );

    // A later due run makes no further request; the ride stays synced with
    // the body's remote id.
    let again = h.run(&mut credential, now_ms + 60_000);
    assert_eq!(again.attempted, 0);
    assert_eq!(h.upload.call_count(), 1);
    assert_eq!(
        h.queue.ride_state(&ride, DESTINATION).unwrap().unwrap(),
        state
    );
}
