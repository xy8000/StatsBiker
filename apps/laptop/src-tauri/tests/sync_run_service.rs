//! BE-62 — the shell's sync surface in the default build (no trainer adapter,
//! SYNC-01, SYNC-02, SYNC-06, SYNC-07, SYNC-09, Q51 = a, D-V4-9, D-V4-12).
//!
//! The feature-complete rehearsals live in `tests/sync_run.rs` behind `sim`;
//! this target drives the same shell surface with a seeded real temp store,
//! the testkit's `FakeTrainer` and `FakeIntervalsServer` so the sync runner,
//! commands and ride-fact projections are measured in the workspace test and
//! coverage jobs the same way `sync_upload_service.rs` covers the upload seam.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncConflictField,
    SyncConflictReason, SyncState, Watt,
};
use sb_ipc::HistoryQueryDto;
use sb_ports::{
    DeletionReason, KeystoreAvailability, PortError, RetentionPort, RideLogPort, Secret,
    SecretPort, SyncActor, SyncAuditEntry, SyncCredentialsPort, SyncDestination, SyncQueuePort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeAnswer, FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock};

const DUMMY_KEY: &str = "test-key-not-real";
const ROTATED_KEY: &str = "test-key-rotated-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-sync-run-service-{tag}-{}-{}",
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

/// Seed a finalised free ride straight into the store; `power_w` is the
/// recorded content (two seeds with the same power are the same ride content —
/// the BE-41 content hash ignores ride id and start time).
fn seed_stored_finalised_ride(
    dir: &DataDir,
    raw_id: &str,
    started_at_ms: u64,
    power_w: u16,
) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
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
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )]);
    store.open_ride(&header).expect("the free ride opens");
    store
        .append(&ride, &[sample(1, 0, power_w), sample(2, 1_000, power_w)])
        .expect("the samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    ride
}

fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    runtime_with_secrets(dir, clock, base_url, Box::new(InMemorySecrets::new()))
}

/// The runtime over the temp dir with an injected keystore port (the shell's
/// `Runtime::secrets` is overridable, BE-62), so a test can inspect what the
/// keystore double still holds after `disconnect`.
fn runtime_with_secrets(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    base_url: String,
    secrets: Box<dyn SecretPort + Send>,
) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets,
    }
}

/// The testkit's `InMemorySecrets` behind a shared handle: the shell owns the
/// port through `Runtime::secrets` and the test can still assert what the
/// keystore double holds (references only — never a value).
struct SharedSecrets(Arc<Mutex<InMemorySecrets>>);

impl SecretPort for SharedSecrets {
    fn availability(&self) -> KeystoreAvailability {
        self.0.lock().expect("secrets lock").availability()
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        self.0
            .lock()
            .expect("secrets lock")
            .store(reference, secret)
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        self.0.lock().expect("secrets lock").read(reference)
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        self.0.lock().expect("secrets lock").delete(reference)
    }
}

/// Queue `ride` straight in the store (the finish path's enqueue, without a
/// live ride) so the shell's runner and commands can be driven in the default
/// build. The queue row carries the ride's stored content hash, exactly as
/// BE-60's `enqueue_if_enabled` writes it — a placeholder hash would make two
/// unrelated seeds look like one duplicate to BE-63's suppression.
fn queue_ride(dir: &DataDir, ride: &RideId, started_at_ms: u64) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let content_hash = store
        .finalisation(ride)
        .expect("the finalisation index reads")
        .expect("the ride is finalised")
        .content_hash;
    store
        .enqueue(
            ride,
            SyncDestination::Intervals,
            i64::try_from(started_at_ms).unwrap(),
            &content_hash,
        )
        .expect("the queue row writes");
}

fn history_query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    }
}

