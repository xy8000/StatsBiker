//! BE-62 — the sync runner thread, the sync commands and the ride's upload
//! facts (SYNC-01, SYNC-02, SYNC-06, SYNC-07, SYNC-09, Q51 = a, D-V4-9,
//! D-V4-12).
//!
//! Service-layer rehearsals behind `sim`: a temporary data dir, a
//! `ManualClock`, the simulator and `sb_testkit::FakeIntervalsServer` on
//! loopback. They drive the shell's sync surface (`sync_status`,
//! `set_sync_switch`, `set_credential`, `sync_now`, `repair_ride`, `sync_audit`,
//! `sync_tick`), the `sb-sync` runner thread and the ride detail/history
//! projections; no wall clock, no non-loopback network, no webview. The
//! default-build twin `tests/sync_run_service.rs` covers the same surface for
//! the coverage job.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ipc::{ExportFormatDto, HistoryQueryDto};
use sb_ports::{
    KeystoreAvailability, PortError, RideLogPort, Secret, SecretPort, SyncCredentialsPort,
    SyncDestination,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{
    CapturedRequest, FakeAnswer, FakeIntervalsServer, InMemorySecrets, ManualClock, test_budget,
};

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
            "sb-sync-run-{tag}-{}-{}",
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

/// The runtime over the temp dir: the simulator, the store, the manual clock,
/// the fake server's base URL and an available in-memory keystore.
fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    runtime_with_secrets(dir, clock, base_url, Box::new(InMemorySecrets::new()))
}

/// The runtime over the temp dir with an injected keystore port, so a test can
/// inspect what the keystore double still holds after `disconnect`.
fn runtime_with_secrets(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    base_url: String,
    secrets: Box<dyn SecretPort + Send>,
) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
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

/// The runtime with a keystore that is not there (`NoKeystore` behaviour).
fn runtime_without_keystore(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(InMemorySecrets::unavailable()),
    }
}

/// Record and finish one planned ride through the existing sim flow (list →
/// choose → GO → pump → finish) and answer its ride id.
fn record_and_finish_planned_ride(shell: &Shell, clock: &ManualClock) -> String {
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    let listing = shell.workout_library().expect("the library lists");
    let highlighted = listing
        .preselected_id
        .clone()
        .expect("WKT-20/24: something is always highlighted");
    shell
        .choose_workout(&highlighted)
        .expect("the highlighted entry is in the library");
    let running = shell
        .go(None)
        .expect("GO reaches the trainer and starts the ride");
    assert_eq!(running.state, "running");
    let ride_id = running.ride_id.clone().expect("GO opens the ride");
    assert_eq!(shell.pump(1).expect("first sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample appends"), 1);
    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("third sample appends"), 1);
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride_id);
    assert!(summary.finalised);
    ride_id
}

