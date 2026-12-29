//! DATA-09, SYNC-13, SYNC-08 §6 (issue 419 BE) — the batch delete
//! `delete_rides`, the batch sync `sync_rides` and the `remoteTargets` read of
//! `ride_history`, end to end over a real temp store and the fake Intervals.icu
//! server.
//!
//! The shell is built through `Shell::from_runtime` over a fresh SQLite store
//! in a temp directory, the upload base URL pointed at the loopback
//! `FakeIntervalsServer` and the keystore replaced with the testkit double.
//! These tests prove the wiring: the batch delete removes every selected ride
//! with one `DELETE /api/v1/activity/{id}` each and one audit row each, keeps a
//! ride whose remote delete failed while the other rides are deleted, makes
//! zero requests for the default local batch, refuses an unconfirmed batch;
//! the batch sync queues only the selection at the store, skips a synced ride
//! with `alreadySynced` and stops at the switch with `switchOff`; and
//! `ride_history` names the destinations holding a remote copy of each ride.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{CREDENTIAL_REFERENCE, WorkoutLibrary};
use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_DELETE, AUDIT_EVENT_QUEUE, AUDIT_OUTCOME_QUEUED,
    AUDIT_OUTCOME_REMOTE_DELETE_FAILED, AUDIT_OUTCOME_REMOTE_DELETED, ControlMode, DeviceId,
    DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice, RideHeader, RideId,
    RideIntervention, Sample, SourceId, StartModeSource, SyncState, Watt,
};
use sb_ipc::HistoryQueryDto;
use sb_ports::{
    Capabilities, ClockPort, RetentionPort, RideLogPort, Secret, SecretPort, SyncActor,
    SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{
    FakeAnswer, FakeIntervalsServer, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock,
};

const DUMMY_KEY: &str = "test-key-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
const RIDE_A: &str = "ride-1797444000000";
const RIDE_B: &str = "ride-1797444600000";
const REMOTE_A: &str = "i55751783";
const REMOTE_B: &str = "i55751784";
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-batch-service-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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

/// Seed one finalised free ride straight into the store.
fn seed_ride(dir: &DataDir, raw: &str, started_at_ms: u64, power_w: u16) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride()
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer".to_string(),
        [DeviceRole::Power, DeviceRole::Cadence],
    )]);
    store.open_ride(&header).expect("the free ride opens");
    store
        .append(&ride, &[sample(1, 0, power_w), sample(2, 1_000, power_w)])
        .expect("the samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(2_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    ride
}

/// Turn `ride upload` on for `Intervals.icu`, save a credential record and
/// mark the ride `synced` with `remote_id` there.
fn mark_synced(dir: &DataDir, ride: &RideId, remote_id: &str) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .expect("ride upload switches on");
    store
        .save_credential_record(SyncDestination::Intervals, CREDENTIAL_REFERENCE, "7f2a", 1)
        .expect("the credential record is saved");
    store
        .record_uploaded(ride, SyncDestination::Intervals, remote_id, 1)
        .expect("the ride is marked synced");
}

/// Turn `ride upload` on for `Intervals.icu` with a saved credential record
/// only (the ride stays local-only).
fn enable_ride_upload(dir: &DataDir) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .expect("ride upload switches on");
    store
        .save_credential_record(SyncDestination::Intervals, CREDENTIAL_REFERENCE, "7f2a", 1)
        .expect("the credential record is saved");
}

/// Build the shell over `dir` with the fake server as the upload base URL and
/// the testkit keystore holding `DUMMY_KEY`.
fn shell_over(dir: &DataDir, base_url: String) -> Shell {
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let mut secrets = InMemorySecrets::new();
    secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .expect("the fake keystore holds the key");
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(secrets),
    };
    Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens")
}

fn ids(raw: &[&str]) -> Vec<String> {
    raw.iter().map(|id| (*id).to_string()).collect()
}