fn wait_until_queue_empty(shell: &Shell) -> sb_ipc::SyncStatusDto {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = shell.sync_status().expect("sync_status answers");
        if status.queue.is_empty() {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "the sb-sync runner did not drain the queue in time: {status:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_default_build_sync_surface_switches_credentials_queue_and_ride_facts() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i60000001");
    let dir = DataDir::new("surface");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797444000000", EPOCH_MS, 210);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");

    // Fresh: not configured, four switches off, no credential.
    let fresh = shell.sync_status().expect("sync_status answers");
    assert_eq!(fresh.destination, "intervals");
    assert_eq!(fresh.state, "notConfigured");
    assert_eq!(fresh.credential.state, "none");
    assert_eq!(fresh.queue.len(), 0);
    assert!(fresh.switches.switches.iter().all(|switch| !switch.enabled));

    // An unknown switch word and a too-short key are both non-retryable.
    let bad_switch = shell
        .set_sync_switch("bogus", true)
        .expect_err("an unknown switch word is refused");
    assert!(!bad_switch.retryable);
    let short = shell
        .set_credential("abc")
        .expect_err("a key shorter than four characters is refused");
    assert!(!short.retryable);
    assert_eq!(
        shell.sync_status().expect("status").credential.state,
        "none"
    );

    // Save the key and switch ride upload on.
    let saved = shell
        .set_credential(DUMMY_KEY)
        .expect("the key saves in the in-memory keystore");
    assert_eq!(saved.credential.state, "saved");
    assert_eq!(saved.credential.last_four.as_deref(), Some("real"));
    let debug = format!("{saved:?}");
    assert!(!debug.contains(DUMMY_KEY), "{debug}");
    let switches = shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    assert!(
        switches
            .switches
            .iter()
            .find(|switch| switch.kind == "rideUpload")
            .is_some_and(|switch| switch.enabled)
    );

    // A queued ride: the status shows the row (start, state, no attempts), the
    // history reads pending while the detail carries the queued sync row.
    queue_ride(&dir, &ride, EPOCH_MS);
    let queued = shell.sync_status().expect("sync_status answers");
    assert_eq!(queued.state, "queued");
    assert_eq!(queued.queued_count, 1);
    assert_eq!(queued.queue.len(), 1);
    assert_eq!(queued.queue[0].ride_id, ride.as_str());
    assert_eq!(
        queued.queue[0].started_at_epoch_ms,
        i64::try_from(EPOCH_MS).unwrap()
    );
    assert_eq!(queued.queue[0].state, "queued");
    let detail_before = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail_before.sync[0].state, "queued");
    assert!(detail_before.uploads.is_empty());
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    let row = history
        .rides
        .iter()
        .find(|row| row.ride_id == ride.as_str())
        .expect("the ride is listed");
    assert_eq!(row.sync_state, "pending");

    // The automatic pass uploads it, fills the upload facts and the audit rows.
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let synced = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(synced.state, "synced");
    assert_eq!(synced.queue.len(), 0);
    assert_eq!(synced.last_synced_at_epoch_ms, Some(now_ms));
    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the upload was captured");
    request.assert_external_id(ride.as_str());
    request.assert_basic_auth(DUMMY_KEY);
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].destination, "intervals");
    assert_eq!(
        detail.uploads[0].external_id,
        format!("statsbiker:{}", ride.as_str())
    );
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i60000001"));
    assert_eq!(detail.uploads[0].uploaded_at_epoch_ms, Some(now_ms));
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    assert_eq!(
        history
            .rides
            .iter()
            .find(|row| row.ride_id == ride.as_str())
            .expect("the ride is listed")
            .sync_state,
        "synced"
    );
    let audit = shell
        .sync_audit(Some(ride.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(audit.total_count, 1);
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].outcome, "uploaded");
    assert_eq!(audit.entries[0].actor, "automatic");
    assert_eq!(audit.entries[0].destination, "intervals");
    assert_eq!(audit.entries[0].http_status, Some(201));
    assert_eq!(shell.sync_audit(None).expect("all rows").total_count, 1);
    let invalid = shell
        .sync_audit(Some(String::new()))
        .expect_err("an empty ride id is refused");
    assert!(!invalid.retryable);

    // `sync_now` with nothing queued makes no request. `repair_ride` is the
    // manual re-sync of SYNC-08 (BE-64): it sends the same `external_id` again
    // and the destination's all-dups answer keeps the ride `synced` with one
    // remote activity and the first upload instant.
    let _ = shell.sync_now().expect("sync_now answers");
    server.script_already_exists("i60000001");
    let repaired = shell
        .repair_ride(ride.as_str())
        .expect("repair_ride answers");
    assert_eq!(repaired.state, "synced");
    assert_eq!(repaired.queue.len(), 0);
    assert_eq!(server.request_count(), 2);
    let replayed = server.last_request().expect("the re-sync was captured");
    replayed.assert_external_id(ride.as_str());
    replayed.assert_basic_auth(DUMMY_KEY);
    let after_repair = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(after_repair.uploads.len(), 1);
    assert_eq!(
        after_repair.uploads[0].remote_id.as_deref(),
        Some("i60000001"),
        "the same remote activity is named"
    );
    assert_eq!(
        after_repair.uploads[0].uploaded_at_epoch_ms,
        Some(now_ms),
        "the upload instant of the first upload stays (D-V4-7)"
    );
    let audit = shell
        .sync_audit(Some(ride.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(
        audit.entries.last().expect("the re-sync row").outcome,
        "alreadySynced"
    );
    assert_eq!(
        audit.entries.last().expect("the re-sync row").actor,
        "manual"
    );
    let bad_repair = shell
        .repair_ride("not a ride id!")
        .expect_err("an invalid ride id is refused");
    assert!(!bad_repair.retryable);
    shell.shutdown();
}

#[test]
fn deleting_a_synced_or_queued_ride_clears_its_sync_rows_and_never_uploads_it_again() {
    // BE-67, SYNC-13: deleting a ride through the confirmed path removes its
    // queue and state rows in the same transaction as the tombstone, leaves
    // the audit rows, and neither a due run, a `sync_now`, a repair nor a
    // re-opened shell ever sends a request for it again.
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i67000001");
    let dir = DataDir::new("delete-sync");
    let synced = seed_stored_finalised_ride(&dir, "ride-1797444100000", EPOCH_MS, 215);
    let queued = seed_stored_finalised_ride(&dir, "ride-1797444101000", EPOCH_MS + 60_000, 225);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    // Upload the first ride so it carries a synced state, a remote id and an
    // upload instant; queue the second one without uploading it yet.
    queue_ride(&dir, &synced, EPOCH_MS);
    shell.sync_now().expect("sync_now answers");
    assert_eq!(server.request_count(), 1);
    let detail = shell
        .ride_detail(synced.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.uploads.len(), 1);
    queue_ride(&dir, &queued, EPOCH_MS + 60_000);
    let before_delete = shell.sync_status().expect("sync_status answers");
    assert_eq!(before_delete.queue.len(), 1);
    assert_eq!(before_delete.queue[0].ride_id, queued.as_str());

    // Delete the synced ride with the confirmed path: its sync rows are gone,
    // the tombstone and the audit rows stay.
    let deleted = shell
        .delete_ride(synced.as_str(), true)
        .expect("the synced ride is deleted");
    assert_eq!(deleted.ride_id, synced.as_str());
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        assert_eq!(
            store
                .queue_row(&synced, SyncDestination::Intervals)
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .ride_state(&synced, SyncDestination::Intervals)
                .unwrap(),
            None
        );
        assert!(store.ride_deletion(&synced).unwrap().is_some());
        assert_eq!(
            store.audit_read(Some(&synced)).unwrap().entries.len(),
            1,
            "the ride's audit rows remain"
        );
        assert_eq!(
            store
                .ride_state(&queued, SyncDestination::Intervals)
                .unwrap()
                .unwrap()
                .state,
            SyncState::Queued
        );
    }
    assert_eq!(
        shell
            .sync_audit(Some(synced.as_str().to_string()))
            .unwrap()
            .entries
            .len(),
        1
    );

    // The queued, never-uploaded ride is deleted too: its queue row goes with
    // the tombstone.
    let deleted_queued = shell
        .delete_ride(queued.as_str(), true)
        .expect("the queued ride is deleted");
    assert_eq!(deleted_queued.ride_id, queued.as_str());
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        assert_eq!(
            store
                .queue_row(&queued, SyncDestination::Intervals)
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .ride_state(&queued, SyncDestination::Intervals)
                .unwrap(),
            None
        );
        assert!(store.ride_deletion(&queued).unwrap().is_some());
        assert!(
            store
                .due(SyncDestination::Intervals, now_ms)
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(
        shell
            .sync_status()
            .expect("sync_status answers")
            .queue
            .len(),
        0
    );

    // A sync_now, a later due run and a repair make zero requests for either
    // deleted ride.
    let requests_before = server.request_count();
    let _ = shell.sync_now().expect("sync_now answers");
    let _ = shell
        .sync_tick(now_ms + 7_200_000)
        .expect("the due run answers");
    for ride in [synced.as_str(), queued.as_str()] {
        let refused = shell
            .repair_ride(ride)
            .expect_err("a tombstoned ride is refused by repair");
        assert!(!refused.retryable, "{refused:?}");
    }
    assert_eq!(server.request_count(), requests_before);
    shell.shutdown();

    // Re-opening the shell over the same store (a replay) uploads neither
    // ride: the tombstone is the record that they existed.
    let reopened_clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let reopened = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&reopened_clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell reopens");
    let _ = reopened.sync_now().expect("sync_now answers");
    let _ = reopened
        .sync_tick(now_ms + 7_200_000)
        .expect("the due run answers");
    assert!(reopened.repair_ride(synced.as_str()).is_err());
    assert!(reopened.repair_ride(queued.as_str()).is_err());
    assert_eq!(server.request_count(), requests_before);
    assert_eq!(
        reopened
            .sync_status()
            .expect("sync_status answers")
            .queue
            .len(),
        0
    );
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        assert_eq!(
            store.audit_read(Some(&synced)).unwrap().entries.len(),
            1,
            "the replay kept the ride's audit rows"
        );
    }
    reopened.shutdown();
}

