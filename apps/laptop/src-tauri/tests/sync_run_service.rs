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
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ipc::HistoryQueryDto;
use sb_ports::{
    KeystoreAvailability, PortError, RideLogPort, Secret, SecretPort, SyncActor, SyncAuditEntry,
    SyncCredentialsPort, SyncDestination, SyncQueuePort,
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

    // `sync_now` with nothing queued makes no request; `repair_ride` of the
    // synced ride keeps it synced and does not upload it again.
    let _ = shell.sync_now().expect("sync_now answers");
    let repaired = shell
        .repair_ride(ride.as_str())
        .expect("repair_ride answers");
    assert_eq!(repaired.state, "synced");
    assert_eq!(server.request_count(), 1);
    let bad_repair = shell
        .repair_ride("not a ride id!")
        .expect_err("an invalid ride id is refused");
    assert!(!bad_repair.retryable);
    shell.shutdown();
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

    // `repair_ride` of a ride with no queue row queues and uploads a finalised
    // ride that was never uploaded (its state row exists as synced here, so it
    // stays as it is); a freshly seeded ride without any sync row is queued.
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
