//! RC-07 shell surface — the retention, delete and duplicate/merge service
//! methods over a real temp store (DATA-07, DATA-09, RC-07, Q29 = a, Q30 = a,
//! Q36 = b, BE-41, BE-42).
//!
//! These tests build the shell with the testkit's fake trainer and a manual
//! clock (no feature gate), so they run in the default `cargo test --workspace`
//! coverage job and under `cargo test -p sb-shell-laptop --features sim`.
//! They prove: the policy persists and survives a reopen; the preview counts
//! the 13-month-old ride and not the 5-month-old one; a confirmed delete
//! removes the ride from history, detail and export while leaving the
//! tombstone (athlete or retention reason); an unconfirmed delete (single or
//! bulk) is refused and changes nothing; `delete_expired_rides` deletes the
//! store's own eligible set; the duplicate candidate list and the merge row
//! round-trip through the service.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ipc::{
    ExportFormatDto, HistoryQueryDto, MergeRidesDto, RetentionPolicyDto, RetentionStateDto,
};
use sb_ports::{DeletionReason, RetentionPort, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-retention-delete-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 2027-01-15T08:00:00Z — the manual clock's "now".
const NOW_MS: u64 = 1_800_000_000_000;
const DAY_MS: u64 = 86_400_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn history_all_newest() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_owned(),
        workout_id: None,
        sort: "newest".to_owned(),
    }
}

fn trainer_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Seed a finalised free ride in the store: header at `started_at_ms`, two
/// samples, the end mark one second in, and the finalisation index row.
fn seed_finalised_free_ride(dir: &DataDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Sim,
        StartModeSource::Carried,
    )
    .with_free_ride()
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the free ride opens");
    store
        .append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 215)])
        .expect("the free samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the free end mark commits");
    store.finalise(&ride).expect("the free ride finalises");
    ride
}

fn tombstone(dir: &DataDir, raw_id: &str) -> Option<sb_ports::RideDeletion> {
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens for the tombstone");
    store
        .ride_deletion(&RideId::new(raw_id).unwrap())
        .expect("the tombstone read succeeds")
}

fn assert_same_state(actual: &RetentionStateDto, expected: &RetentionStateDto) {
    assert_eq!(actual.policy, expected.policy);
    assert_eq!(actual.preview.policy, expected.preview.policy);
    assert_eq!(actual.preview.ride_count, expected.preview.ride_count);
}

#[test]
fn the_retention_policy_persists_and_survives_a_reopen() {
    let dir = DataDir::new("policy");
    seed_finalised_free_ride(&dir, "ride-13m", NOW_MS - 396 * DAY_MS);
    seed_finalised_free_ride(&dir, "ride-5m", NOW_MS - 152 * DAY_MS);
    let clock = Arc::new(ManualClock::new(NOW_MS));

    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");
    let fresh = shell.retention_state().expect("the fresh state reads");
    assert_eq!(fresh.policy, RetentionPolicyDto::KeepForever);
    assert_eq!(fresh.preview.policy, RetentionPolicyDto::KeepForever);
    assert_eq!(
        fresh.preview.ride_count, 0,
        "NFR-15: keepForever by default"
    );

    let saved = shell
        .save_retention_policy(RetentionPolicyDto::Months12)
        .expect("the policy write succeeds");
    assert_eq!(saved.policy, RetentionPolicyDto::Months12);
    assert_eq!(saved.preview.policy, RetentionPolicyDto::Months12);
    assert_eq!(saved.preview.ride_count, 1, "the 13-month-old ride only");
    assert_same_state(&shell.retention_state().unwrap(), &saved);

    // Writing the policy deletes nothing (NFR-15).
    let history = shell.ride_history(&history_all_newest()).unwrap();
    assert_eq!(history.matched_count, 2);
    shell.shutdown();
    drop(shell);

    // A fresh shell over the same store reads the stored policy back.
    let reopened = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the store reopens");
    assert_same_state(&reopened.retention_state().unwrap(), &saved);
    assert_eq!(
        reopened
            .ride_history(&history_all_newest())
            .unwrap()
            .matched_count,
        2
    );
    reopened.shutdown();
}