#[test]
fn the_runner_thread_drains_a_queued_ride_in_the_default_build() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i60000002");
    let dir = DataDir::new("runner");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797444001000", EPOCH_MS, 210);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    queue_ride(&dir, &ride, EPOCH_MS);

    shell.start_sync_runner();
    assert!(shell.sync_thread_running());
    let status = wait_until_queue_empty(&shell);
    assert_eq!(status.state, "synced");
    assert_eq!(server.request_count(), 1);
    server
        .last_request()
        .expect("the upload was captured")
        .assert_external_id(ride.as_str());
    shell.shutdown();
}

#[test]
fn the_default_build_auth_stop_reject_switch_off_and_manual_retry() {
    let server = FakeIntervalsServer::start();
    server.script_status(401);
    server.script(FakeAnswer::retry_after_seconds(7_200));
    server.script_upload_created("i60000003");
    server.script_upload_created("i60000005");
    let dir = DataDir::new("stop");
    // Two rides with different recorded content (the BE-63 duplicate
    // suppression suppresses a second ride of the same content hash, so the
    // auth-stop rehearsal must not seed two identical rides).
    let ride_a = seed_stored_finalised_ride(&dir, "ride-1797444002000", EPOCH_MS, 210);
    let ride_b = seed_stored_finalised_ride(&dir, "ride-1797444003000", EPOCH_MS + 1_000, 215);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    queue_ride(&dir, &ride_a, EPOCH_MS);
    queue_ride(&dir, &ride_b, EPOCH_MS + 1_000);

    // 401 on the first ride: the credential is persisted rejected, the row
    // stays queued, the second row is not attempted.
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let stopped = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(stopped.credential.state, "rejected");
    assert_eq!(stopped.state, "failed");
    assert_eq!(stopped.queue.len(), 2);
    assert_eq!(server.request_count(), 1);
    let audit = shell
        .sync_audit(Some(ride_a.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(
        audit.entries.last().expect("auth row").outcome,
        "authRejected"
    );

    // Replacing the key resumes at the next pass; the first row's `external_id`
    // is the same one and the second row is attempted behind it.
    let rotated = shell.set_credential(ROTATED_KEY).expect("rotation saves");
    assert_eq!(rotated.credential.state, "saved");
    // Switch off keeps both rows and makes no attempt (Q51 = a) — the history
    // projection reads localOnly while off.
    shell
        .set_sync_switch("rideUpload", false)
        .expect("ride upload switches off");
    let off = shell.sync_tick(now_ms + 1_000).expect("sync_tick answers");
    assert_eq!(off.queue.len(), 2);
    assert_eq!(server.request_count(), 1);
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    for id in [ride_a.as_str(), ride_b.as_str()] {
        assert_eq!(
            history
                .rides
                .iter()
                .find(|row| row.ride_id == id)
                .expect("the ride is listed")
                .sync_state,
            "localOnly"
        );
    }

    // On again: ride A gets the scripted 429 and waits; ride B (also due) is
    // uploaded behind it. `sync_now` attempts ride A anyway (actor manual).
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on again");
    let ticked = shell.sync_tick(now_ms + 2_000).expect("sync_tick answers");
    assert_eq!(ticked.queue.len(), 1, "the 429 row of ride A waits");
    assert_eq!(ticked.queue[0].ride_id, ride_a.as_str());
    assert_eq!(ticked.queue[0].state, "failed");
    assert_eq!(server.request_count(), 3);
    let manual = shell.sync_now().expect("sync_now answers");
    assert_eq!(manual.state, "synced");
    assert_eq!(manual.queue.len(), 0);
    assert_eq!(server.request_count(), 4);
    let requests = server.requests();
    assert_eq!(
        requests[1].external_id().as_deref(),
        Some(format!("statsbiker:{}", ride_a.as_str()).as_str()),
        "the rejected attempt's row resumes with the same external_id"
    );
    let audit = shell
        .sync_audit(Some(ride_a.as_str().to_string()))
        .expect("sync_audit answers");
    let outcomes: Vec<&str> = audit.entries.iter().map(|e| e.outcome.as_str()).collect();
    assert!(outcomes.contains(&"rateLimited"));
    assert_eq!(audit.entries.last().expect("manual row").actor, "manual");

    // `repair_ride` of a finalised ride with no sync state queues and uploads
    // it (BE-64); a never-queued ride becomes queued and then synced.
    let ride_c = seed_stored_finalised_ride(&dir, "ride-1797444004000", EPOCH_MS + 2_000, 220);
    server.script_upload_created("i60000004");
    let repaired = shell
        .repair_ride(ride_c.as_str())
        .expect("repair_ride answers");
    assert_eq!(repaired.state, "synced");
    assert_eq!(repaired.queue.len(), 0);
    assert_eq!(server.request_count(), 5);
    let detail = shell
        .ride_detail(ride_c.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i60000004"));
    shell.shutdown();
}

#[test]
fn disconnect_removes_the_key_clears_the_record_and_switches_and_the_pending_ride_uploads_again_after_reconnect()
 {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i61000001");
    let dir = DataDir::new("disconnect");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797445000000", EPOCH_MS, 210);
    let handle = Arc::new(Mutex::new(InMemorySecrets::new()));
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_with_secrets(
            &dir,
            Arc::clone(&clock),
            server.base_url(),
            Box::new(SharedSecrets(Arc::clone(&handle))),
        ),
        SLOW_TICK,
    )
    .expect("the shell opens");

    // Save a key, switch all four on and queue a ride; one audit row exists
    // before the disconnect and must survive it.
    let saved = shell
        .set_credential(DUMMY_KEY)
        .expect("the key saves in the in-memory keystore");
    assert_eq!(saved.credential.state, "saved");
    for kind in [
        "metadata",
        "plannedWorkouts",
        "templateLibrary",
        "rideUpload",
    ] {
        shell
            .set_sync_switch(kind, true)
            .expect("the switch turns on");
    }
    queue_ride(&dir, &ride, EPOCH_MS);
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        store
            .audit_append(&SyncAuditEntry {
                ride_id: Some(ride.clone()),
                at_ms: i64::try_from(EPOCH_MS).unwrap() - 500,
                destination: SyncDestination::Intervals,
                category: "rideUpload".to_string(),
                event: "queue".to_string(),
                outcome: "queued".to_string(),
                http_status: None,
                error_text: Some("queued".to_string()),
                actor: SyncActor::Automatic,
            })
            .expect("the audit row appends");
    }

    let before = shell.sync_status().expect("sync_status answers");
    assert_eq!(before.credential.state, "saved");
    assert_eq!(
        handle.lock().expect("secrets lock").references(),
        vec!["statsbiker.sync.intervals".to_string()]
    );
    assert_eq!(before.queue.len(), 1);
    let original_start = before.queue[0].started_at_epoch_ms;
    assert_eq!(original_start, i64::try_from(EPOCH_MS).unwrap());
    let audit_before = shell
        .sync_audit(None)
        .expect("the audit log reads before the disconnect");
    assert_eq!(audit_before.total_count, 1);
    assert_eq!(server.request_count(), 0);

    // Disconnect: the key leaves the keystore, the record is cleared and all
    // four switches are off; the queue row, the ride and the audit row stay.
    let disconnected = shell.disconnect().expect("disconnect answers");
    assert_eq!(disconnected.credential.state, "none");
    assert!(!disconnected.credential.saved);
    assert_eq!(disconnected.credential.last_four, None);
    assert!(
        disconnected
            .switches
            .switches
            .iter()
            .all(|switch| !switch.enabled),
        "{disconnected:?}"
    );
    assert_eq!(disconnected.queue.len(), 1);
    assert_eq!(disconnected.queue[0].ride_id, ride.as_str());
    assert_eq!(disconnected.queue[0].started_at_epoch_ms, original_start);
    assert_eq!(disconnected.queued_count, 1);
    assert!(
        handle.lock().expect("secrets lock").references().is_empty(),
        "the key is gone from the keystore double"
    );
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        assert_eq!(
            store
                .credential_record(SyncDestination::Intervals)
                .expect("the record reads"),
            None,
            "the credential record is cleared"
        );
    }
    let audit_after = shell
        .sync_audit(None)
        .expect("the audit log reads after the disconnect");
    assert_eq!(audit_after, audit_before, "no audit row is deleted");
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("the ride is still there");
    assert_eq!(detail.ride_id, ride.as_str());
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    assert_eq!(
        history
            .rides
            .iter()
            .find(|row| row.ride_id == ride.as_str())
            .expect("the ride is listed")
            .sync_state,
        "localOnly",
        "a disconnected ride reads local only"
    );

    // A due run while disconnected makes zero requests and changes nothing.
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let due = shell
        .sync_tick(now_ms + 1_000)
        .expect("the due run answers");
    assert_eq!(
        server.request_count(),
        0,
        "zero requests while disconnected"
    );
    assert_eq!(due.credential.state, "none");
    assert!(due.switches.switches.iter().all(|switch| !switch.enabled));
    assert_eq!(due.queue.len(), 1);
    assert_eq!(server.request_count(), 0);
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    assert_eq!(
        history
            .rides
            .iter()
            .find(|row| row.ride_id == ride.as_str())
            .expect("the ride is listed")
            .sync_state,
        "localOnly"
    );

    // Reconnect: switch ride upload back on and set the key again; the pending
    // ride uploads with its original timestamp and the same `external_id`.
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on again");
    let resaved = shell
        .set_credential(ROTATED_KEY)
        .expect("the key saves again");
    assert_eq!(resaved.credential.state, "saved");
    assert_eq!(resaved.queue.len(), 1);
    assert_eq!(
        resaved.queue[0].started_at_epoch_ms, original_start,
        "the pending row keeps its original timestamp"
    );
    assert_eq!(
        server.request_count(),
        0,
        "no automatic attempt until the due pass runs"
    );
    let synced = shell
        .sync_tick(now_ms + 2_000)
        .expect("the due run answers");
    assert_eq!(synced.state, "synced");
    assert_eq!(synced.queue.len(), 0);
    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the upload was captured");
    request.assert_external_id(ride.as_str());
    request.assert_basic_auth(ROTATED_KEY);
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(
        detail.uploads[0].external_id,
        format!("statsbiker:{}", ride.as_str())
    );
    assert_eq!(detail.uploads[0].uploaded_at_epoch_ms, Some(now_ms + 2_000));

    // The key appears in no audit row and in no answer DTO.
    let audit = shell.sync_audit(None).expect("sync_audit answers");
    let audit_json = serde_json::to_string(&audit).expect("the audit serialises");
    let status_json = serde_json::to_string(&synced).expect("the status serialises");
    let detail_json = serde_json::to_string(&detail).expect("the detail serialises");
    for text in [&audit_json, &status_json, &detail_json] {
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains(ROTATED_KEY), "{text}");
    }
    for entry in &audit.entries {
        let text = format!("{entry:?}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
        assert!(!text.contains(ROTATED_KEY), "{text}");
    }
    shell.shutdown();
}

