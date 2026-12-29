//! SYNC-13, Q48 = c (issue 417) — the `delete_ride` remote-delete service E2E
//! over a real temp store and the fake Intervals.icu server.
//!
//! The shell is built through `Shell::from_runtime` over a fresh SQLite store
//! in a temp directory, the upload base URL pointed at the loopback
//! `FakeIntervalsServer` and the keystore replaced with the testkit double.
//! These tests prove the wiring end to end: a synced ride with the checkbox
//! word `intervals` sends exactly one `DELETE /api/v1/activity/{id}` with the
//! stored key, removes the ride and its sync rows and leaves one audit row; a
//! server 500 keeps the ride and its `synced` state with one
//! `remoteDeleteFailed` row; the default delete makes zero requests; Strava
//! is refused before any request.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{CREDENTIAL_REFERENCE, WorkoutLibrary};
use sb_domain::{
    AUDIT_CATEGORY_RIDE_UPLOAD, AUDIT_EVENT_DELETE, AUDIT_OUTCOME_REMOTE_DELETE_FAILED,
    AUDIT_OUTCOME_REMOTE_DELETED, ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind,
    Metric, Millis, RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId,
    StartModeSource, SyncState, Watt,
};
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
const REMOTE_ID: &str = "i55751783";
const RIDE_ID: &str = "ride-1797444000000";
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-remote-delete-service-{tag}-{}-{}",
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
fn seed_ride(dir: &DataDir) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(RIDE_ID).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS,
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
        .append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 215)])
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

/// Turn `ride upload` on for `destination`, save a credential record and mark
/// the ride `synced` with `REMOTE_ID` there.
fn mark_synced(dir: &DataDir, ride: &RideId, destination: SyncDestination) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    store
        .set_sync_switch(destination, SyncSwitchKind::RideUpload, true)
        .expect("ride upload switches on");
    store
        .save_credential_record(destination, CREDENTIAL_REFERENCE, "7f2a", 1)
        .expect("the credential record is saved");
    store
        .record_uploaded(ride, destination, REMOTE_ID, 1)
        .expect("the ride is marked synced");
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

/// SYNC-13, Q48 = c: a synced Intervals.icu ride with the checkbox word
/// `intervals` sends exactly one `DELETE /api/v1/activity/{id}` with the saved
/// key, removes the ride and its sync rows and leaves one audit row that
/// outlives the delete — the key never appears in it.
#[test]
fn sync13_a_synced_ride_is_deleted_remotely_and_locally() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(200, format!(r#"{{"id":"{REMOTE_ID}"}}"#)));
    let dir = DataDir::new("ok");
    let ride = seed_ride(&dir);
    mark_synced(&dir, &ride, SyncDestination::Intervals);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .delete_ride_with_remote(RIDE_ID, true, &["intervals".to_string()])
        .expect("the remote and local delete succeed");

    assert_eq!(answer.ride_id, RIDE_ID);
    assert_eq!(answer.deleted_at_epoch_ms, EPOCH_MS as i64);
    assert_eq!(answer.remote.len(), 1);
    assert_eq!(answer.remote[0].destination, "intervals");
    assert_eq!(answer.remote[0].outcome, "deleted");
    assert_eq!(answer.remote[0].http_status, Some(200));

    assert_eq!(server.request_count(), 1, "exactly one DELETE");
    let captured = server.last_request().expect("the delete was captured");
    assert_eq!(captured.method, "DELETE");
    assert_eq!(captured.path, format!("/api/v1/activity/{REMOTE_ID}"));
    captured.assert_basic_auth(DUMMY_KEY);

    // The store: ride gone, tombstone written, sync rows gone, one audit row.
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(
        store.read_record(&ride).expect("read").is_none(),
        "ride gone"
    );
    let deletion = store
        .ride_deletion(&ride)
        .expect("tombstone read")
        .expect("the tombstone exists");
    assert_eq!(deletion.deleted_at_ms, EPOCH_MS);
    assert_eq!(deletion.reason.word(), "athlete");
    assert_eq!(
        store
            .ride_state(&ride, SyncDestination::Intervals)
            .expect("state read"),
        None,
        "the working sync rows go with the ride"
    );
    let audit = store.audit_read(Some(&ride)).expect("audit read");
    assert_eq!(audit.entries.len(), 1);
    let entry = &audit.entries[0];
    assert_eq!(entry.category, AUDIT_CATEGORY_RIDE_UPLOAD);
    assert_eq!(entry.event, AUDIT_EVENT_DELETE);
    assert_eq!(entry.outcome, AUDIT_OUTCOME_REMOTE_DELETED);
    assert_eq!(entry.http_status, Some(200));
    assert_eq!(entry.actor, SyncActor::Manual);
    let dto_text = format!(
        "{:?}",
        shell
            .sync_audit(Some(RIDE_ID.to_string()))
            .expect("the audit DTO reads")
    );
    assert!(
        !dto_text.contains(DUMMY_KEY),
        "the key never reaches the DTO"
    );
}

/// SYNC-13, Q48 = c: a server 500 keeps the ride, its `synced` state and the
/// remote id, writes no tombstone and records one `remoteDeleteFailed` audit
/// row; the answer is a named, retryable error.
#[test]
fn sync13_a_failed_remote_delete_keeps_the_ride() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(500, "boom"));
    let dir = DataDir::new("fail");
    let ride = seed_ride(&dir);
    mark_synced(&dir, &ride, SyncDestination::Intervals);

    let shell = shell_over(&dir, server.base_url());
    let error = shell
        .delete_ride_with_remote(RIDE_ID, true, &["intervals".to_string()])
        .expect_err("a 500 is a failed remote delete");

    assert!(
        error.message.contains("remote delete failed for intervals"),
        "the error names the destination and reason: {}",
        error.message
    );
    assert!(error.message.contains("failed"), "{}", error.message);
    assert!(error.retryable, "the athlete may retry");
    assert!(
        !error.message.contains(DUMMY_KEY),
        "the key is never in an ErrorDto"
    );
    assert_eq!(server.request_count(), 1);

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(
        store.read_record(&ride).expect("read").is_some(),
        "ride stays"
    );
    assert_eq!(store.ride_deletion(&ride).expect("tombstone read"), None);
    let state = store
        .ride_state(&ride, SyncDestination::Intervals)
        .expect("state read")
        .expect("the synced state stays");
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some(REMOTE_ID));
    let audit = store.audit_read(Some(&ride)).expect("audit read");
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].outcome, AUDIT_OUTCOME_REMOTE_DELETE_FAILED);
    assert_eq!(audit.entries[0].http_status, Some(500));
    assert_eq!(audit.entries[0].actor, SyncActor::Manual);
}