/// DATA-09, SYNC-13: the batch delete of two synced rides sends one
/// `DELETE /api/v1/activity/{id}` per ride with its stored remote id and the
/// saved key, removes both rides with their sync rows and leaves one audit row
/// per ride that outlives the deletes.
#[test]
fn data09_a_remote_batch_delete_removes_the_selection_and_audits_each_ride() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, format!(r#"{{"id":"{REMOTE_A}"}}"#)));
    server.script(FakeAnswer::new(200, format!(r#"{{"id":"{REMOTE_B}"}}"#)));
    let dir = DataDir::new("remote-ok");
    let a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);
    let b = seed_ride(&dir, RIDE_B, EPOCH_MS + 600_000, 220);
    mark_synced(&dir, &a, REMOTE_A);
    mark_synced(&dir, &b, REMOTE_B);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .delete_rides(&ids(&[RIDE_A, RIDE_B]), true, &ids(&["intervals"]))
        .expect("the batch deletes both rides");

    assert!(
        answer.failed.is_empty(),
        "no ride failed: {:?}",
        answer.failed
    );
    assert_eq!(
        answer
            .deleted
            .iter()
            .map(|deleted| deleted.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec![RIDE_A, RIDE_B]
    );
    for deleted in &answer.deleted {
        assert_eq!(deleted.remote.len(), 1);
        assert_eq!(deleted.remote[0].destination, "intervals");
        assert_eq!(deleted.remote[0].outcome, "deleted");
        assert_eq!(deleted.remote[0].http_status, Some(200));
        assert_eq!(deleted.deleted_at_epoch_ms, EPOCH_MS as i64);
    }

    assert_eq!(server.request_count(), 2, "one DELETE per ride");
    let requests = server.requests();
    assert_eq!(requests[0].method, "DELETE");
    assert_eq!(requests[0].path, format!("/api/v1/activity/{REMOTE_A}"));
    requests[0].assert_basic_auth(DUMMY_KEY);
    assert_eq!(requests[1].method, "DELETE");
    assert_eq!(requests[1].path, format!("/api/v1/activity/{REMOTE_B}"));

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    for ride in [&a, &b] {
        assert!(
            store.read_record(ride).expect("read").is_none(),
            "ride gone"
        );
        let deletion = store
            .ride_deletion(ride)
            .expect("tombstone read")
            .expect("the tombstone exists");
        assert_eq!(deletion.deleted_at_ms, EPOCH_MS);
        assert_eq!(deletion.reason.word(), "athlete");
        assert_eq!(
            store
                .ride_state(ride, SyncDestination::Intervals)
                .expect("state read"),
            None,
            "the working sync rows go with the ride"
        );
        let audit = store.audit_read(Some(ride)).expect("audit read");
        assert_eq!(audit.entries.len(), 1, "one audit row per ride");
        let entry = &audit.entries[0];
        assert_eq!(entry.category, AUDIT_CATEGORY_RIDE_UPLOAD);
        assert_eq!(entry.event, AUDIT_EVENT_DELETE);
        assert_eq!(entry.outcome, AUDIT_OUTCOME_REMOTE_DELETED);
        assert_eq!(entry.http_status, Some(200));
        assert_eq!(entry.actor, SyncActor::Manual);
        assert!(
            entry.error_text.is_none() || !entry.error_text.as_deref().unwrap().contains(DUMMY_KEY),
            "the key never reaches the audit row"
        );
    }
}

/// DATA-09, SYNC-13: a server 500 for the first ride fails only that ride
/// (kept with its `synced` state and one `remoteDeleteFailed` audit row) while
/// the second ride is deleted remotely and locally.
#[test]
fn data09_a_failed_remote_delete_keeps_that_ride_and_deletes_the_other() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(500, "boom"));
    server.script(FakeAnswer::new(200, format!(r#"{{"id":"{REMOTE_B}"}}"#)));
    let dir = DataDir::new("remote-mixed");
    let a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);
    let b = seed_ride(&dir, RIDE_B, EPOCH_MS + 600_000, 220);
    mark_synced(&dir, &a, REMOTE_A);
    mark_synced(&dir, &b, REMOTE_B);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .delete_rides(&ids(&[RIDE_A, RIDE_B]), true, &ids(&["intervals"]))
        .expect("one failing ride does not abort the batch");

    assert_eq!(answer.deleted.len(), 1);
    assert_eq!(answer.deleted[0].ride_id, RIDE_B);
    assert_eq!(answer.failed.len(), 1);
    assert_eq!(answer.failed[0].ride_id, RIDE_A);
    assert!(
        answer.failed[0]
            .message
            .contains("remote delete failed for intervals"),
        "{}",
        answer.failed[0].message
    );
    assert!(!answer.failed[0].message.contains(DUMMY_KEY));
    assert_eq!(server.request_count(), 2, "both remote deletes were tried");

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(store.read_record(&a).expect("read").is_some(), "ride stays");
    assert_eq!(store.ride_deletion(&a).expect("tombstone read"), None);
    let state = store
        .ride_state(&a, SyncDestination::Intervals)
        .expect("state read")
        .expect("the synced state stays");
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(REMOTE_A));
    let audit = store.audit_read(Some(&a)).expect("audit read");
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].outcome, AUDIT_OUTCOME_REMOTE_DELETE_FAILED);
    assert_eq!(audit.entries[0].actor, SyncActor::Manual);
    assert!(store.read_record(&b).expect("read").is_none(), "b gone");
    assert!(store.ride_deletion(&b).expect("tombstone").is_some());
}

/// DATA-09: the default batch delete (`remote = []`) makes zero HTTP requests
/// and still deletes every selected ride locally.
#[test]
fn data09_a_local_batch_delete_makes_zero_requests() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("local");
    let a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);
    let b = seed_ride(&dir, RIDE_B, EPOCH_MS + 600_000, 220);
    mark_synced(&dir, &a, REMOTE_A);
    mark_synced(&dir, &b, REMOTE_B);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .delete_rides(&ids(&[RIDE_A, RIDE_B]), true, &[])
        .expect("the local batch delete succeeds");

    assert_eq!(answer.deleted.len(), 2);
    assert!(answer.failed.is_empty());
    for deleted in &answer.deleted {
        assert!(deleted.remote.is_empty());
    }
    assert_eq!(server.request_count(), 0, "zero remote calls by default");
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(store.ride_deletion(&a).expect("tombstone").is_some());
    assert!(store.ride_deletion(&b).expect("tombstone").is_some());
}