#[test]
fn the_default_build_refuses_a_missing_keystore_and_saves_nothing() {
    let dir = DataDir::new("no-keystore");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let mut runtime = runtime_in(&dir, Arc::clone(&clock), "http://127.0.0.1:9".to_string());
    runtime.secrets = Box::new(InMemorySecrets::unavailable());
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    let error = shell
        .set_credential(DUMMY_KEY)
        .expect_err("no keystore refuses the key");
    assert!(!error.retryable);
    assert!(!error.message.contains(DUMMY_KEY));
    let status = shell.sync_status().expect("sync_status answers");
    assert_eq!(status.credential.state, "none");
    assert!(!status.credential.saved);
    assert_eq!(status.credential.last_four, None);
    shell.shutdown();
}

/// BE-63 — duplicate suppression through the shell (SYNC-04): a re-recorded
/// duplicate with the same content hash is suppressed with zero requests, the
/// queue row is dropped, one `sameContentHash` / `suppressed` audit row names
/// the original, and the ride reads the visible already-synced state
/// (`synced`, not `localOnly`) carrying the original's remote id.
#[test]
fn a_re_recorded_duplicate_is_suppressed_without_a_request_and_reads_synced() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i60000010");
    let dir = DataDir::new("dedupe");
    // Same recorded content (same power), different ride id and start: the
    // BE-41 content hash ignores identity and start time, so the second is
    // the re-recorded duplicate of the first.
    let original = seed_stored_finalised_ride(&dir, "ride-1797446000000", EPOCH_MS, 230);
    let duplicate = seed_stored_finalised_ride(&dir, "ride-1797446001000", EPOCH_MS + 600_000, 230);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    queue_ride(&dir, &original, EPOCH_MS);

    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let synced = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(synced.state, "synced");
    assert_eq!(server.request_count(), 1);
    let original_detail = shell
        .ride_detail(original.as_str())
        .expect("ride detail answers");
    assert_eq!(original_detail.uploads.len(), 1);
    let remote_id = original_detail.uploads[0]
        .remote_id
        .clone()
        .expect("the original's remote id is recorded");

    // The duplicate is queued and then suppressed: no second request and the
    // queue row is dropped.
    queue_ride(&dir, &duplicate, EPOCH_MS + 600_000);
    let after = shell
        .sync_tick(now_ms + 600_000)
        .expect("sync_tick answers");
    assert_eq!(after.queue.len(), 0, "the suppressed queue row is dropped");
    assert_eq!(server.request_count(), 1, "the duplicate makes no request");

    // The visible state on the detail and the history is the already-synced
    // one, naming the original's remote id and the instant it was recorded.
    let detail = shell
        .ride_detail(duplicate.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(
        detail.uploads[0].remote_id.as_deref(),
        Some(remote_id.as_str())
    );
    assert_eq!(
        detail.uploads[0].uploaded_at_epoch_ms,
        Some(now_ms + 600_000)
    );
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    assert_eq!(
        history
            .rides
            .iter()
            .find(|row| row.ride_id == duplicate.as_str())
            .expect("the duplicate is listed")
            .sync_state,
        "synced",
        "the ride reads synced, not localOnly"
    );

    // One audit row on the duplicate: `sameContentHash` / `suppressed`,
    // naming the original and claiming no HTTP answer or new activity.
    let audit = shell
        .sync_audit(Some(duplicate.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(audit.entries.len(), 1);
    assert_eq!(audit.entries[0].destination, "intervals");
    assert_eq!(audit.entries[0].category, "rideUpload");
    assert_eq!(audit.entries[0].event, "sameContentHash");
    assert_eq!(audit.entries[0].outcome, "suppressed");
    assert_eq!(audit.entries[0].http_status, None);
    let note = audit.entries[0].error_text.as_deref().unwrap_or_default();
    assert!(note.contains(original.as_str()), "{note}");
    assert!(!note.contains(DUMMY_KEY), "{note}");

    // A later due pass makes no further request and leaves the state as it is.
    let again = shell
        .sync_tick(now_ms + 3_600_000)
        .expect("sync_tick answers");
    assert_eq!(again.queue.len(), 0);
    assert_eq!(server.request_count(), 1);
    shell.shutdown();
}

/// BE-64 — manual re-sync and repair per ride and destination (SYNC-08,
/// SYNC-05, D-V4-7, D-V4-10): a failed ride behind a 2 h wait is repaired at
/// once with actor `manual` on the audit rows, a second repair sends the same
/// `external_id` and the fake server's all-dups answer keeps it `synced` with
/// one remote activity, a never-uploaded finalised ride is queued and
/// uploaded, a tombstoned ride is refused with nothing written, and a
/// `remoteMissing` ride is re-uploaded with a new remote id — and no audit
/// row, status or detail answer carries the key.
#[test]
fn repair_resets_a_failed_wait_repeats_idempotently_refuses_a_tombstone_and_re_uploads_remote_missing()
 {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::retry_after_seconds(7_200));
    let dir = DataDir::new("repair-full");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797447000000", EPOCH_MS, 250);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    queue_ride(&dir, &ride, EPOCH_MS);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    // The automatic pass walks into a 429 with `Retry-After: 2 h`: the row
    // waits behind a 2 h step and counts its first attempt.
    let failed = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(failed.state, "failed");
    assert_eq!(failed.queue.len(), 1);
    assert_eq!(failed.queue[0].attempts, 1);
    assert_eq!(
        failed.queue[0].next_attempt_at_epoch_ms,
        Some(now_ms + 7_200_000)
    );
    assert_eq!(server.request_count(), 1);

    // Repair: resets the wait and uploads at once, with actor `manual` on the
    // repair row and the attempt row.
    server.script_upload_created("i70000001");
    let repaired = shell
        .repair_ride(ride.as_str())
        .expect("repair_ride answers");
    assert_eq!(repaired.state, "synced");
    assert_eq!(repaired.queue.len(), 0);
    assert_eq!(server.request_count(), 2);
    server
        .last_request()
        .expect("the repair upload was captured")
        .assert_external_id(ride.as_str());
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i70000001"));
    assert_eq!(detail.uploads[0].uploaded_at_epoch_ms, Some(now_ms));
    let audit = shell
        .sync_audit(Some(ride.as_str().to_string()))
        .expect("sync_audit answers");
    let events: Vec<(&str, &str, &str)> = audit
        .entries
        .iter()
        .map(|entry| (entry.event.as_str(), entry.outcome.as_str(), entry.actor))
        .collect();
    assert_eq!(
        events,
        vec![
            ("upload", "rateLimited", "automatic"),
            ("repair", "queued", "manual"),
            ("upload", "uploaded", "manual"),
        ]
    );
    let repair_row = &audit.entries[1];
    assert_eq!(repair_row.category, "rideUpload");
    assert_eq!(repair_row.destination, "intervals");
    assert_eq!(repair_row.http_status, None);
    assert_eq!(repair_row.error_text, None);

    // A second repair sends the same `external_id`; the fake server answers the
    // documented 200 all-dups naming the same remote id → `synced`, still one
    // remote activity and the first upload instant (D-V4-7).
    server.script_already_exists("i70000001");
    let again = shell
        .repair_ride(ride.as_str())
        .expect("the second repair answers");
    assert_eq!(again.state, "synced");
    assert_eq!(again.queue.len(), 0);
    assert_eq!(server.request_count(), 3);
    let requests = server.requests();
    assert_eq!(
        requests[1].external_id(),
        requests[2].external_id(),
        "the same stable external_id on every repair"
    );
    assert_eq!(
        requests[2].external_id().as_deref(),
        Some(format!("statsbiker:{}", ride.as_str()).as_str())
    );
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i70000001"));
    assert_eq!(
        detail.uploads[0].uploaded_at_epoch_ms,
        Some(now_ms),
        "the upload instant of the first upload stays"
    );
    let audit = shell
        .sync_audit(Some(ride.as_str().to_string()))
        .expect("sync_audit answers");
    let entries = &audit.entries;
    assert_eq!(entries[entries.len() - 2].event, "repair");
    assert_eq!(entries[entries.len() - 2].outcome, "queued");
    assert_eq!(entries[entries.len() - 2].actor, "manual");
    assert_eq!(entries[entries.len() - 1].event, "upload");
    assert_eq!(entries[entries.len() - 1].outcome, "alreadySynced");
    assert_eq!(entries[entries.len() - 1].actor, "manual");
    assert_eq!(entries[entries.len() - 1].http_status, Some(200));

    // A finalised ride that was never queued: repair queues and uploads it.
    let never = seed_stored_finalised_ride(&dir, "ride-1797447001000", EPOCH_MS + 1_000, 255);
    server.script_upload_created("i70000002");
    let uploaded = shell
        .repair_ride(never.as_str())
        .expect("repair_ride answers");
    assert_eq!(uploaded.state, "synced");
    assert_eq!(uploaded.queue.len(), 0);
    assert_eq!(server.request_count(), 4);
    server
        .last_request()
        .expect("the upload was captured")
        .assert_external_id(never.as_str());
    let never_detail = shell
        .ride_detail(never.as_str())
        .expect("ride detail answers");
    assert_eq!(never_detail.uploads.len(), 1);
    assert_eq!(
        never_detail.uploads[0].remote_id.as_deref(),
        Some("i70000002")
    );

    // A tombstoned ride is refused non-retryably: no request, no audit row,
    // no queue row.
    let tombstoned = seed_stored_finalised_ride(&dir, "ride-1797447002000", EPOCH_MS + 2_000, 260);
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        store
            .delete_ride(&tombstoned, true, DeletionReason::Athlete, EPOCH_MS + 3_000)
            .expect("the confirmed delete writes the tombstone");
    }
    let audit_before = shell
        .sync_audit(Some(tombstoned.as_str().to_string()))
        .expect("sync_audit answers");
    let refused = shell
        .repair_ride(tombstoned.as_str())
        .expect_err("a tombstoned ride is refused");
    assert!(!refused.retryable);
    assert!(!refused.message.contains(DUMMY_KEY));
    assert_eq!(server.request_count(), 4);
    let audit_after = shell
        .sync_audit(Some(tombstoned.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(
        audit_after, audit_before,
        "no audit row for a refused repair"
    );
    assert_eq!(
        shell
            .sync_status()
            .expect("sync_status answers")
            .queue
            .len(),
        0
    );

    // A `remoteMissing` conflict: repair is the path that re-uploads the ride
    // and records the new remote id.
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        store
            .record_conflict(
                &ride,
                SyncDestination::Intervals,
                SyncConflictReason::RemoteMissing,
                &[],
                now_ms + 10_000,
            )
            .expect("the conflict records");
    }
    let conflicted = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(conflicted.sync[0].state, "conflict");
    server.script_upload_created("i70000003");
    let reuploaded = shell
        .repair_ride(ride.as_str())
        .expect("repair_ride answers");
    assert_eq!(reuploaded.state, "synced");
    assert_eq!(reuploaded.queue.len(), 0);
    assert_eq!(server.request_count(), 5);
    server
        .last_request()
        .expect("the repair upload was captured")
        .assert_external_id(ride.as_str());
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(
        detail.uploads[0].remote_id.as_deref(),
        Some("i70000003"),
        "the new remote id is recorded"
    );
    let persisted = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let state = persisted
        .ride_state(&ride, SyncDestination::Intervals)
        .expect("the state reads")
        .expect("the state row exists");
    assert_eq!(state.state, sb_domain::SyncState::Synced);
    assert!(!state.remote_missing, "the missing flag is cleared");

    // The key appears in no audit row and in no answer DTO.
    let audit = shell.sync_audit(None).expect("sync_audit answers");
    let audit_json = serde_json::to_string(&audit).expect("the audit serialises");
    let status_json = serde_json::to_string(&reuploaded).expect("the status serialises");
    let detail_json = serde_json::to_string(&detail).expect("the detail serialises");
    for text in [&audit_json, &status_json, &detail_json] {
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
    for entry in &audit.entries {
        let text = format!("{entry:?}");
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
    shell.shutdown();
}

/// Seed a `remoteEdited` conflict for `ride` in the store the shell holds (the
/// remote check of BE-65 writes the same rows through the same port).
fn record_conflict_row(dir: &DataDir, ride: &RideId, remote_name: &str, at_ms: i64) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    store
        .record_conflict(
            ride,
            SyncDestination::Intervals,
            SyncConflictReason::RemoteEdited,
            &[SyncConflictField {
                field: "name".to_string(),
                local_value: "Free ride".to_string(),
                remote_value: remote_name.to_string(),
            }],
            at_ms,
        )
        .expect("the conflict records");
}

#[test]
fn conflict_resolution_keeps_local_and_keeps_remote_metadata_without_touching_the_ride_or_the_remote()
 {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("conflict-keep");
    let local_ride = seed_stored_finalised_ride(&dir, "ride-1797448000000", EPOCH_MS, 211);
    let remote_ride = seed_stored_finalised_ride(&dir, "ride-1797448001000", EPOCH_MS + 1_000, 212);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    // Upload both rides over the fake server.
    server.script_upload_created("i80000001");
    queue_ride(&dir, &local_ride, EPOCH_MS);
    shell.sync_now().expect("sync_now answers");
    server.script_upload_created("i80000002");
    queue_ride(&dir, &remote_ride, EPOCH_MS + 1_000);
    shell.sync_now().expect("sync_now answers");
    assert_eq!(server.request_count(), 2);

    // --- keepLocal ---------------------------------------------------------
    record_conflict_row(&dir, &local_ride, "Free ride (edited)", now_ms + 10_000);
    let conflict = shell
        .sync_conflict(local_ride.as_str())
        .expect("sync_conflict answers");
    assert_eq!(conflict.ride_id, local_ride.as_str());
    assert_eq!(conflict.destination, "intervals");
    assert_eq!(conflict.reason, "remoteEdited");
    assert_eq!(conflict.detected_at_epoch_ms, now_ms + 10_000);
    assert_eq!(conflict.fields.len(), 1);
    assert_eq!(conflict.fields[0].field, "name");
    assert_eq!(conflict.fields[0].local_value, "Free ride");
    assert_eq!(conflict.fields[0].remote_value, "Free ride (edited)");
    let before_detail = shell
        .ride_detail(local_ride.as_str())
        .expect("ride detail answers");
    assert_eq!(before_detail.sync[0].state, "conflict");
    let record_before = SqliteStore::open_in_data_dir(dir.path())
        .expect("the store opens")
        .read_record(&local_ride)
        .expect("the ride reads");
    let audit_before = shell
        .sync_audit(Some(local_ride.as_str().to_string()))
        .expect("sync_audit answers")
        .entries
        .len();
    let requests_before = server.request_count();

    let status = shell
        .resolve_conflict(local_ride.as_str(), "keepLocal")
        .expect("keepLocal resolves");
    assert_eq!(status.conflict_count, 0);
    assert_eq!(
        server.request_count(),
        requests_before,
        "keepLocal makes no request: the remote is never overwritten"
    );
    let detail = shell
        .ride_detail(local_ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i80000001"));
    assert_eq!(
        detail.uploads[0].uploaded_at_epoch_ms,
        before_detail.uploads[0].uploaded_at_epoch_ms
    );
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let closed = store
        .conflict(&local_ride, SyncDestination::Intervals)
        .expect("the conflict reads")
        .expect("the conflict row exists");
    assert_eq!(
        closed.resolution,
        Some(sb_domain::ConflictResolution::KeepLocal)
    );
    assert_eq!(closed.resolved_at_ms, Some(now_ms));
    let state = store
        .ride_state(&local_ride, SyncDestination::Intervals)
        .expect("the state reads")
        .expect("the state row exists");
    assert_eq!(state.state, sb_domain::SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i80000001"));
    assert_eq!(
        store.read_record(&local_ride).expect("the ride reads"),
        record_before,
        "the ride record is byte-identical after keepLocal"
    );
    let audit = shell
        .sync_audit(Some(local_ride.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(audit.entries.len(), audit_before + 1);
    let row = audit.entries.last().expect("the resolve row");
    assert_eq!(row.category, "rideUpload");
    assert_eq!(row.event, "resolve");
    assert_eq!(row.outcome, "keepLocal");
    assert_eq!(row.actor, "manual");
    assert_eq!(row.http_status, None);
    assert_eq!(row.error_text, None);

    // A second resolve on the closed conflict is refused non-retryably and
    // writes no audit row and makes no request.
    let again = shell
        .resolve_conflict(local_ride.as_str(), "detach")
        .expect_err("a closed conflict is resolved once");
    assert!(!again.retryable);
    assert_eq!(
        shell
            .sync_audit(Some(local_ride.as_str().to_string()))
            .expect("sync_audit answers")
            .entries
            .len(),
        audit_before + 1
    );
    assert_eq!(server.request_count(), requests_before);

    // --- keepRemoteMetadata --------------------------------------------------
    // A ride with no conflict record has nothing to read or resolve.
    let no_conflict = shell
        .sync_conflict(remote_ride.as_str())
        .expect_err("no conflict record to read");
    assert!(!no_conflict.retryable);
    record_conflict_row(&dir, &remote_ride, "Free ride (renamed)", now_ms + 20_000);
    let record_before = SqliteStore::open_in_data_dir(dir.path())
        .expect("the store opens")
        .read_record(&remote_ride)
        .expect("the ride reads");
    let audit_before = shell
        .sync_audit(Some(remote_ride.as_str().to_string()))
        .expect("sync_audit answers")
        .entries
        .len();
    // An unknown choice word is refused non-retryably and leaves the open
    // conflict alone.
    let unknown = shell
        .resolve_conflict(remote_ride.as_str(), "KeepLocal")
        .expect_err("an unknown choice word is refused");
    assert!(!unknown.retryable);
    assert!(unknown.message.contains("KeepLocal"), "{}", unknown.message);
    assert_eq!(
        shell
            .sync_status()
            .expect("sync_status answers")
            .conflict_count,
        1
    );
    assert_eq!(
        shell
            .sync_audit(Some(remote_ride.as_str().to_string()))
            .expect("sync_audit answers")
            .entries
            .len(),
        audit_before
    );

    let status = shell
        .resolve_conflict(remote_ride.as_str(), "keepRemoteMetadata")
        .expect("keepRemoteMetadata resolves");
    assert_eq!(status.conflict_count, 0);
    assert_eq!(server.request_count(), requests_before);
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let closed = store
        .conflict(&remote_ride, SyncDestination::Intervals)
        .expect("the conflict reads")
        .expect("the conflict row exists");
    assert_eq!(
        closed.resolution,
        Some(sb_domain::ConflictResolution::KeepRemoteMetadata)
    );
    assert_eq!(closed.fields.len(), 1);
    assert_eq!(
        closed.fields[0].remote_value, "Free ride (renamed)",
        "the remote metadata is kept recorded beside the state"
    );
    let state = store
        .ride_state(&remote_ride, SyncDestination::Intervals)
        .expect("the state reads")
        .expect("the state row exists");
    assert_eq!(state.state, sb_domain::SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("i80000002"));
    assert_eq!(
        store.read_record(&remote_ride).expect("the ride reads"),
        record_before,
        "keepRemoteMetadata never rewrites the ride record"
    );
    let detail = shell
        .ride_detail(remote_ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i80000002"));
    let audit = shell
        .sync_audit(Some(remote_ride.as_str().to_string()))
        .expect("sync_audit answers");
    assert_eq!(audit.entries.len(), audit_before + 1);
    let row = audit.entries.last().expect("the resolve row");
    assert_eq!(row.event, "resolve");
    assert_eq!(row.outcome, "keepRemoteMetadata");
    assert_eq!(row.actor, "manual");

    // The key appears in no DTO JSON and no audit row.
    let conflict_json = serde_json::to_string(&conflict).expect("the conflict serialises");
    let status_json = serde_json::to_string(&status).expect("the status serialises");
    let detail_json = serde_json::to_string(&detail).expect("the detail serialises");
    let audit_json = serde_json::to_string(&audit).expect("the audit serialises");
    for text in [&conflict_json, &status_json, &detail_json, &audit_json] {
        assert!(!text.contains(DUMMY_KEY), "{text}");
    }
    shell.shutdown();
}

#[test]
fn detach_drops_the_remote_link_and_the_ride_is_not_uploaded_again_until_a_manual_repair() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i80000003");
    let dir = DataDir::new("conflict-detach");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797448002000", EPOCH_MS, 213);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell.set_credential(DUMMY_KEY).expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    queue_ride(&dir, &ride, EPOCH_MS);
    shell.sync_now().expect("sync_now answers");
    assert_eq!(server.request_count(), 1);

    record_conflict_row(&dir, &ride, "Free ride (edited)", now_ms + 10_000);
    let record_before = SqliteStore::open_in_data_dir(dir.path())
        .expect("the store opens")
        .read_record(&ride)
        .expect("the ride reads");

    let status = shell
        .resolve_conflict(ride.as_str(), "detach")
        .expect("detach resolves");
    assert_eq!(status.conflict_count, 0);
    assert_eq!(status.queue.len(), 0);

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    assert_eq!(
        store
            .ride_state(&ride, SyncDestination::Intervals)
            .expect("the state reads"),
        None,
        "the remote link (state row, remote id) is gone"
    );
    assert_eq!(
        store
            .queue_row(&ride, SyncDestination::Intervals)
            .expect("the queue reads"),
        None
    );
    let closed = store
        .conflict(&ride, SyncDestination::Intervals)
        .expect("the conflict reads")
        .expect("the conflict row stays as the record");
    assert_eq!(
        closed.resolution,
        Some(sb_domain::ConflictResolution::Detach)
    );
    assert_eq!(closed.fields.len(), 1, "the evidence stays");
    assert_eq!(
        store.read_record(&ride).expect("the ride reads"),
        record_before,
        "detach leaves the local record untouched"
    );

    // The ride reads local-only and untracked; a run and a manual sync now
    // make zero requests.
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "notConfigured");
    assert!(detail.uploads.is_empty());
    let history = shell
        .ride_history(&history_query())
        .expect("ride_history answers");
    assert_eq!(
        history
            .rides
            .iter()
            .find(|row| row.ride_id == ride.as_str())
            .expect("the ride is listed")
            .sync_state,
        "localOnly"
    );
    let _ = shell.sync_tick(now_ms + 20_000).expect("sync_tick answers");
    let _ = shell.sync_now().expect("sync_now answers");
    assert_eq!(
        server.request_count(),
        1,
        "a detached ride is not uploaded without a manual repair"
    );
    let audit = shell
        .sync_audit(Some(ride.as_str().to_string()))
        .expect("sync_audit answers");
    let row = audit.entries.last().expect("the resolve row");
    assert_eq!(row.event, "resolve");
    assert_eq!(row.outcome, "detach");
    assert_eq!(row.actor, "manual");

    // Repair is the path that re-uploads it and records a new remote id.
    server.script_upload_created("i80000004");
    let repaired = shell
        .repair_ride(ride.as_str())
        .expect("repair_ride answers");
    assert_eq!(repaired.state, "synced");
    assert_eq!(repaired.queue.len(), 0);
    assert_eq!(server.request_count(), 2);
    server
        .last_request()
        .expect("the repair upload was captured")
        .assert_external_id(ride.as_str());
    let detail = shell
        .ride_detail(ride.as_str())
        .expect("ride detail answers");
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i80000004"));
    assert_eq!(
        SqliteStore::open_in_data_dir(dir.path())
            .expect("the store opens")
            .read_record(&ride)
            .expect("the ride reads"),
        record_before
    );
    shell.shutdown();
}