/// SYNC-13, Q48 = c: the default delete path (`Shell::delete_ride`, no remote
/// list) makes zero HTTP requests and still deletes the ride locally.
#[test]
fn sync13_the_default_delete_makes_zero_requests() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("local");
    let ride = seed_ride(&dir);
    mark_synced(&dir, &ride, SyncDestination::Intervals);

    let shell = shell_over(&dir, server.base_url());
    let answer = shell
        .delete_ride(RIDE_ID, true)
        .expect("the local delete succeeds");

    assert_eq!(answer.ride_id, RIDE_ID);
    assert!(answer.remote.is_empty());
    assert_eq!(server.request_count(), 0, "zero remote calls by default");
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(store.ride_deletion(&ride).expect("tombstone").is_some());
}

/// SYNC-13, Q48 = c: a Strava-synced ride is refused as a remote-delete target
/// before any request, and the ride stays untouched.
#[test]
fn sync13_strava_is_refused_without_a_request() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("strava");
    let ride = seed_ride(&dir);
    mark_synced(&dir, &ride, SyncDestination::Strava);

    let shell = shell_over(&dir, server.base_url());
    let error = shell
        .delete_ride_with_remote(RIDE_ID, true, &["strava".to_string()])
        .expect_err("Strava offers no remote delete");

    assert!(
        error
            .message
            .contains("remote delete unavailable for strava"),
        "{}",
        error.message
    );
    assert!(!error.retryable, "the refusal is not retryable");
    assert_eq!(server.request_count(), 0);
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert!(store.read_record(&ride).expect("read").is_some());
    assert_eq!(store.ride_deletion(&ride).expect("tombstone"), None);
    assert!(
        store
            .audit_read(Some(&ride))
            .expect("audit read")
            .entries
            .is_empty(),
        "nothing was attempted, so no audit row"
    );
}

/// SYNC-13, Q48 = c: the production default base URL constant is unchanged —
/// the test override is the only difference between this run and production.
#[test]
fn sync13_the_default_base_url_is_still_the_production_one() {
    assert_eq!(DEFAULT_UPLOAD_BASE_URL, "https://intervals.icu");
}