/// DATA-09, Q29 = a: an unconfirmed batch delete is refused before anything is
/// called or written.
#[test]
fn data09_an_unconfirmed_batch_delete_is_refused_without_a_request() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("unconfirmed");
    let a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);
    mark_synced(&dir, &a, REMOTE_A);

    let shell = shell_over(&dir, server.base_url());
    let error = shell
        .delete_rides(&ids(&[RIDE_A]), false, &ids(&["intervals"]))
        .expect_err("an unconfirmed batch delete is refused");

    assert!(
        error.message.contains("cannot delete the ride"),
        "{}",
        error.message
    );
    assert!(!error.retryable);
    assert_eq!(server.request_count(), 0);
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(store.read_record(&a).expect("read").is_some());
    assert_eq!(store.ride_deletion(&a).expect("tombstone"), None);
}

/// SYNC-08 §6: `sync_rides` queues the selected local-only ride at the store
/// with one `queue` / `queued` audit row (actor `manual`) and skips the synced
/// ride with `alreadySynced` — and makes no HTTP request.
#[test]
fn sync08_batch_sync_queues_the_selection_and_skips_the_synced_ride() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("sync");
    let a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);
    let b = seed_ride(&dir, RIDE_B, EPOCH_MS + 600_000, 220);
    mark_synced(&dir, &b, REMOTE_B);
    enable_ride_upload(&dir);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .sync_rides(&ids(&[RIDE_A, RIDE_B]))
        .expect("the batch sync runs");

    assert_eq!(answer.queued, 1);
    assert_eq!(answer.stop, None);
    assert_eq!(answer.skipped.len(), 1);
    assert_eq!(answer.skipped[0].ride_id, RIDE_B);
    assert_eq!(answer.skipped[0].reason, "alreadySynced");

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    let job = store
        .queue_row(&a, SyncDestination::Intervals)
        .expect("queue read")
        .expect("the selected ride is queued");
    assert_eq!(job.state, SyncState::Queued);
    assert_eq!(job.attempts, 0);
    assert_eq!(
        store
            .queue_row(&b, SyncDestination::Intervals)
            .expect("queue read"),
        None,
        "a synced ride is never queued again"
    );
    let audit = store.audit_read(Some(&a)).expect("audit read");
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].category, AUDIT_CATEGORY_RIDE_UPLOAD);
    assert_eq!(audit.entries[0].event, AUDIT_EVENT_QUEUE);
    assert_eq!(audit.entries[0].outcome, AUDIT_OUTCOME_QUEUED);
    assert_eq!(audit.entries[0].actor, SyncActor::Manual);
    assert_eq!(server.request_count(), 0, "the command uploads nothing");
}

/// SYNC-08 §6, SYNC-16: with `ride upload` off the batch sync stops with
/// `switchOff` and queues nothing.
#[test]
fn sync08_batch_sync_with_ride_upload_off_stops_with_switch_off() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("sync-off");
    let a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .sync_rides(&ids(&[RIDE_A]))
        .expect("the batch stops at the switch");

    assert_eq!(answer.queued, 0);
    assert_eq!(answer.stop, Some("switchOff"));
    assert!(answer.skipped.is_empty());
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert_eq!(
        store
            .queue_row(&a, SyncDestination::Intervals)
            .expect("queue read"),
        None
    );
    assert_eq!(server.request_count(), 0);
}

/// DATA-09, SYNC-13: `ride_history` reports the `remoteTargets` of every row —
/// only the destination that holds a `synced` ride with a remote id.
#[test]
fn data09_history_reports_the_remote_targets_of_each_ride() {
    let dir = DataDir::new("targets");
    let _a = seed_ride(&dir, RIDE_A, EPOCH_MS, 210);
    let _b = seed_ride(&dir, RIDE_B, EPOCH_MS + 600_000, 220);
    mark_synced(&dir, &RideId::new(RIDE_A).unwrap(), REMOTE_A);

    let shell = shell_over(&dir, DEFAULT_UPLOAD_BASE_URL.to_owned());
    let history = shell
        .ride_history(&HistoryQueryDto {
            range: "all".to_owned(),
            workout_id: None,
            sort: "newest".to_owned(),
        })
        .expect("the history reads");
    let by_id = |raw: &str| {
        history
            .rides
            .iter()
            .find(|ride| ride.ride_id == raw)
            .unwrap_or_else(|| panic!("ride {raw} is listed"))
    };
    assert_eq!(by_id(RIDE_A).remote_targets, vec!["intervals"]);
    assert!(by_id(RIDE_B).remote_targets.is_empty());
}