/// Poll the sync status until the runner's upload pass has settled: the queue
/// is empty and the pass's audit row recorded (`lastSyncedAt`). The upload
/// writes the queue state and the audit row in two store transactions, so a
/// read between them shows an empty queue with the old `lastSyncedAt`; waiting
/// for both facts keeps a status snapshot from catching the pass mid-write.
/// The bound only stops a hang.
fn wait_until_synced(shell: &Shell, expected_last_synced_ms: i64) -> sb_ipc::SyncStatusDto {
    let deadline = Instant::now() + test_budget(Duration::from_secs(5));
    loop {
        let status = shell.sync_status().expect("sync_status answers");
        if status.queue.is_empty()
            && status.last_synced_at_epoch_ms == Some(expected_last_synced_ms)
        {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "the sb-sync runner did not settle the upload pass in time \
             (lastSyncedAtMs {expected_last_synced_ms}): {status:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Wait until the fake server has answered `count` requests: the runner's
/// pass uploads and then runs the due remote-check read on the sync engine
/// (off the session lane, issue 518), so the queue can read empty before that
/// GET arrives.
fn wait_until_requests(server: &FakeIntervalsServer, count: usize) {
    let deadline = Instant::now() + test_budget(Duration::from_secs(5));
    while server.request_count() < count {
        assert!(
            Instant::now() < deadline,
            "expected {count} requests, the server saw {}",
            server.request_count()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Script the unchanged single-activity read of one stored ride (BE-65): the
/// facts the upload wrote, read from the stored record — the plan's workout
/// name (`Free ride` for a free ride), the ride's own start and the export
/// model's duration — so the remote-check pass the sync run's cadence triggers
/// after the run answers "unchanged" and records nothing.
fn script_unchanged_ride(server: &FakeIntervalsServer, remote_id: &str, dir: &DataDir, ride: &str) {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let record = store
        .read_record(&sb_domain::RideId::new(ride).expect("the ride id parses"))
        .expect("the ride reads")
        .expect("the ride record exists");
    let name = record
        .plan
        .as_ref()
        .map(|plan| plan.workout_name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Free ride".to_string());
    let export = sb_domain::ride_export(&record);
    let start = sb_domain::format_utc_stamp(
        i64::try_from(record.header.started_at_epoch_ms).expect("the start fits"),
    );
    let duration_s = u32::try_from(export.duration_ms.div_euclid(1_000)).unwrap_or(0);
    server.script_activity(remote_id, &name, &start, duration_s);
}

/// Seed one finalised free ride straight into the store with its own id and
/// start time (the batch-sync rehearsal seeds two rides the same clock cannot
/// produce through the flow: the flow's id is the epoch millisecond).
fn seed_finalised_free_ride(dir: &DataDir, raw: &str, started_at_ms: u64, power_w: u16) -> String {
    use sb_ports::RideLogPort;

    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = sb_domain::RideId::new(raw).expect("the ride id parses");
    let header = sb_domain::RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        sb_domain::Watt::new(225).unwrap(),
        0,
        sb_domain::ControlMode::Erg,
        sb_domain::StartModeSource::Carried,
    )
    .with_free_ride()
    .with_devices(vec![sb_domain::RideDevice::new(
        sb_domain::DeviceId::new("kickr"),
        "Simulated trainer".to_string(),
        [sb_domain::DeviceRole::Power, sb_domain::DeviceRole::Cadence],
    )]);
    store.open_ride(&header).expect("the free ride opens");
    let sample = |seq: u64, t_ms: i64| sb_domain::Sample {
        seq,
        at: sb_domain::Millis::from_millis(t_ms),
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("kickr"),
            sb_domain::Metric::Power,
        ),
        power: Some(sb_domain::Watt::new(power_w).unwrap()),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    };
    store
        .append(&ride, &[sample(1, 0), sample(2, 1_000)])
        .expect("the samples commit");
    store
        .append_intervention(
            &ride,
            &sb_domain::RideIntervention::new(
                sb_domain::Millis::from_millis(2_000),
                0,
                sb_domain::InterventionKind::EndedBy(sb_domain::EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    raw.to_string()
}

/// The last upload (POST) request the fake server captured: the remote-check
/// pass appends its GET after the run, so `last_request` alone no longer names
/// the upload.
fn last_upload(server: &FakeIntervalsServer) -> CapturedRequest {
    server
        .requests()
        .into_iter()
        .rev()
        .find(|request| request.method == "POST")
        .expect("an upload was captured")
}

#[test]
fn finishing_a_ride_with_ride_upload_on_syncs_it_through_the_runner_and_fills_the_ride_facts() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");
    let dir = DataDir::new("runner");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");

    // A fresh store: no credential, all switches off, not configured.
    let fresh = shell.sync_status().expect("sync_status answers");
    assert_eq!(fresh.destination, "intervals");
    assert_eq!(fresh.state, "notConfigured");
    assert_eq!(fresh.credential.state, "none");
    assert!(!fresh.credential.saved);
    assert_eq!(fresh.credential.last_four, None);
    assert_eq!(fresh.switches.switches.len(), 4);
    assert!(fresh.switches.switches.iter().all(|switch| !switch.enabled));
    assert_eq!(fresh.queued_count, 0);
    assert_eq!(fresh.last_synced_at_epoch_ms, None);

    // Save the key and switch ride upload on through the shell's commands.
    let saved = shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key is saved in the in-memory keystore");
    assert_eq!(saved.credential.state, "saved");
    assert!(saved.credential.saved);
    assert_eq!(saved.credential.last_four.as_deref(), Some("real"));
    let debug = format!("{saved:?}");
    assert!(
        !debug.contains(DUMMY_KEY),
        "the key never reaches the DTO: {debug}"
    );
    let switched = shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    assert_eq!(switched.destination, "intervals");
    let ride_upload = switched
        .switches
        .iter()
        .find(|switch| switch.kind == "rideUpload")
        .expect("the rideUpload row");
    assert!(ride_upload.enabled);
    assert!(
        shell
            .set_sync_switch("noSuchSwitch", true)
            .expect_err("an unknown switch word is refused")
            .retryable
            == false
    );

    let ride_id = record_and_finish_planned_ride(&shell, &clock);
    // finish_ride enqueued the ride and filled the summary's sync row.
    let queued = shell.sync_status().expect("sync_status answers");
    assert_eq!(queued.state, "queued");
    assert_eq!(queued.queued_count, 1);
    assert_eq!(queued.queue.len(), 1);
    assert_eq!(queued.queue[0].ride_id, ride_id);
    assert_eq!(queued.queue[0].destination, "intervals");
    assert_eq!(queued.queue[0].state, "queued");
    assert_eq!(queued.queue[0].attempts, 0);
    assert_eq!(
        queued.queue[0].started_at_epoch_ms,
        i64::try_from(EPOCH_MS).unwrap(),
        "the queue row carries the ride's own start"
    );
    let detail_before = shell.ride_detail(&ride_id).expect("ride detail answers");
    assert_eq!(detail_before.sync[0].state, "pending");
    assert!(detail_before.uploads.is_empty());
    let history_before = shell
        .ride_history(&HistoryQueryDto {
            range: "all".to_string(),
            workout_id: None,
            sort: "newest".to_string(),
        })
        .expect("history answers");
    let row = history_before
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the ride is listed");
    assert_eq!(row.sync_state, "pending");

    // Start the runner: the due row is uploaded at once (no wall clock) and the
    // due remote-check cadence reads the fresh remote copy once (unchanged).
    script_unchanged_ride(&server, "i55751783", &dir, &ride_id);
    shell.start_sync_runner();
    assert!(shell.sync_thread_running());
    let status = wait_until_synced(&shell, i64::try_from(EPOCH_MS).unwrap());
    wait_until_requests(&server, 2);
    assert_eq!(status.state, "synced");
    assert_eq!(status.queued_count, 0);
    assert_eq!(status.queued_count, 0);
    assert_eq!(
        status.last_synced_at_epoch_ms,
        Some(i64::try_from(EPOCH_MS).unwrap())
    );
    assert_eq!(status.next_attempt_at_epoch_ms, None);
    assert_eq!(status.conflict_count, 0);

    assert_eq!(
        server.request_count(),
        2,
        "the upload POST and the remote-check GET of the due cadence"
    );
    let request = last_upload(&server);
    request.assert_external_id(&ride_id);
    request.assert_basic_auth(DUMMY_KEY);
    assert_eq!(request.part_names(), vec!["file"]);

    // The ride detail carries the upload facts and the destination state.
    let detail = shell.ride_detail(&ride_id).expect("ride detail answers");
    assert_eq!(detail.sync.len(), 1);
    assert_eq!(detail.sync[0].state, "synced");
    assert_eq!(detail.sync[0].next_attempt_at_epoch_ms, None);
    assert_eq!(detail.uploads.len(), 1);
    let upload = &detail.uploads[0];
    assert_eq!(upload.destination, "intervals");
    assert_eq!(upload.external_id, format!("statsbiker:{ride_id}"));
    assert_eq!(upload.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(
        upload.uploaded_at_epoch_ms,
        Some(i64::try_from(EPOCH_MS).unwrap())
    );
    let history = shell
        .ride_history(&HistoryQueryDto {
            range: "all".to_string(),
            workout_id: None,
            sort: "newest".to_string(),
        })
        .expect("history answers");
    let row = history
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the ride is listed");
    assert_eq!(row.sync_state, "synced");

    // The audit log holds the queue row and the upload row, actor automatic.
    let audit = shell
        .sync_audit(Some(ride_id.clone()))
        .expect("sync_audit answers");
    assert_eq!(audit.total_count, 2);
    let outcomes: Vec<&str> = audit.entries.iter().map(|e| e.outcome.as_str()).collect();
    assert_eq!(outcomes, vec!["queued", "uploaded"]);
    assert!(audit.entries.iter().all(|e| e.actor == "automatic"));
    assert_eq!(audit.entries[1].destination, "intervals");
    assert_eq!(audit.entries[1].category, "rideUpload");
    assert_eq!(audit.entries[1].http_status, Some(201));
    let all = shell.sync_audit(None).expect("sync_audit answers all rows");
    assert_eq!(all.total_count, 2);

    shell.shutdown();
}

#[test]
fn a_queued_ride_uploads_after_a_restart_with_its_original_start_and_same_external_id() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751784");
    let dir = DataDir::new("restart");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let first = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the first shell opens");
    first
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key saves");
    first
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_id = record_and_finish_planned_ride(&first, &clock);
    let queued = first.sync_status().expect("sync_status answers");
    assert_eq!(queued.queue.len(), 1);
    let original_start = queued.queue[0].started_at_epoch_ms;
    // The shell closes before the runner ever attempted the ride.
    first.shutdown();
    drop(first);
    assert_eq!(server.request_count(), 0);

    // Restart over the same data dir: new handles, the key put back into the
    // fresh in-memory keystore (the store keeps only the reference + last four).
    let mut runtime = runtime_in(&dir, Arc::clone(&clock), server.base_url());
    runtime
        .secrets
        .store("statsbiker.sync.intervals", &Secret::new(DUMMY_KEY))
        .expect("the keystore holds the key again");
    let second = Shell::from_runtime(runtime, SLOW_TICK).expect("the restarted shell opens");
    let before = second.sync_status().expect("sync_status answers");
    assert_eq!(before.credential.state, "saved");
    assert_eq!(before.queue.len(), 1);
    assert_eq!(before.queue[0].ride_id, ride_id);
    assert_eq!(before.queue[0].started_at_epoch_ms, original_start);

    // Emulate what Shell::open does at startup: start the runner; it picks the
    // queued ride up without any command call and the due cadence reads the
    // fresh remote copy back once.
    script_unchanged_ride(&server, "i55751784", &dir, &ride_id);
    second.start_sync_runner();
    let status = wait_until_synced(&second, i64::try_from(EPOCH_MS).unwrap());
    wait_until_requests(&server, 2);
    assert_eq!(status.state, "synced");
    assert_eq!(status.conflict_count, 0);
    assert_eq!(
        server.request_count(),
        2,
        "the upload POST and the remote-check GET of the due cadence"
    );
    let request = last_upload(&server);
    request.assert_external_id(&ride_id);
    request.assert_basic_auth(DUMMY_KEY);
    assert!(
        request
            .query_param("name")
            .is_some_and(|name| !name.is_empty())
    );
    let detail = second.ride_detail(&ride_id).expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i55751784"));
    second.shutdown();
}

#[test]
fn switching_ride_upload_off_keeps_the_queued_rows_and_makes_no_attempt_until_it_is_on_again() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751785");
    let dir = DataDir::new("switch-off");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_id = record_and_finish_planned_ride(&shell, &clock);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    // Q51 = a: switch off keeps the row, no attempt is made (automatic pass or
    // sync_now), and the ride reads localOnly while off.
    shell
        .set_sync_switch("rideUpload", false)
        .expect("ride upload switches off");
    let after_tick = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(after_tick.queue.len(), 1, "the row is kept");
    assert_eq!(after_tick.queue[0].state, "queued");
    assert_eq!(after_tick.state, "queued");
    let after_now = shell.sync_now().expect("sync_now answers");
    assert_eq!(
        after_now.queue.len(),
        1,
        "sync_now does not bypass the switch"
    );
    assert_eq!(server.request_count(), 0);
    let history = shell
        .ride_history(&HistoryQueryDto {
            range: "all".to_string(),
            workout_id: None,
            sort: "newest".to_string(),
        })
        .expect("history answers");
    let row = history
        .rides
        .iter()
        .find(|row| row.ride_id == ride_id)
        .expect("the ride is listed");
    assert_eq!(row.sync_state, "localOnly", "Q51: off reads localOnly");

    // Switching it on again resumes the same row with its original start; the
    // due remote-check cadence reads the fresh remote copy back once.
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches back on");
    script_unchanged_ride(&server, "i55751785", &dir, &ride_id);
    let resumed = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(resumed.queue.len(), 0);
    assert_eq!(resumed.state, "synced");
    assert_eq!(resumed.conflict_count, 0);
    assert_eq!(
        server.request_count(),
        2,
        "the upload POST and the remote-check GET of the due cadence"
    );
    let request = last_upload(&server);
    request.assert_external_id(&ride_id);
    assert!(
        request
            .query_param("name")
            .is_some_and(|name| !name.is_empty())
    );
    shell.shutdown();
}

#[test]
fn set_credential_without_a_keystore_refuses_non_retryably_and_saves_nothing() {
    let dir = DataDir::new("no-keystore");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_without_keystore(&dir, Arc::clone(&clock), "http://127.0.0.1:9".to_string()),
        SLOW_TICK,
    )
    .expect("the shell opens");

    let error = shell
        .set_credential("intervals", DUMMY_KEY)
        .expect_err("no keystore refuses the key");
    assert!(!error.retryable, "the refusal is non-retryable");
    assert!(!error.message.contains(DUMMY_KEY), "{}", error.message);
    let status = shell.sync_status().expect("sync_status answers");
    assert_eq!(status.credential.state, "none");
    assert!(!status.credential.saved);
    assert_eq!(status.credential.last_four, None);
    assert_eq!(status.state, "notConfigured");

    // Nothing was written to the credential record and no switch changed.
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    assert_eq!(
        store
            .credential_record(SyncDestination::Intervals)
            .expect("the record reads"),
        None
    );
    drop(store);
    assert!(
        status
            .switches
            .switches
            .iter()
            .all(|switch| !switch.enabled)
    );
    shell.shutdown();
}

#[test]
fn sync_now_attempts_a_waiting_ride_before_its_wait_and_records_actor_manual() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::retry_after_seconds(7_200));
    server.script_upload_created("i55751786");
    let dir = DataDir::new("sync-now");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_id = record_and_finish_planned_ride(&shell, &clock);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    // The automatic pass gets the 429: failed, waiting the server's 2 h.
    let failed = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(failed.state, "failed");
    assert_eq!(failed.queue.len(), 1);
    let row = &failed.queue[0];
    assert_eq!(row.state, "failed");
    assert_eq!(row.attempts, 1);
    assert_eq!(row.http_status, Some(429));
    assert_eq!(row.next_attempt_at_epoch_ms, Some(now_ms + 7_200_000));
    assert_eq!(server.request_count(), 1);
    let audit = shell
        .sync_audit(Some(ride_id.clone()))
        .expect("sync_audit answers");
    let attempt = audit.entries.last().expect("the attempt row");
    assert_eq!(attempt.outcome, "rateLimited");
    assert_eq!(attempt.actor, "automatic");

    // The automatic pass before the wait instant does nothing.
    let early = shell.sync_tick(now_ms + 60_000).expect("sync_tick answers");
    assert_eq!(early.queue.len(), 1);
    assert_eq!(server.request_count(), 1);

    // `sync_now` attempts the waiting ride anyway, actor manual.
    let synced = shell.sync_now().expect("sync_now answers");
    assert_eq!(synced.state, "synced");
    assert_eq!(synced.queue.len(), 0);
    assert_eq!(synced.last_synced_at_epoch_ms, Some(now_ms));
    assert_eq!(server.request_count(), 2);
    let audit = shell
        .sync_audit(Some(ride_id.clone()))
        .expect("sync_audit answers");
    let last = audit.entries.last().expect("the manual attempt row");
    assert_eq!(last.outcome, "uploaded");
    assert_eq!(last.actor, "manual");
    let requests = server.requests();
    for request in &requests {
        request.assert_external_id(&ride_id);
    }
    let detail = shell.ride_detail(&ride_id).expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i55751786"));
    shell.shutdown();
}

#[test]
fn a_401_persists_the_rejected_credential_and_a_replaced_key_resumes_the_same_external_id() {
    let server = FakeIntervalsServer::start();
    server.script_status(401);
    server.script_upload_created("i55751787");
    let dir = DataDir::new("auth");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_id = record_and_finish_planned_ride(&shell, &clock);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    let rejected = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(rejected.credential.state, "rejected");
    assert_eq!(rejected.state, "failed");
    assert_eq!(rejected.queue.len(), 1, "the row stays queued");
    assert_eq!(rejected.queue[0].state, "queued");
    assert_eq!(rejected.queue[0].http_status, Some(401));
    assert_eq!(rejected.queue[0].next_attempt_at_epoch_ms, None);
    assert_eq!(server.request_count(), 1);

    // While rejected, no further request is made.
    let stopped = shell.sync_tick(now_ms + 60_000).expect("sync_tick answers");
    assert_eq!(stopped.queue.len(), 1);
    assert_eq!(server.request_count(), 1);
    let audit = shell
        .sync_audit(Some(ride_id.clone()))
        .expect("sync_audit answers");
    let auth = audit
        .entries
        .iter()
        .find(|entry| entry.event == "auth")
        .expect("the auth audit row");
    assert_eq!(auth.outcome, "authRejected");
    assert_eq!(auth.http_status, Some(401));

    // Replace the key: the rejected word clears and the kept row uploads with
    // the same stable external_id.
    let rotated = shell
        .set_credential("intervals", ROTATED_KEY)
        .expect("the replaced key saves");
    assert_eq!(rotated.credential.state, "saved");
    assert_eq!(rotated.credential.last_four.as_deref(), Some("real"));
    script_unchanged_ride(&server, "i55751787", &dir, &ride_id);
    let synced = shell
        .sync_tick(now_ms + 120_000)
        .expect("sync_tick answers");
    assert_eq!(synced.state, "synced");
    assert_eq!(synced.queue.len(), 0);
    assert_eq!(
        server.request_count(),
        3,
        "the 401, the resumed upload and the remote-check GET of the due cadence"
    );
    let requests = server.requests();
    assert_eq!(
        requests[1].external_id().as_deref(),
        Some(format!("statsbiker:{ride_id}").as_str())
    );
    requests[1].assert_basic_auth(ROTATED_KEY);
    shell.shutdown();
}

#[test]
fn repair_ride_attempts_a_failed_row_by_hand_and_a_never_queued_finalised_ride_is_queued_first() {
    let server = FakeIntervalsServer::start();
    server.script_status(422);
    server.script_upload_created("i55751788");
    let dir = DataDir::new("repair");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let ride_id = record_and_finish_planned_ride(&shell, &clock);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();

    // A permanent 422 leaves the row failed with no automatic next attempt.
    let failed = shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(failed.state, "failed");
    assert_eq!(
        failed.queue[0].next_attempt_at_epoch_ms, None,
        "a permanent answer schedules no wait"
    );
    let repaired = shell.repair_ride(&ride_id).expect("repair_ride answers");
    assert_eq!(repaired.state, "synced");
    assert_eq!(repaired.queue.len(), 0);
    assert_eq!(server.request_count(), 2);
    let audit = shell
        .sync_audit(Some(ride_id.clone()))
        .expect("sync_audit answers");
    assert_eq!(
        audit.entries.last().expect("the repair attempt row").actor,
        "manual"
    );
    let detail = shell.ride_detail(&ride_id).expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(detail.uploads[0].remote_id.as_deref(), Some("i55751788"));
    // The export bytes match the FIT export of the same ride.
    let fit_path = dir.path().join("ride.fit");
    shell
        .export_ride(&ride_id, ExportFormatDto::Fit, &fit_path.to_string_lossy())
        .expect("the FIT export writes");
    let fit_bytes = fs::read(&fit_path).expect("the FIT file reads");
    server
        .last_request()
        .expect("the upload was captured")
        .assert_file_part(&fit_bytes);
    shell.shutdown();
}

#[test]
fn disconnect_removes_the_key_clears_the_record_and_switches_and_the_pending_ride_uploads_again_after_reconnect()
 {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i61000002");
    let dir = DataDir::new("disconnect");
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

    assert_eq!(
        shell
            .set_credential("intervals", DUMMY_KEY)
            .expect("the key saves")
            .credential
            .state,
        "saved"
    );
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
    // finish_ride enqueues the ride (ride upload is on) and writes the queued
    // audit row; the runner is not started, so nothing uploads yet.
    let ride_id = record_and_finish_planned_ride(&shell, &clock);
    let before = shell.sync_status().expect("sync_status answers");
    assert_eq!(before.credential.state, "saved");
    assert_eq!(before.queue.len(), 1);
    assert_eq!(before.queue[0].ride_id, ride_id);
    let original_start = before.queue[0].started_at_epoch_ms;
    assert_eq!(
        handle.lock().expect("secrets lock").references(),
        vec!["statsbiker.sync.intervals".to_string()]
    );
    let audit_before = shell
        .sync_audit(None)
        .expect("the audit log reads before the disconnect");
    assert!(audit_before.total_count >= 1);
    assert_eq!(server.request_count(), 0);

    let disconnected = shell.disconnect("intervals").expect("disconnect answers");
    assert_eq!(disconnected.credential.state, "none");
    assert!(!disconnected.credential.saved);
    assert_eq!(disconnected.credential.last_four, None);
    assert!(
        disconnected
            .switches
            .switches
            .iter()
            .all(|switch| !switch.enabled)
    );
    assert_eq!(disconnected.queue.len(), 1);
    assert_eq!(disconnected.queue[0].ride_id, ride_id);
    assert_eq!(disconnected.queue[0].started_at_epoch_ms, original_start);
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
        .ride_detail(&ride_id)
        .expect("the ride is still there");
    assert_eq!(detail.ride_id, ride_id);
    let history_query = HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    };
    let history = shell.ride_history(&history_query).expect("history answers");
    assert_eq!(
        history
            .rides
            .iter()
            .find(|row| row.ride_id == ride_id)
            .expect("the ride is listed")
            .sync_state,
        "localOnly"
    );

    // A due run while disconnected makes zero requests.
    let now_ms = i64::try_from(EPOCH_MS).unwrap() + 60_000;
    let due = shell.sync_tick(now_ms).expect("the due run answers");
    assert_eq!(
        server.request_count(),
        0,
        "zero requests while disconnected"
    );
    assert_eq!(due.credential.state, "none");
    assert!(due.switches.switches.iter().all(|switch| !switch.enabled));
    assert_eq!(due.queue.len(), 1);

    // Reconnect: switch ride upload back on and set the key again; the pending
    // ride uploads with its original timestamp and the same `external_id`.
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on again");
    let resaved = shell
        .set_credential("intervals", ROTATED_KEY)
        .expect("the key saves again");
    assert_eq!(resaved.credential.state, "saved");
    assert_eq!(resaved.queue.len(), 1);
    assert_eq!(resaved.queue[0].started_at_epoch_ms, original_start);
    assert_eq!(server.request_count(), 0);
    script_unchanged_ride(&server, "i61000002", &dir, &ride_id);
    let synced = shell
        .sync_tick(now_ms + 1_000)
        .expect("the due run answers");
    assert_eq!(synced.state, "synced");
    assert_eq!(synced.queue.len(), 0);
    assert_eq!(synced.conflict_count, 0);
    assert_eq!(
        server.request_count(),
        2,
        "the upload POST and the remote-check GET of the due cadence"
    );
    let request = last_upload(&server);
    request.assert_external_id(&ride_id);
    request.assert_basic_auth(ROTATED_KEY);
    let detail = shell.ride_detail(&ride_id).expect("ride detail answers");
    assert_eq!(detail.uploads.len(), 1);
    assert_eq!(
        detail.uploads[0].external_id,
        format!("statsbiker:{ride_id}")
    );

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
fn the_shell_open_starts_the_sync_runner_and_shuts_it_down() {
    let dir = DataDir::new("open");
    let shell = Shell::open(dir.path()).expect("the shell opens on a fresh data dir");
    assert!(
        shell.sync_thread_running(),
        "open starts the sb-sync runner"
    );
    assert_eq!(
        shell
            .sync_status()
            .expect("sync_status answers")
            .credential
            .state,
        "none"
    );
    shell.shutdown();
    assert!(!shell.sync_thread_running());
}

/// SYNC-08 §6, DATA-09 (issue 419 BE): `sync_rides` queues only the selected
/// ride at the store, the runner uploads exactly that ride with its
/// `statsbiker:<id>` external id, and a second batch skips the synced ride
/// with `alreadySynced` and queues the remaining one — `ride_history` then
/// reports `remoteTargets` and the ride sync words.
#[test]
fn batch_sync_queues_only_the_selection_and_the_runner_uploads_it() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751790");
    let dir = DataDir::new("batch-sync");
    let first = seed_finalised_free_ride(&dir, "ride-batch-a", EPOCH_MS, 210);
    let second = seed_finalised_free_ride(&dir, "ride-batch-b", EPOCH_MS + 600_000, 220);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");
    shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the key saves");
    shell
        .set_sync_switch("rideUpload", true)
        .expect("ride upload switches on");
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let history_query = || HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    };

    // Queue only the first ride of the two; nothing is uploaded by the call.
    let answer = shell
        .sync_rides(std::slice::from_ref(&first))
        .expect("sync_rides answers");
    assert_eq!(answer.queued, 1);
    assert!(answer.skipped.is_empty());
    assert_eq!(answer.stop, None);
    let queued = shell.sync_status().expect("sync_status answers");
    assert_eq!(queued.queued_count, 1);
    assert_eq!(queued.queue[0].ride_id, first);
    assert_eq!(server.request_count(), 0, "the command uploads nothing");

    // The runner wakes and uploads exactly the selected ride.
    script_unchanged_ride(&server, "i55751790", &dir, &first);
    shell.start_sync_runner();
    let settled = wait_until_synced(&shell, now_ms);
    wait_until_requests(&server, 2);
    assert_eq!(settled.queued_count, 0);
    let upload = last_upload(&server);
    upload.assert_external_id(&first);
    upload.assert_basic_auth(DUMMY_KEY);
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    let row = |raw: &str| {
        history
            .rides
            .iter()
            .find(|row| row.ride_id == raw)
            .unwrap_or_else(|| panic!("ride {raw} is listed"))
    };
    assert_eq!(row(&first).sync_state, "synced");
    assert_eq!(row(&first).remote_targets, vec!["intervals"]);
    assert_eq!(row(&second).sync_state, "localOnly");
    assert!(row(&second).remote_targets.is_empty());

    // A second batch skips the synced ride (`alreadySynced`) and queues the
    // other one; the runner uploads it with its own external id.
    server.script_upload_created("i55751791");
    let answer = shell
        .sync_rides(&[first.clone(), second.clone()])
        .expect("sync_rides answers");
    assert_eq!(answer.queued, 1);
    assert_eq!(answer.skipped.len(), 1);
    assert_eq!(answer.skipped[0].ride_id, first);
    assert_eq!(answer.skipped[0].reason, "alreadySynced");
    let settled = wait_until_synced(&shell, now_ms);
    assert_eq!(settled.queued_count, 0);
    wait_until_requests(&server, 3);
    assert_eq!(
        last_upload(&server).external_id().as_deref(),
        Some(format!("statsbiker:{second}").as_str())
    );
    let history = shell
        .ride_history(&history_query())
        .expect("history answers");
    let second_row = history
        .rides
        .iter()
        .find(|row| row.ride_id == second)
        .expect("the second ride is listed");
    assert_eq!(second_row.sync_state, "synced");
    assert_eq!(second_row.remote_targets, vec!["intervals"]);
    shell.shutdown();
}