#[test]
fn the_preview_counts_the_13_month_ride_and_not_the_5_month_ride() {
    let dir = DataDir::new("preview");
    seed_finalised_free_ride(&dir, "ride-13m", NOW_MS - 396 * DAY_MS);
    seed_finalised_free_ride(&dir, "ride-5m", NOW_MS - 152 * DAY_MS);
    let clock = Arc::new(ManualClock::new(NOW_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let months12 = shell
        .retention_preview(RetentionPolicyDto::Months12)
        .unwrap();
    assert_eq!(months12.policy, RetentionPolicyDto::Months12);
    assert_eq!(months12.ride_count, 1, "only the 13-month-old ride");

    // The 5-month-old ride is inside both windows: 6 months counts the same one.
    let months6 = shell
        .retention_preview(RetentionPolicyDto::Months6)
        .unwrap();
    assert_eq!(months6.policy, RetentionPolicyDto::Months6);
    assert_eq!(months6.ride_count, 1);

    let keep = shell
        .retention_preview(RetentionPolicyDto::KeepForever)
        .unwrap();
    assert_eq!(keep.policy, RetentionPolicyDto::KeepForever);
    assert_eq!(keep.ride_count, 0, "keepForever never counts a ride");

    // NFR-15: counting wrote nothing — both rides stay stored, the policy stays
    // keepForever and no tombstone exists.
    assert_eq!(
        shell
            .ride_history(&history_all_newest())
            .unwrap()
            .matched_count,
        2
    );
    assert_eq!(
        shell.retention_state().unwrap().policy,
        RetentionPolicyDto::KeepForever
    );
    assert_eq!(tombstone(&dir, "ride-13m"), None);
    shell.shutdown();
}

#[test]
fn a_confirmed_delete_removes_the_ride_and_leaves_the_tombstone() {
    let dir = DataDir::new("delete");
    seed_finalised_free_ride(&dir, "ride-13m", NOW_MS - 396 * DAY_MS);
    seed_finalised_free_ride(&dir, "ride-5m", NOW_MS - 152 * DAY_MS);
    let clock = Arc::new(ManualClock::new(NOW_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let deleted = shell
        .delete_ride("ride-13m", true)
        .expect("the delete succeeds");
    assert_eq!(deleted.ride_id, "ride-13m");
    assert_eq!(deleted.deleted_at_epoch_ms, NOW_MS as i64);

    // Gone from history, detail and the export preview; the other ride stays.
    let history = shell.ride_history(&history_all_newest()).unwrap();
    assert_eq!(
        history
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-5m"]
    );
    let detail = shell
        .ride_detail("ride-13m")
        .expect_err("the detail is gone");
    assert!(!detail.retryable, "{}", detail.message);
    let export = shell
        .export_preview("ride-13m", ExportFormatDto::Fit)
        .expect_err("the export preview is refused");
    assert!(!export.retryable, "{}", export.message);

    // The tombstone outlives the rows it describes.
    let stone = tombstone(&dir, "ride-13m").expect("the tombstone row exists");
    assert_eq!(stone.ride_id.as_str(), "ride-13m");
    assert_eq!(stone.reason, DeletionReason::Athlete);
    assert_eq!(stone.deleted_at_ms, NOW_MS);
    assert!(
        stone.content_hash.starts_with("fnv1a64:"),
        "{}",
        stone.content_hash
    );
    assert_eq!(tombstone(&dir, "ride-5m"), None);

    // A second delete of the same ride is refused non-retryable.
    let twice = shell
        .delete_ride("ride-13m", true)
        .expect_err("a second delete is refused");
    assert!(!twice.retryable);
    assert!(
        twice.message.contains("already deleted"),
        "{}",
        twice.message
    );
    shell.shutdown();
}

#[test]
fn an_unconfirmed_delete_is_refused_single_and_bulk() {
    let dir = DataDir::new("unconfirmed");
    seed_finalised_free_ride(&dir, "ride-13m", NOW_MS - 396 * DAY_MS);
    seed_finalised_free_ride(&dir, "ride-5m", NOW_MS - 152 * DAY_MS);
    let clock = Arc::new(ManualClock::new(NOW_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let single = shell
        .delete_ride("ride-13m", false)
        .expect_err("an unconfirmed delete is refused");
    assert!(!single.retryable);
    assert!(
        single.message.contains("confirmation"),
        "{}",
        single.message
    );

    let bulk = shell
        .delete_expired_rides(RetentionPolicyDto::Months12, false)
        .expect_err("an unconfirmed bulk delete is refused");
    assert!(!bulk.retryable);
    assert!(bulk.message.contains("confirmation"), "{}", bulk.message);

    // Neither call deleted anything or left a tombstone.
    assert_eq!(
        shell
            .ride_history(&history_all_newest())
            .unwrap()
            .matched_count,
        2
    );
    assert_eq!(tombstone(&dir, "ride-13m"), None);
    assert_eq!(shell.ride_detail("ride-13m").unwrap().ride_id, "ride-13m");
    shell.shutdown();
}

#[test]
fn delete_expired_rides_deletes_the_store_eligible_set_with_the_retention_reason() {
    let dir = DataDir::new("expired");
    seed_finalised_free_ride(&dir, "ride-13m", NOW_MS - 396 * DAY_MS);
    seed_finalised_free_ride(&dir, "ride-5m", NOW_MS - 152 * DAY_MS);
    let clock = Arc::new(ManualClock::new(NOW_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let deleted = shell
        .delete_expired_rides(RetentionPolicyDto::Months12, true)
        .expect("the confirmed bulk delete succeeds");
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].ride_id, "ride-13m");
    assert_eq!(deleted[0].deleted_at_epoch_ms, NOW_MS as i64);

    let stone = tombstone(&dir, "ride-13m").expect("the tombstone row exists");
    assert_eq!(stone.reason, DeletionReason::Retention);
    assert_eq!(stone.deleted_at_ms, NOW_MS);
    assert_eq!(tombstone(&dir, "ride-5m"), None);

    let history = shell.ride_history(&history_all_newest()).unwrap();
    assert_eq!(
        history
            .rides
            .iter()
            .map(|ride| ride.ride_id.as_str())
            .collect::<Vec<_>>(),
        vec!["ride-5m"]
    );
    assert_eq!(
        shell
            .retention_preview(RetentionPolicyDto::Months12)
            .unwrap()
            .ride_count,
        0
    );

    // The stored policy is untouched by the delete, and a second call is empty.
    assert_eq!(
        shell.retention_state().unwrap().policy,
        RetentionPolicyDto::KeepForever
    );
    assert!(
        shell
            .delete_expired_rides(RetentionPolicyDto::Months12, true)
            .unwrap()
            .is_empty()
    );
    // keepForever names no ride and deletes nothing (NFR-15).
    assert!(
        shell
            .delete_expired_rides(RetentionPolicyDto::KeepForever, true)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        shell
            .ride_history(&history_all_newest())
            .unwrap()
            .matched_count,
        1
    );
    shell.shutdown();
}

#[test]
fn duplicate_candidates_and_merge_rides_round_trip_through_the_service() {
    let dir = DataDir::new("duplicates");
    seed_finalised_free_ride(&dir, "ride-dup-a", NOW_MS - DAY_MS);
    seed_finalised_free_ride(&dir, "ride-dup-b", NOW_MS - DAY_MS);
    let clock = Arc::new(ManualClock::new(NOW_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let candidates = shell.duplicate_candidates().expect("the candidates read");
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].primary_ride_id, "ride-dup-a");
    assert_eq!(candidates[0].duplicate_ride_id, "ride-dup-b");
    assert_eq!(candidates[0].reason, "sameStartAndDevices");
    assert_eq!(candidates[0].primary_sample_count, 2);
    assert_eq!(candidates[0].duplicate_sample_count, 2);
    assert!(candidates[0].content_hash.starts_with("fnv1a64:"));

    let merge = shell
        .merge_rides(&MergeRidesDto {
            primary_ride_id: "ride-dup-a".to_owned(),
            duplicate_ride_id: "ride-dup-b".to_owned(),
        })
        .expect("the merge succeeds");
    assert_eq!(merge.primary_ride_id, "ride-dup-a");
    assert_eq!(merge.duplicate_ride_id, "ride-dup-b");
    assert_eq!(merge.merged_at_epoch_ms, NOW_MS as i64);
    assert!(
        shell.duplicate_candidates().unwrap().is_empty(),
        "the merged pair is no longer a candidate"
    );

    let history = shell.ride_history(&history_all_newest()).unwrap();
    assert_eq!(history.matched_count, 1);
    assert_eq!(history.rides[0].ride_id, "ride-dup-a");
    assert_eq!(history.rides[0].merged_from, vec!["ride-dup-b".to_owned()]);
    // Both raw logs stay readable by id (Q36 = b: nothing is deleted).
    assert_eq!(
        shell.ride_detail("ride-dup-b").unwrap().ride_id,
        "ride-dup-b"
    );

    // Merging a ride into itself is refused non-retryable.
    let refused = shell
        .merge_rides(&MergeRidesDto {
            primary_ride_id: "ride-dup-a".to_owned(),
            duplicate_ride_id: "ride-dup-a".to_owned(),
        })
        .expect_err("a self merge is refused");
    assert!(!refused.retryable);
    shell.shutdown();
}

/// DATA-09, SYNC-13 (issue 419 BE): the batch delete over the service and the
/// fake Intervals.icu server — the first ride's remote delete answers 500 and
/// keeps that ride with its `synced` state and one `remoteDeleteFailed` audit
/// row, the second ride is deleted remotely and locally, and the default local
/// batch afterwards makes zero further requests.
#[test]
fn data09_a_batch_delete_keeps_a_ride_whose_remote_delete_failed_and_deletes_the_rest() {
    use sb_app::CREDENTIAL_REFERENCE;
    use sb_ports::{
        RideDeletion, Secret, SecretPort, SyncCredentialsPort, SyncDestination, SyncQueuePort,
        SyncSwitchKind, SyncSwitchesPort,
    };
    use sb_testkit::{FakeAnswer, FakeIntervalsServer, InMemorySecrets};

    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::new(500, "boom"));
    server.script(FakeAnswer::new(200, r#"{"id":"i55751785"}"#));
    let dir = DataDir::new("batch-delete");
    let first = seed_finalised_free_ride(&dir, "ride-batch-a", NOW_MS);
    let second = seed_finalised_free_ride(&dir, "ride-batch-b", NOW_MS + 60_000);
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        for (ride, remote) in [(&first, "i55751784"), (&second, "i55751785")] {
            store
                .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
                .expect("ride upload switches on");
            store
                .save_credential_record(SyncDestination::Intervals, CREDENTIAL_REFERENCE, "7f2a", 1)
                .expect("the credential record is saved");
            store
                .record_uploaded(ride, SyncDestination::Intervals, remote, 1)
                .expect("the ride is marked synced");
        }
    }
    let clock = Arc::new(ManualClock::new(NOW_MS));
    let mut secrets = InMemorySecrets::new();
    secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new("test-key-not-real"))
        .expect("the fake keystore holds the key");
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn sb_ports::ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: server.base_url(),
        secrets: Box::new(secrets),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    let answer = shell
        .delete_rides(
            &["ride-batch-a".to_owned(), "ride-batch-b".to_owned()],
            true,
            &["intervals".to_owned()],
        )
        .expect("the batch answers");
    assert_eq!(answer.deleted.len(), 1);
    assert_eq!(answer.deleted[0].ride_id, "ride-batch-b");
    assert_eq!(answer.deleted[0].remote.len(), 1);
    assert_eq!(answer.deleted[0].remote[0].outcome, "deleted");
    assert_eq!(answer.failed.len(), 1);
    assert_eq!(answer.failed[0].ride_id, "ride-batch-a");
    assert!(
        answer.failed[0]
            .message
            .contains("remote delete failed for intervals"),
        "{}",
        answer.failed[0].message
    );
    assert_eq!(server.request_count(), 2, "one DELETE per ride");
    assert_eq!(
        tombstone(&dir, "ride-batch-a").map(|deletion: RideDeletion| deletion.ride_id),
        None,
        "the failed ride stays"
    );
    assert!(tombstone(&dir, "ride-batch-b").is_some());

    // The default local batch makes zero further requests.
    let local = shell
        .delete_rides(&["ride-batch-a".to_owned()], true, &[])
        .expect("the local batch delete succeeds");
    assert_eq!(local.deleted.len(), 1);
    assert!(local.deleted[0].remote.is_empty());
    assert!(local.failed.is_empty());
    assert_eq!(
        server.request_count(),
        2,
        "the local batch makes no remote call"
    );
    assert!(tombstone(&dir, "ride-batch-a").is_some());
    shell.shutdown();
}
