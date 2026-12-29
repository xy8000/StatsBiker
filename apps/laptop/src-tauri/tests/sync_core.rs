//! BE-68 — the sync core rehearsal (SYNC-01…SYNC-09, SYNC-13, NFR-64).
//!
//! One rehearsal through the shell's service layer over the simulator, a
//! temporary data directory, a hand-advanced `ManualClock`, the loopback
//! `FakeIntervalsServer` and an in-memory keystore that survives the shell
//! restarts:
//!
//! finish → queue → fake Intervals.icu → restart → 429/`Retry-After` → the
//! 1 m/5 m/30 m/2 h/6 h ladder (and its 6 h hold) → 401 stop → replace key →
//! repair a failed ride → a remote edit (the shell's remote-check cadence
//! records the conflict, `keepLocal`) → a missing remote copy (the cadence
//! records `remoteMissing`, repair with a new remote id) → a re-recorded
//! duplicate (zero requests) → delete a synced ride (tombstone, zero later
//! requests).
//!
//! Every assertion reads the stored record, a DTO or the fake server's
//! captured requests; no wall clock drives a core instant and no request
//! leaves loopback. The remote edit and the missing copy are found by the
//! shell's own remote-check cadence (BE-65 follow-up: after a due run and on
//! `sync_now`, when BE-65's interval has passed), not by a check driven around
//! the shell. The last sweep asserts that neither key ever appears in
//! an audit row or in any DTO JSON the rehearsal saw. The default-build twin
//! is `tests/sync_run_service.rs`; only the `sim` build has a trainer to ride
//! against (Q9 = a), so without the feature this target compiles to zero
//! tests.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ConflictResolution, REMOTE_CHECK_INTERVAL_MS, RideId, SyncState, format_duration_hms,
    format_utc_stamp,
};
use sb_ipc::{ExportFormatDto, HistoryDto, HistoryQueryDto, HistoryRideDto, SyncStatusDto};
use sb_ports::{
    DeletionReason, KeystoreAvailability, PortError, RetentionPort, RideLogPort, Secret,
    SecretPort, SyncDestination, SyncQueuePort, SyncRemoteCheckPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{
    CapturedRequest, FakeAnswer, FakeIntervalsServer, InMemorySecrets, ManualClock, test_budget,
};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
/// The key the 401 stop is cleared with (SYNC-09 rotation).
const ROTATED_KEY: &str = "test-key-rotated-not-real";
const KEYS: [&str; 2] = [DUMMY_KEY, ROTATED_KEY];
/// The keystore reference of the one destination (`CREDENTIAL_REFERENCE`).
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
/// 2026-12-16T18:00:00Z: the rehearsal's epoch; every instant below is
/// derived from it, never from the wall clock.
const EPOCH_MS: u64 = 1_797_444_000_000;
/// The shell instants of the rehearsal's stages, each a fresh restart over
/// the same data dir (a new `ManualClock`, the clock's epoch is immutable).
const SHELL_1_MS: u64 = EPOCH_MS;
const SHELL_2_MS: u64 = EPOCH_MS + 60_000;
const SHELL_3_MS: u64 = EPOCH_MS + 120_000;
const SHELL_4_MS: u64 = EPOCH_MS + 180_000;
const SHELL_5_MS: u64 = EPOCH_MS + 7_500_000;
const SHELL_6_MS: u64 = EPOCH_MS + 8_000_000;
const SHELL_7_MS: u64 = EPOCH_MS + 8_200_000;
const SHELL_8_MS: u64 = EPOCH_MS + 8_400_000;
/// Long enough that the background tick thread never fires during the test.
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Every DTO the rehearsal hands back is serialised, checked for the key and
/// kept for the final sweep — "the key never appears in a DTO JSON".
macro_rules! seen {
    ($seen:expr, $label:expr, $value:expr) => {{
        let value = $value;
        let json = serde_json::to_string(&value).expect("the DTO serialises");
        assert_no_key($label, &json);
        $seen.push(format!("{}: {}", $label, json));
        value
    }};
}

fn assert_no_key(label: &str, text: &str) {
    for key in KEYS {
        assert!(!text.contains(key), "{label} carries the key: {text}");
    }
}

fn at(epoch_ms: u64) -> i64 {
    i64::try_from(epoch_ms).expect("the rehearsal instant fits an i64")
}

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-sync-core-{tag}-{}-{}",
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

/// The testkit's `InMemorySecrets` behind a shared handle: the shell owns the
/// port through `Runtime::secrets` and the test can still store the key the
/// restart carries over (as an OS keystore would) and assert what the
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

/// The runtime over the temp dir: the simulator, the store, the manual clock,
/// the fake server's base URL and the shared keystore double.
fn runtime_in(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    base_url: String,
    secrets: Arc<Mutex<InMemorySecrets>>,
) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(SharedSecrets(secrets)),
    }
}

/// Open one shell at `epoch_ms` over the shared data dir and keystore. The
/// runner thread is not started (`Shell::from_runtime` never starts it), so
/// the test decides which passes run automatically and which by hand.
fn open_shell(
    dir: &DataDir,
    epoch_ms: u64,
    base_url: &str,
    secrets: &Arc<Mutex<InMemorySecrets>>,
) -> (Shell, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(epoch_ms));
    let shell = Shell::from_runtime(
        runtime_in(
            dir,
            Arc::clone(&clock),
            base_url.to_string(),
            Arc::clone(secrets),
        ),
        SLOW_TICK,
    )
    .expect("the shell opens over the temp store");
    (shell, clock)
}

fn store_in(dir: &DataDir) -> SqliteStore {
    SqliteStore::open_in_data_dir(dir.path()).expect("the store opens")
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).expect("a valid ride id")
}

fn history_query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_string(),
        workout_id: None,
        sort: "newest".to_string(),
    }
}

fn history_row<'a>(history: &'a HistoryDto, ride: &str) -> &'a HistoryRideDto {
    history
        .rides
        .iter()
        .find(|row| row.ride_id == ride)
        .unwrap_or_else(|| panic!("the ride {ride} is listed in history"))
}

/// Record and finish one planned ride through the existing sim flow (list →
/// choose → GO → pump `samples` samples a second apart → finish). The sample
/// count is the recorded content: two rides with the same count, same plan
/// and same fresh shell are the same recorded content (the BE-41 content hash
/// ignores ride id and start time), a different count is a different ride.
fn record_and_finish(shell: &Shell, clock: &ManualClock, samples: usize) -> String {
    let paired = shell
        .pair_trainer(50)
        .expect("the simulator is remembered and present");
    assert_eq!(paired.device_id, "sim-trainer");
    assert!(paired.control, "the simulator is a controllable trainer");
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
    let ride = running.ride_id.clone().expect("GO opens the ride");
    for index in 0..samples {
        assert_eq!(shell.pump(1).expect("a sample appends"), 1);
        if index + 1 < samples {
            clock.advance_ms(1_000);
        }
    }
    let summary = shell.finish_ride().expect("finish finalises the ride");
    assert_eq!(summary.ride_id, ride);
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    ride
}

/// Poll the sync status until the runner's upload pass has settled: the queue
/// is empty and the pass's audit row recorded (`lastSyncedAt`). The upload
/// writes the queue state and the audit row in two store transactions, so a
/// read between them shows an empty queue with the old `lastSyncedAt`; waiting
/// for both facts keeps a status snapshot from catching the pass mid-write.
/// The bound only stops a hang.
fn wait_until_synced(shell: &Shell, expected_last_synced_ms: i64) -> SyncStatusDto {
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
/// name, the ride's own start and the export model's duration — so the
/// remote-check pass answers "unchanged" and records nothing.
fn script_unchanged_stored(
    server: &FakeIntervalsServer,
    remote_id: &str,
    dir: &DataDir,
    ride: &str,
) {
    let record = store_in(dir)
        .read_record(&ride_id(ride))
        .expect("the ride reads")
        .expect("the ride record exists");
    let name = record
        .plan
        .as_ref()
        .map(|plan| plan.workout_name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Free ride".to_string());
    let export = sb_domain::ride_export(&record);
    let start =
        format_utc_stamp(i64::try_from(record.header.started_at_epoch_ms).expect("the start fits"));
    let duration_s = u32::try_from(export.duration_ms.div_euclid(1_000)).unwrap_or(0);
    server.script_activity(remote_id, &name, &start, duration_s);
}

/// Script the single-activity reads the shell's remote-check cadence pass will
/// make (BE-65 follow-up): one per `synced` ride without a conflict record, in
/// the store's ride-id order. `edit` names the one ride whose copy answers
/// edited (`ride id`, remote id, remote name, remote start stamp, duration s),
/// the rides in `missing` answer 404 and every other ride answers unchanged.
/// Answers how many reads were scripted.
fn script_cadence_reads(
    server: &FakeIntervalsServer,
    dir: &DataDir,
    edit: Option<(&str, &str, &str, &str, u32)>,
    missing: &[&str],
) -> usize {
    let store = store_in(dir);
    let mut scripted = 0;
    for state in store
        .synced_rides(SyncDestination::Intervals)
        .expect("the synced rides read")
    {
        let Some(remote_id) = state.remote_id.as_deref() else {
            continue;
        };
        if store
            .conflict(&state.ride_id, SyncDestination::Intervals)
            .expect("the conflict reads")
            .is_some()
        {
            continue;
        }
        let ride = state.ride_id.as_str();
        if let Some((edited_ride, edited_remote, name, start, duration_s)) = edit
            && edited_ride == ride
        {
            assert_eq!(
                edited_remote, remote_id,
                "the edited answer names the ride's recorded remote id"
            );
            server.script_activity(remote_id, name, start, duration_s);
        } else if missing.contains(&ride) {
            server.script_activity_missing();
        } else {
            script_unchanged_stored(server, remote_id, dir, ride);
        }
        scripted += 1;
    }
    scripted
}

/// The cadence stamp the destination's row of migration 25 holds.
fn last_checked_at(dir: &DataDir) -> Option<i64> {
    store_in(dir)
        .remote_check_last_checked_at(SyncDestination::Intervals)
        .expect("the cadence stamp reads")
}

/// Script the unchanged reads for a cadence pass that is due at `at_ms` and
/// answer how many reads it will make (zero when the pass is not due).
fn cadence_reads_if_due(server: &FakeIntervalsServer, dir: &DataDir, at_ms: i64) -> usize {
    if sb_domain::remote_check_due(last_checked_at(dir), at_ms) {
        script_cadence_reads(server, dir, None, &[])
    } else {
        0
    }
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
fn the_sync_core_rehearsal_walks_finish_queue_restart_ladder_auth_repair_duplicate_conflict_delete()
{
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("core");
    let secrets = Arc::new(Mutex::new(InMemorySecrets::new()));
    let mut seen: Vec<String> = Vec::new();

    // ---------------------------------------------------------------------
    // Finish → queue → fake Intervals.icu → synced with the upload facts
    // ---------------------------------------------------------------------
    server.script_upload_created("i55751801");
    let (shell, clock) = open_shell(&dir, SHELL_1_MS, &server.base_url(), &secrets);

    // A fresh store: not configured, no credential, all four switches off.
    let fresh = seen!(
        seen,
        "fresh sync_status",
        shell.sync_status().expect("sync_status answers")
    );
    assert_eq!(fresh.destination, "intervals");
    assert_eq!(fresh.state, "notConfigured");
    assert_eq!(fresh.credential.state, "none");
    assert!(!fresh.credential.saved);
    assert_eq!(fresh.credential.last_four, None);
    assert_eq!(fresh.switches.switches.len(), 4);
    assert!(fresh.switches.switches.iter().all(|switch| !switch.enabled));
    assert_eq!(fresh.queued_count, 0);
    assert_eq!(fresh.queue.len(), 0);
    assert_eq!(fresh.last_synced_at_epoch_ms, None);

    // Save the key in the keystore and switch ride upload on through the
    // shell's commands. The DTO names the last four, never the key.
    let saved = seen!(
        seen,
        "set_credential",
        shell
            .set_credential("intervals", DUMMY_KEY)
            .expect("the key saves in the in-memory keystore")
    );
    assert_eq!(saved.credential.state, "saved");
    assert!(saved.credential.saved);
    assert_eq!(saved.credential.last_four.as_deref(), Some("real"));
    assert_eq!(
        secrets.lock().expect("secrets lock").references(),
        vec![CREDENTIAL_REFERENCE.to_string()],
        "the keystore holds the one destination's reference"
    );
    let switched = seen!(
        seen,
        "set_sync_switch rideUpload",
        shell
            .set_sync_switch("rideUpload", true)
            .expect("ride upload switches on")
    );
    assert_eq!(switched.destination, "intervals");
    assert!(
        switched
            .switches
            .iter()
            .find(|switch| switch.kind == "rideUpload")
            .expect("the rideUpload row")
            .enabled
    );

    // Record and finish ride A with ride upload on: finish enqueues it (its
    // own start as the queue row's start) and fills the ride's sync facts.
    let ride_a = record_and_finish(&shell, &clock, 3);
    let queued = seen!(
        seen,
        "queued sync_status",
        shell.sync_status().expect("sync_status answers")
    );
    assert_eq!(queued.state, "queued");
    assert_eq!(queued.queued_count, 1);
    assert_eq!(queued.queue.len(), 1);
    assert_eq!(queued.queue[0].ride_id, ride_a);
    assert_eq!(queued.queue[0].destination, "intervals");
    assert_eq!(queued.queue[0].state, "queued");
    assert_eq!(queued.queue[0].attempts, 0);
    assert_eq!(queued.queue[0].started_at_epoch_ms, at(SHELL_1_MS));
    let detail_before = seen!(
        seen,
        "queued ride_detail",
        shell.ride_detail(&ride_a).expect("ride detail answers")
    );
    assert_eq!(detail_before.sync.len(), 1);
    assert_eq!(
        detail_before.sync[0].state, "pending",
        "the summary carries the ride's own word for a queued ride"
    );
    assert!(detail_before.uploads.is_empty());
    let history_before = seen!(
        seen,
        "queued history",
        shell
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(history_row(&history_before, &ride_a).sync_state, "pending");
    assert_eq!(
        server.request_count(),
        0,
        "nothing left the client before the runner"
    );

    // Start the runner: the due row uploads once, no command was called. The
    // due run then fires the remote-check cadence (BE-65 follow-up): no pass
    // was recorded yet, so the fresh remote copy of ride A is read once and
    // answers unchanged.
    script_unchanged_stored(&server, "i55751801", &dir, &ride_a);
    shell.start_sync_runner();
    assert!(shell.sync_thread_running());
    let synced_a = wait_until_synced(&shell, at(SHELL_1_MS));
    assert_eq!(synced_a.state, "synced");
    assert_eq!(synced_a.queued_count, 0);
    assert_eq!(synced_a.queue.len(), 0);
    assert_eq!(synced_a.last_synced_at_epoch_ms, Some(at(SHELL_1_MS)));
    assert_eq!(synced_a.next_attempt_at_epoch_ms, None);
    assert_eq!(synced_a.conflict_count, 0);

    wait_until_requests(&server, 2);
    assert_eq!(
        server.request_count(),
        2,
        "one upload request and the remote-check read of the due cadence"
    );
    let requests_a = server.requests();
    assert_eq!(requests_a[0].method, "POST");
    assert_eq!(requests_a[1].method, "GET");
    assert_eq!(requests_a[1].path, "/api/v1/activity/i55751801");
    let request_a = last_upload(&server);
    assert_eq!(request_a.method, "POST");
    assert_eq!(request_a.path, "/api/v1/athlete/0/activities");
    request_a.assert_external_id(&ride_a);
    assert_eq!(
        request_a.external_id().as_deref(),
        Some(format!("statsbiker:{ride_a}").as_str())
    );
    assert_eq!(request_a.part_names(), vec!["file"]);
    request_a.assert_basic_auth(DUMMY_KEY);
    assert!(
        request_a
            .query_param("name")
            .is_some_and(|name| !name.is_empty())
    );
    let fit_path_a = dir.path().join("ride-a.fit");
    let exported_a = shell
        .export_ride(&ride_a, ExportFormatDto::Fit, &fit_path_a.to_string_lossy())
        .expect("the FIT export writes");
    assert!(exported_a.byte_count > 0);
    let fit_a = fs::read(&fit_path_a).expect("the FIT export reads");
    request_a.assert_file_part(&fit_a);
    assert_eq!(
        request_a
            .file_part()
            .expect("the file part")
            .filename
            .as_deref(),
        Some(format!("{ride_a}.fit").as_str())
    );

    let detail_a = seen!(
        seen,
        "synced ride_detail",
        shell.ride_detail(&ride_a).expect("ride detail answers")
    );
    assert_eq!(detail_a.sync[0].state, "synced");
    assert_eq!(detail_a.sync[0].next_attempt_at_epoch_ms, None);
    assert_eq!(detail_a.uploads.len(), 1);
    assert_eq!(detail_a.uploads[0].destination, "intervals");
    assert_eq!(
        detail_a.uploads[0].external_id,
        format!("statsbiker:{ride_a}")
    );
    assert_eq!(detail_a.uploads[0].remote_id.as_deref(), Some("i55751801"));
    assert_eq!(
        detail_a.uploads[0].uploaded_at_epoch_ms,
        Some(at(SHELL_1_MS))
    );
    let history_a = seen!(
        seen,
        "synced history",
        shell
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(history_row(&history_a, &ride_a).sync_state, "synced");
    let audit_a = seen!(
        seen,
        "ride A audit",
        shell
            .sync_audit(Some(ride_a.clone()))
            .expect("sync_audit answers")
    );
    let outcomes: Vec<&str> = audit_a
        .entries
        .iter()
        .map(|entry| entry.outcome.as_str())
        .collect();
    assert_eq!(outcomes, vec!["queued", "uploaded"]);
    assert!(
        audit_a
            .entries
            .iter()
            .all(|entry| entry.actor == "automatic")
    );
    assert_eq!(audit_a.entries[1].destination, "intervals");
    assert_eq!(audit_a.entries[1].category, "rideUpload");
    assert_eq!(audit_a.entries[1].http_status, Some(201));
    shell.shutdown();
    drop(shell);

    // ---------------------------------------------------------------------
    // Drop and reopen: a ride queued before the restart uploads with its
    // original start time and no manual action
    // ---------------------------------------------------------------------
    server.script_upload_created("i55751802");
    let (shell2, clock2) = open_shell(&dir, SHELL_2_MS, &server.base_url(), &secrets);
    let restarted = seen!(
        seen,
        "restart sync_status",
        shell2.sync_status().expect("sync_status answers")
    );
    assert_eq!(
        restarted.credential.state, "saved",
        "the credential record and the keystore key survive the restart"
    );
    assert_eq!(restarted.queue.len(), 0);

    let ride_b = record_and_finish(&shell2, &clock2, 5);
    let queued_b = seen!(
        seen,
        "queued before restart",
        shell2.sync_status().expect("sync_status answers")
    );
    assert_eq!(queued_b.queue.len(), 1);
    assert_eq!(queued_b.queue[0].ride_id, ride_b);
    assert_eq!(queued_b.queue[0].state, "queued");
    let original_start_b = queued_b.queue[0].started_at_epoch_ms;
    assert_eq!(original_start_b, at(SHELL_2_MS));
    {
        let record_b = store_in(&dir)
            .read_record(&ride_id(&ride_b))
            .expect("the ride reads")
            .expect("the ride record exists");
        assert_eq!(
            record_b.header.started_at_epoch_ms, SHELL_2_MS,
            "the stored ride keeps its own start"
        );
    }
    assert_eq!(
        server.request_count(),
        2,
        "nothing uploads before the restart"
    );
    shell2.shutdown();
    drop(shell2);

    let (shell3, _clock3) = open_shell(&dir, SHELL_3_MS, &server.base_url(), &secrets);
    let before_b = seen!(
        seen,
        "reopened sync_status",
        shell3.sync_status().expect("sync_status answers")
    );
    assert_eq!(
        before_b.queue.len(),
        1,
        "the queued row survived the restart"
    );
    assert_eq!(before_b.queue[0].ride_id, ride_b);
    assert_eq!(
        before_b.queue[0].started_at_epoch_ms, original_start_b,
        "the queue row keeps the ride's original start"
    );
    assert_eq!(before_b.credential.state, "saved");
    shell3.start_sync_runner();
    let synced_b = wait_until_synced(&shell3, at(SHELL_3_MS));
    assert_eq!(synced_b.state, "synced");
    assert_eq!(synced_b.queue.len(), 0);
    assert_eq!(
        server.request_count(),
        3,
        "the restarted runner uploaded the queued ride with no command call; the cadence is not due yet"
    );
    let request_b = last_upload(&server);
    request_b.assert_external_id(&ride_b);
    request_b.assert_basic_auth(DUMMY_KEY);
    assert!(
        request_b
            .query_param("name")
            .is_some_and(|name| !name.is_empty())
    );
    // The uploaded FIT is the stored ride's own rendering — the original
    // start time the record carries is the one that left the client.
    let fit_path_b = dir.path().join("ride-b.fit");
    let exported_b = shell3
        .export_ride(&ride_b, ExportFormatDto::Fit, &fit_path_b.to_string_lossy())
        .expect("the FIT export writes");
    assert!(exported_b.byte_count > 0);
    let fit_b = fs::read(&fit_path_b).expect("the FIT export reads");
    request_b.assert_file_part(&fit_b);
    let detail_b = seen!(
        seen,
        "restart ride_detail",
        shell3.ride_detail(&ride_b).expect("ride detail answers")
    );
    assert_eq!(detail_b.sync[0].state, "synced");
    assert_eq!(detail_b.uploads.len(), 1);
    assert_eq!(detail_b.uploads[0].remote_id.as_deref(), Some("i55751802"));
    assert_eq!(
        detail_b.uploads[0].uploaded_at_epoch_ms,
        Some(at(SHELL_3_MS)),
        "the restart's own clock stamps the upload"
    );
    let audit_b = seen!(
        seen,
        "ride B audit",
        shell3
            .sync_audit(Some(ride_b.clone()))
            .expect("sync_audit answers")
    );
    let outcomes_b: Vec<&str> = audit_b
        .entries
        .iter()
        .map(|entry| entry.outcome.as_str())
        .collect();
    assert_eq!(outcomes_b, vec!["queued", "uploaded"]);
    shell3.shutdown();
    drop(shell3);

    // ---------------------------------------------------------------------
    // A 429 with Retry-After: the wait is the server's; the next due run
    // uploads
    // ---------------------------------------------------------------------
    let (shell4, clock4) = open_shell(&dir, SHELL_4_MS, &server.base_url(), &secrets);
    server.script(FakeAnswer::retry_after_seconds(7_200));
    let ride_c = record_and_finish(&shell4, &clock4, 4);
    let t = at(SHELL_4_MS);
    let limited = seen!(
        seen,
        "429 sync_tick",
        shell4.sync_tick(t).expect("sync_tick answers")
    );
    assert_eq!(limited.state, "failed");
    assert_eq!(limited.queue.len(), 1);
    assert_eq!(limited.queue[0].ride_id, ride_c);
    assert_eq!(limited.queue[0].state, "failed");
    assert_eq!(limited.queue[0].attempts, 1);
    assert_eq!(limited.queue[0].http_status, Some(429));
    assert_eq!(
        limited.queue[0].next_attempt_at_epoch_ms,
        Some(t + 7_200_000),
        "the wait is the server's Retry-After, not the 1 m ladder step"
    );
    assert_eq!(
        server.request_count(),
        4,
        "the 429 attempt; the cadence is not due at this instant"
    );
    let audit_c = seen!(
        seen,
        "ride C rate-limited audit",
        shell4
            .sync_audit(Some(ride_c.clone()))
            .expect("sync_audit answers")
    );
    let limited_row = audit_c
        .entries
        .last()
        .expect("the rate-limited attempt row");
    assert_eq!(limited_row.event, "upload");
    assert_eq!(limited_row.outcome, "rateLimited");
    assert_eq!(limited_row.http_status, Some(429));
    assert_eq!(limited_row.actor, "automatic");

    // The 1 m ladder step is not the wait: no attempt before the server's
    // instant, and the next due run uploads with the same external_id.
    let early = seen!(
        seen,
        "429 early sync_tick",
        shell4.sync_tick(t + 60_000).expect("sync_tick answers")
    );
    assert_eq!(early.queue.len(), 1);
    assert_eq!(early.queue[0].state, "failed");
    assert_eq!(early.queue[0].attempts, 1);
    assert_eq!(server.request_count(), 4, "the server's 2 h wait holds");
    // Just before the wait ends the interval of BE-65's remote-check cadence
    // has passed: the due run reads the two synced rides (unchanged).
    let before_just = server.request_count();
    let reads_before_due = cadence_reads_if_due(&server, &dir, t + 7_200_000 - 1);
    let just_before = seen!(
        seen,
        "429 just-before sync_tick",
        shell4
            .sync_tick(t + 7_200_000 - 1)
            .expect("sync_tick answers")
    );
    assert_eq!(just_before.queue.len(), 1);
    assert_eq!(reads_before_due, 2, "rides A and B are both synced");
    assert_eq!(
        server.request_count(),
        before_just + reads_before_due,
        "no second attempt; the cadence reads the synced rides once"
    );
    server.script_upload_created("i55751803");
    let due_c = seen!(
        seen,
        "429 due sync_tick",
        shell4.sync_tick(t + 7_200_000).expect("sync_tick answers")
    );
    assert_eq!(due_c.state, "synced");
    assert_eq!(due_c.queue.len(), 0);
    assert_eq!(
        server.request_count(),
        before_just + reads_before_due + 1,
        "the due upload; the cadence is one millisecond old and not due again"
    );
    assert_eq!(due_c.conflict_count, 0);
    let request_c = last_upload(&server);
    request_c.assert_external_id(&ride_c);
    request_c.assert_basic_auth(DUMMY_KEY);
    let detail_c = seen!(
        seen,
        "ride C ride_detail",
        shell4.ride_detail(&ride_c).expect("ride detail answers")
    );
    assert_eq!(detail_c.sync[0].state, "synced");
    assert_eq!(detail_c.uploads.len(), 1);
    assert_eq!(detail_c.uploads[0].remote_id.as_deref(), Some("i55751803"));
    assert_eq!(
        detail_c.uploads[0].uploaded_at_epoch_ms,
        Some(t + 7_200_000),
        "the upload instant is the due run's"
    );
    shell4.shutdown();
    drop(shell4);

    // ---------------------------------------------------------------------
    // Five failures walk the ladder 1 m / 5 m / 30 m / 2 h / 6 h and hold
    // ---------------------------------------------------------------------
    let (shell5, _clock5) = open_shell(&dir, SHELL_5_MS, &server.base_url(), &secrets);
    let ride_d = record_and_finish(&shell5, &_clock5, 6);
    let mut ladder = seen!(
        seen,
        "ladder start sync_status",
        shell5.sync_status().expect("sync_status answers")
    );
    assert_eq!(ladder.queue.len(), 1);
    assert_eq!(ladder.queue[0].ride_id, ride_d);
    assert_eq!(ladder.queue[0].state, "queued");

    // attempt, next wait of that attempt (1 m, 5 m, 30 m, 2 h, 6 h, then the
    // 6 h hold for every later attempt — SYNC-06, D-V4-10).
    let ladder_steps: [i64; 6] = [
        60_000, 300_000, 1_800_000, 7_200_000, 21_600_000, 21_600_000,
    ];
    let mut at_ms = at(SHELL_5_MS);
    for (index, step_ms) in ladder_steps.iter().enumerate() {
        let attempt = u32::try_from(index + 1).expect("the attempt number fits");
        if index > 0 {
            // Just before the scheduled instant nothing is attempted. An
            // interval of the remote-check cadence may pass here: the due run
            // reads the synced rides and uploads nothing.
            let cadence_reads = cadence_reads_if_due(&server, &dir, at_ms - 1);
            let before = server.request_count();
            let early = seen!(
                seen,
                "ladder early sync_tick",
                shell5.sync_tick(at_ms - 1).expect("sync_tick answers")
            );
            assert_eq!(early.queue.len(), 1);
            assert_eq!(early.queue[0].attempts, attempt - 1);
            assert_eq!(
                server.request_count(),
                before + cadence_reads,
                "attempt {attempt} is not due one millisecond early"
            );
        }
        server.script_status(500);
        let cadence_reads = cadence_reads_if_due(&server, &dir, at_ms);
        let before = server.request_count();
        ladder = seen!(
            seen,
            "ladder sync_tick",
            shell5.sync_tick(at_ms).expect("sync_tick answers")
        );
        assert_eq!(ladder.state, "failed");
        assert_eq!(ladder.queue.len(), 1);
        assert_eq!(ladder.queue[0].ride_id, ride_d);
        assert_eq!(ladder.queue[0].state, "failed");
        assert_eq!(ladder.queue[0].attempts, attempt);
        assert_eq!(ladder.queue[0].http_status, Some(500));
        assert_eq!(
            ladder.queue[0].next_attempt_at_epoch_ms,
            Some(at_ms + step_ms),
            "attempt {attempt} waits {step_ms} ms (the ladder step)"
        );
        assert_eq!(
            server.request_count(),
            before + cadence_reads + 1,
            "attempt {attempt}'s one upload (and the cadence reads when due)"
        );
        at_ms += step_ms;
    }
    // The hold instant after the sixth failure: six attempts were made, the
    // row waits 6 h again (not another step) and the repair stage below
    // happens well before that wait is due.
    let ladder_hold_at = at_ms;
    let held_cadence_reads = cadence_reads_if_due(&server, &dir, ladder_hold_at - 1);
    let before_held = server.request_count();
    let held = seen!(
        seen,
        "ladder held sync_tick",
        shell5
            .sync_tick(ladder_hold_at - 1)
            .expect("sync_tick answers")
    );
    assert_eq!(held.queue.len(), 1);
    assert_eq!(held.queue[0].attempts, 6);
    assert_eq!(held.queue[0].next_attempt_at_epoch_ms, Some(ladder_hold_at));
    assert_eq!(
        server.request_count(),
        before_held + held_cadence_reads,
        "the held row is not attempted; only the due cadence reads"
    );
    assert!(
        at(SHELL_7_MS) < ladder_hold_at,
        "the repair stage is before the 6 h hold"
    );
    let audit_d = seen!(
        seen,
        "ride D ladder audit",
        shell5
            .sync_audit(Some(ride_d.clone()))
            .expect("sync_audit answers")
    );
    assert_eq!(audit_d.entries.len(), 7, "one queued row and six attempts");
    assert_eq!(audit_d.entries[0].outcome, "queued");
    assert!(
        audit_d.entries[1..]
            .iter()
            .all(|entry| entry.event == "upload"
                && entry.outcome == "failed"
                && entry.http_status == Some(500)
                && entry.actor == "automatic"),
        "{:?}",
        audit_d.entries
    );
    shell5.shutdown();
    drop(shell5);

    // ---------------------------------------------------------------------
    // A 401 → credential rejected, one audit row, no request until
    // set_credential → the queue resumes with the same external_id
    // ---------------------------------------------------------------------
    let (shell6, clock6) = open_shell(&dir, SHELL_6_MS, &server.base_url(), &secrets);
    server.script_status(401);
    server.script_upload_created("i55751805");
    let ride_e = record_and_finish(&shell6, &clock6, 7);
    let t = at(SHELL_6_MS);
    let before = server.request_count();
    let rejected = seen!(
        seen,
        "401 sync_tick",
        shell6.sync_tick(t).expect("sync_tick answers")
    );
    assert_eq!(rejected.credential.state, "rejected");
    assert_eq!(rejected.state, "failed");
    // Ride D still holds its 6 h ladder wait; ride E's row stays in the queue.
    assert_eq!(rejected.queue.len(), 2);
    let row_e = rejected
        .queue
        .iter()
        .find(|row| row.ride_id == ride_e)
        .expect("ride E's row is listed");
    assert_eq!(
        row_e.state, "queued",
        "the row stays queued after an auth stop"
    );
    assert_eq!(row_e.http_status, Some(401));
    assert_eq!(row_e.next_attempt_at_epoch_ms, None);
    assert_eq!(server.request_count(), before + 1, "the one 401 request");
    let audit_e = seen!(
        seen,
        "ride E auth audit",
        shell6
            .sync_audit(Some(ride_e.clone()))
            .expect("sync_audit answers")
    );
    let auth_rows: Vec<(&str, &str, &str, Option<u16>)> = audit_e
        .entries
        .iter()
        .map(|entry| {
            (
                entry.event.as_str(),
                entry.outcome.as_str(),
                entry.actor,
                entry.http_status,
            )
        })
        .collect();
    assert_eq!(
        auth_rows,
        vec![
            ("queue", "queued", "automatic", None),
            ("auth", "authRejected", "automatic", Some(401)),
        ],
        "one auth audit row after the 401"
    );

    // While the credential is rejected nothing is attempted: neither an
    // automatic pass nor `sync_now` makes a request.
    let stopped = seen!(
        seen,
        "rejected sync_tick",
        shell6.sync_tick(t + 60_000).expect("sync_tick answers")
    );
    assert_eq!(stopped.credential.state, "rejected");
    assert_eq!(stopped.queue.len(), 2);
    let stopped_now = seen!(
        seen,
        "rejected sync_now",
        shell6.sync_now().expect("sync_now answers")
    );
    assert_eq!(stopped_now.queue.len(), 2);
    assert_eq!(
        server.request_count(),
        before + 1,
        "no request until set_credential (rotation)"
    );

    // Replace the key: the rejected word clears and the kept row resumes
    // with the same external_id — no duplicate remote activity.
    let rotated = seen!(
        seen,
        "set_credential rotated",
        shell6
            .set_credential("intervals", ROTATED_KEY)
            .expect("the replaced key saves")
    );
    assert_eq!(rotated.credential.state, "saved");
    assert_eq!(rotated.credential.last_four.as_deref(), Some("real"));
    assert_eq!(rotated.queue.len(), 2);
    assert_eq!(
        secrets.lock().expect("secrets lock").references(),
        vec![CREDENTIAL_REFERENCE.to_string()],
        "rotation replaces the keystore entry under the same reference"
    );
    let resumed = seen!(
        seen,
        "resumed sync_tick",
        shell6.sync_tick(t + 120_000).expect("sync_tick answers")
    );
    assert_eq!(
        resumed.state, "failed",
        "ride D's held wait keeps the destination failed"
    );
    assert_eq!(resumed.queue.len(), 1, "only ride D's wait remains");
    assert_eq!(resumed.queue[0].ride_id, ride_d);
    assert_eq!(resumed.credential.state, "saved");
    assert_eq!(server.request_count(), before + 2);
    let requests = server.requests();
    let auth_attempt = &requests[requests.len() - 2];
    let upload_attempt = &requests[requests.len() - 1];
    auth_attempt.assert_external_id(&ride_e);
    upload_attempt.assert_external_id(&ride_e);
    assert_eq!(
        auth_attempt.external_id(),
        upload_attempt.external_id(),
        "the resumed upload sends the same stable external_id"
    );
    auth_attempt.assert_basic_auth(DUMMY_KEY);
    upload_attempt.assert_basic_auth(ROTATED_KEY);
    let detail_e = seen!(
        seen,
        "ride E ride_detail",
        shell6.ride_detail(&ride_e).expect("ride detail answers")
    );
    assert_eq!(detail_e.sync[0].state, "synced");
    assert_eq!(
        detail_e.uploads.len(),
        1,
        "one remote activity, no duplicate"
    );
    assert_eq!(detail_e.uploads[0].remote_id.as_deref(), Some("i55751805"));
    assert_eq!(detail_e.uploads[0].uploaded_at_epoch_ms, Some(t + 120_000));
    let audit_e2 = seen!(
        seen,
        "ride E resumed audit",
        shell6
            .sync_audit(Some(ride_e.clone()))
            .expect("sync_audit answers")
    );
    let events: Vec<(&str, &str, &str)> = audit_e2
        .entries
        .iter()
        .map(|entry| (entry.event.as_str(), entry.outcome.as_str(), entry.actor))
        .collect();
    assert_eq!(
        events,
        vec![
            ("queue", "queued", "automatic"),
            ("auth", "authRejected", "automatic"),
            ("upload", "uploaded", "automatic"),
        ]
    );
    shell6.shutdown();
    drop(shell6);

    // ---------------------------------------------------------------------
    // Repair: a failed ride holding at 6 h (actor manual) and a
    // `remoteMissing` ride (new remote id); a remote edit → conflict →
    // keepLocal → synced, remote untouched
    // ---------------------------------------------------------------------
    let (shell7, _clock7) = open_shell(&dir, SHELL_7_MS, &server.base_url(), &secrets);
    let repair_now = at(SHELL_7_MS);
    assert!(
        repair_now < ladder_hold_at,
        "ride D is still holding its 6 h wait when it is repaired"
    );

    // Repair the failed ride D: the wait is reset and the ride uploads at
    // once, with actor `manual` on the repair and attempt rows.
    server.script_upload_created("i55751806");
    let before = server.request_count();
    let repaired_d = seen!(
        seen,
        "repair D",
        shell7.repair_ride(&ride_d).expect("repair_ride answers")
    );
    assert_eq!(repaired_d.state, "synced");
    assert_eq!(repaired_d.queue.len(), 0);
    assert_eq!(server.request_count(), before + 1);
    let request_d = server
        .last_request()
        .expect("the repair upload was captured");
    request_d.assert_external_id(&ride_d);
    request_d.assert_basic_auth(ROTATED_KEY);
    let detail_d = seen!(
        seen,
        "ride D repaired ride_detail",
        shell7.ride_detail(&ride_d).expect("ride detail answers")
    );
    assert_eq!(detail_d.sync[0].state, "synced");
    assert_eq!(detail_d.uploads.len(), 1);
    assert_eq!(detail_d.uploads[0].remote_id.as_deref(), Some("i55751806"));
    assert_eq!(
        detail_d.uploads[0].uploaded_at_epoch_ms,
        Some(repair_now),
        "repair uploads at once, bypassing the ladder wait"
    );
    let audit_d2 = seen!(
        seen,
        "ride D repair audit",
        shell7
            .sync_audit(Some(ride_d.clone()))
            .expect("sync_audit answers")
    );
    assert_eq!(audit_d2.entries.len(), 9);
    let tail: Vec<(&str, &str, &str)> = audit_d2.entries[7..]
        .iter()
        .map(|entry| (entry.event.as_str(), entry.outcome.as_str(), entry.actor))
        .collect();
    assert_eq!(
        tail,
        vec![
            ("repair", "queued", "manual"),
            ("upload", "uploaded", "manual"),
        ]
    );

    // A remote edit of ride C: one interval after the ladder stage's last
    // pass the due run's remote-check cadence reads the destination's synced
    // rides — A, B, D and E answer unchanged, ride C's copy is edited — and
    // records the conflict with the differing fields, never rewriting the
    // local record. The detection instant is the due run's own instant.
    let record_c_before = store_in(&dir)
        .read_record(&ride_id(&ride_c))
        .expect("the ride reads")
        .expect("ride C's record exists");
    let workout_name = record_c_before
        .plan
        .as_ref()
        .expect("a planned ride stores its plan")
        .workout_name
        .clone();
    let local_start = format_utc_stamp(
        i64::try_from(record_c_before.header.started_at_epoch_ms).expect("the start fits"),
    );
    let local_duration = format_duration_hms(sb_domain::ride_export(&record_c_before).duration_ms);
    let remote_start = "2026-12-23T00:00:00Z";
    let check_now =
        last_checked_at(&dir).expect("a pass ran in the ladder stage") + REMOTE_CHECK_INTERVAL_MS;
    let scripted_reads = script_cadence_reads(
        &server,
        &dir,
        Some((
            &ride_c,
            "i55751803",
            "Renamed in Intervals",
            remote_start,
            9_999,
        )),
        &[],
    );
    assert_eq!(scripted_reads, 5, "A, B, C, D and E are synced");
    let before = server.request_count();
    let edited_pass = seen!(
        seen,
        "edit C sync_tick",
        shell7.sync_tick(check_now).expect("sync_tick answers")
    );
    assert_eq!(edited_pass.conflict_count, 1);
    assert_eq!(
        server.request_count(),
        before + scripted_reads,
        "one single-activity read per synced ride, no upload"
    );
    let reads = server.requests();
    assert!(
        reads[before..]
            .iter()
            .all(|request| request.method == "GET"),
        "the cadence pass only reads"
    );
    let read_request = reads[before..]
        .iter()
        .find(|request| request.path == "/api/v1/activity/i55751803")
        .expect("ride C's remote copy was read");
    read_request.assert_basic_auth(ROTATED_KEY);
    let conflict_c = seen!(
        seen,
        "conflict C",
        shell7
            .sync_conflict(&ride_c)
            .expect("sync_conflict answers")
    );
    assert_eq!(conflict_c.reason, "remoteEdited");
    assert_eq!(conflict_c.detected_at_epoch_ms, check_now);
    let fields: Vec<sb_domain::SyncConflictField> = conflict_c
        .fields
        .iter()
        .map(|field| sb_domain::SyncConflictField {
            field: field.field.clone(),
            local_value: field.local_value.clone(),
            remote_value: field.remote_value.clone(),
        })
        .collect();
    assert_eq!(
        fields.len(),
        3,
        "name, start and duration differ: {fields:?}"
    );
    let name_field = fields
        .iter()
        .find(|field| field.field == "name")
        .expect("the name differs");
    assert_eq!(name_field.local_value, workout_name);
    assert_eq!(name_field.remote_value, "Renamed in Intervals");
    let start_field = fields
        .iter()
        .find(|field| field.field == "startTime")
        .expect("the start differs");
    assert_eq!(start_field.local_value, local_start);
    assert_eq!(start_field.remote_value, remote_start);
    let duration_field = fields
        .iter()
        .find(|field| field.field == "duration")
        .expect("the duration differs");
    assert_eq!(duration_field.local_value, local_duration);
    assert_eq!(duration_field.remote_value, format_duration_hms(9_999_000));

    // The shell reads the conflict: reason, differing fields, detection
    // instant, the state `conflict` and one audit row; the local record is
    // byte-identical after the check (never an overwrite).
    assert_eq!(conflict_c.ride_id, ride_c);
    assert_eq!(conflict_c.destination, "intervals");
    assert_eq!(conflict_c.reason, "remoteEdited");
    assert_eq!(conflict_c.detected_at_epoch_ms, check_now);
    assert_eq!(conflict_c.fields.len(), 3);
    let dto_name = conflict_c
        .fields
        .iter()
        .find(|field| field.field == "name")
        .expect("the conflict carries the name field");
    assert_eq!(dto_name.local_value, workout_name);
    assert_eq!(dto_name.remote_value, "Renamed in Intervals");
    let detail_c_conflict = seen!(
        seen,
        "conflict C ride_detail",
        shell7.ride_detail(&ride_c).expect("ride detail answers")
    );
    assert_eq!(detail_c_conflict.sync[0].state, "conflict");
    let status_conflict = seen!(
        seen,
        "conflict C sync_status",
        shell7.sync_status().expect("sync_status answers")
    );
    assert_eq!(status_conflict.state, "conflict");
    assert_eq!(status_conflict.conflict_count, 1);
    let audit_c_conflict = seen!(
        seen,
        "conflict C audit",
        shell7
            .sync_audit(Some(ride_c.clone()))
            .expect("sync_audit answers")
    );
    let conflict_row = audit_c_conflict
        .entries
        .last()
        .expect("the conflict audit row");
    assert_eq!(conflict_row.category, "rideUpload");
    assert_eq!(conflict_row.event, "conflict");
    assert_eq!(conflict_row.outcome, "remoteEdited");
    assert_eq!(conflict_row.http_status, Some(200));
    assert_eq!(conflict_row.actor, "automatic");
    assert_eq!(conflict_row.error_text, None);
    assert_eq!(
        store_in(&dir)
            .read_record(&ride_id(&ride_c))
            .expect("the ride reads")
            .expect("ride C's record exists"),
        record_c_before,
        "the remote check never rewrites the local record"
    );

    // keepLocal: the conflict closes, the ride is synced again with its
    // remote id and the original upload instant, and the remote is untouched
    // (no request leaves the client).
    let requests_before = server.request_count();
    let resolved = seen!(
        seen,
        "keepLocal resolve",
        shell7
            .resolve_conflict(&ride_c, "keepLocal")
            .expect("keepLocal resolves")
    );
    assert_eq!(resolved.conflict_count, 0);
    assert_eq!(resolved.state, "synced");
    assert_eq!(
        server.request_count(),
        requests_before,
        "keepLocal never writes to the remote copy"
    );
    let detail_c = seen!(
        seen,
        "ride C kept-local ride_detail",
        shell7.ride_detail(&ride_c).expect("ride detail answers")
    );
    assert_eq!(detail_c.sync[0].state, "synced");
    assert_eq!(detail_c.uploads.len(), 1);
    assert_eq!(detail_c.uploads[0].remote_id.as_deref(), Some("i55751803"));
    assert_eq!(
        detail_c.uploads[0].uploaded_at_epoch_ms,
        Some(at(SHELL_4_MS) + 7_200_000),
        "the original upload instant stays (D-V4-7)"
    );
    let audit_c_resolve = seen!(
        seen,
        "ride C resolve audit",
        shell7
            .sync_audit(Some(ride_c.clone()))
            .expect("sync_audit answers")
    );
    let resolve_row = audit_c_resolve
        .entries
        .last()
        .expect("the resolve audit row");
    assert_eq!(resolve_row.event, "resolve");
    assert_eq!(resolve_row.outcome, "keepLocal");
    assert_eq!(resolve_row.actor, "manual");
    assert_eq!(resolve_row.http_status, None);
    {
        let store = store_in(&dir);
        let closed = store
            .conflict(&ride_id(&ride_c), SyncDestination::Intervals)
            .expect("the conflict reads")
            .expect("the conflict row stays as the record");
        assert_eq!(closed.resolution, Some(ConflictResolution::KeepLocal));
        assert_eq!(
            store
                .read_record(&ride_id(&ride_c))
                .expect("the ride reads")
                .expect("ride C's record exists"),
            record_c_before,
            "keepLocal never rewrites the local record"
        );
    }
    // A later due run and `sync_now` make no request for the kept-local ride.
    let _ = seen!(
        seen,
        "post-keepLocal sync_tick",
        shell7
            .sync_tick(repair_now + 20_000)
            .expect("sync_tick answers")
    );
    let _ = seen!(
        seen,
        "post-keepLocal sync_now",
        shell7.sync_now().expect("sync_now answers")
    );
    assert_eq!(server.request_count(), requests_before);

    // A `remoteMissing` conflict on ride E: one interval later the due run's
    // cadence reads the synced rides again (ride C is skipped — its resolved
    // conflict stands) and ride E's copy answers 404; the repair below
    // re-uploads the ride and records a new remote id (SYNC-05, SYNC-08).
    let missing_now = last_checked_at(&dir).expect("the edit pass recorded its instant")
        + REMOTE_CHECK_INTERVAL_MS;
    let scripted_missing_reads = script_cadence_reads(&server, &dir, None, &[&ride_e]);
    assert_eq!(
        scripted_missing_reads, 4,
        "A, B, D and E are read; C is skipped (its resolved conflict stands)"
    );
    let before = server.request_count();
    let missing_pass = seen!(
        seen,
        "missing E sync_tick",
        shell7.sync_tick(missing_now).expect("sync_tick answers")
    );
    assert_eq!(missing_pass.conflict_count, 1);
    assert_eq!(server.request_count(), before + scripted_missing_reads);
    let reads = server.requests();
    assert!(
        reads[before..]
            .iter()
            .all(|request| request.method == "GET"),
        "the cadence pass only reads"
    );
    let missing_row = reads[before..]
        .iter()
        .find(|request| request.path == "/api/v1/activity/i55751805")
        .expect("ride E's remote copy was read");
    missing_row.assert_basic_auth(ROTATED_KEY);
    let conflict_e = seen!(
        seen,
        "conflict E",
        shell7
            .sync_conflict(&ride_e)
            .expect("sync_conflict answers")
    );
    assert_eq!(conflict_e.reason, "remoteMissing");
    assert!(conflict_e.fields.is_empty());
    assert_eq!(conflict_e.detected_at_epoch_ms, missing_now);
    let detail_e_conflict = seen!(
        seen,
        "conflict E ride_detail",
        shell7.ride_detail(&ride_e).expect("ride detail answers")
    );
    assert_eq!(detail_e_conflict.sync[0].state, "conflict");
    let audit_e_conflict = seen!(
        seen,
        "conflict E audit",
        shell7
            .sync_audit(Some(ride_e.clone()))
            .expect("sync_audit answers")
    );
    let missing_audit = audit_e_conflict
        .entries
        .last()
        .expect("the missing conflict audit row");
    assert_eq!(missing_audit.event, "conflict");
    assert_eq!(missing_audit.outcome, "remoteMissing");
    assert_eq!(missing_audit.http_status, Some(404));
    assert_eq!(missing_audit.actor, "automatic");

    server.script_upload_created("i55751807");
    let before = server.request_count();
    let repaired_e = seen!(
        seen,
        "repair E after remoteMissing",
        shell7.repair_ride(&ride_e).expect("repair_ride answers")
    );
    assert_eq!(repaired_e.state, "synced");
    assert_eq!(repaired_e.queue.len(), 0);
    assert_eq!(server.request_count(), before + 1);
    let request_e = server
        .last_request()
        .expect("the repair upload was captured");
    request_e.assert_external_id(&ride_e);
    request_e.assert_basic_auth(ROTATED_KEY);
    let detail_e_after = seen!(
        seen,
        "ride E repaired ride_detail",
        shell7.ride_detail(&ride_e).expect("ride detail answers")
    );
    assert_eq!(detail_e_after.sync[0].state, "synced");
    assert_eq!(detail_e_after.uploads.len(), 1);
    assert_eq!(
        detail_e_after.uploads[0].remote_id.as_deref(),
        Some("i55751807"),
        "the repair records the new remote id"
    );
    assert_eq!(
        detail_e_after.uploads[0].uploaded_at_epoch_ms,
        Some(repair_now)
    );
    {
        let store = store_in(&dir);
        let state = store
            .ride_state(&ride_id(&ride_e), SyncDestination::Intervals)
            .expect("the state reads")
            .expect("the state row exists");
        assert_eq!(state.state, SyncState::Synced);
        assert!(
            !state.remote_missing,
            "the missing flag is cleared by the repair"
        );
    }
    let audit_e_after = seen!(
        seen,
        "ride E repair audit",
        shell7
            .sync_audit(Some(ride_e.clone()))
            .expect("sync_audit answers")
    );
    let tail: Vec<(&str, &str, &str)> = audit_e_after.entries[audit_e_after.entries.len() - 2..]
        .iter()
        .map(|entry| (entry.event.as_str(), entry.outcome.as_str(), entry.actor))
        .collect();
    assert_eq!(
        tail,
        vec![
            ("repair", "queued", "manual"),
            ("upload", "uploaded", "manual"),
        ]
    );
    shell7.shutdown();
    drop(shell7);

    // ---------------------------------------------------------------------
    // A re-recorded duplicate with the same content hash is suppressed with
    // zero requests
    // ---------------------------------------------------------------------
    let (shell8, clock8) = open_shell(&dir, SHELL_8_MS, &server.base_url(), &secrets);
    let ride_f = record_and_finish(&shell8, &clock8, 4);
    {
        let store = store_in(&dir);
        let hash_c = store
            .finalisation(&ride_id(&ride_c))
            .expect("the finalisation reads")
            .expect("ride C is finalised")
            .content_hash;
        let hash_f = store
            .finalisation(&ride_id(&ride_f))
            .expect("the finalisation reads")
            .expect("ride F is finalised")
            .content_hash;
        assert_eq!(
            hash_f, hash_c,
            "the re-recorded ride carries the same recorded content hash as ride C"
        );
    }
    let queued_f = seen!(
        seen,
        "queued duplicate sync_status",
        shell8.sync_status().expect("sync_status answers")
    );
    assert_eq!(queued_f.queue.len(), 1);
    assert_eq!(queued_f.queue[0].ride_id, ride_f);
    let requests_before = server.request_count();
    let suppressed = seen!(
        seen,
        "duplicate sync_tick",
        shell8.sync_tick(at(SHELL_8_MS)).expect("sync_tick answers")
    );
    assert_eq!(suppressed.state, "synced");
    assert_eq!(
        suppressed.queue.len(),
        0,
        "the suppressed queue row is dropped"
    );
    assert_eq!(
        server.request_count(),
        requests_before,
        "a re-recorded duplicate makes zero requests"
    );
    let detail_f = seen!(
        seen,
        "duplicate ride_detail",
        shell8.ride_detail(&ride_f).expect("ride detail answers")
    );
    assert_eq!(
        detail_f.sync[0].state, "synced",
        "the ride reads synced, not localOnly"
    );
    assert_eq!(detail_f.uploads.len(), 1);
    assert_eq!(
        detail_f.uploads[0].remote_id.as_deref(),
        Some("i55751803"),
        "the duplicate names the original's remote activity"
    );
    assert_eq!(
        detail_f.uploads[0].uploaded_at_epoch_ms,
        Some(at(SHELL_8_MS)),
        "the instant the core recorded the suppression"
    );
    let audit_f = seen!(
        seen,
        "duplicate audit",
        shell8
            .sync_audit(Some(ride_f.clone()))
            .expect("sync_audit answers")
    );
    assert_eq!(audit_f.entries.len(), 2, "queued then suppressed");
    let suppression_row = audit_f.entries.last().expect("the suppression row");
    assert_eq!(suppression_row.category, "rideUpload");
    assert_eq!(suppression_row.event, "sameContentHash");
    assert_eq!(suppression_row.outcome, "suppressed");
    assert_eq!(suppression_row.http_status, None);
    assert_eq!(suppression_row.actor, "automatic");
    let note = suppression_row.error_text.as_deref().unwrap_or_default();
    assert!(
        note.contains(&ride_c),
        "the suppression detail names the original ride: {note}"
    );
    let history_f = seen!(
        seen,
        "duplicate history",
        shell8
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert_eq!(history_row(&history_f, &ride_f).sync_state, "synced");
    let _ = seen!(
        seen,
        "duplicate later sync_tick",
        shell8
            .sync_tick(at(SHELL_8_MS) + 3_600_000)
            .expect("sync_tick answers")
    );
    assert_eq!(server.request_count(), requests_before);

    // ---------------------------------------------------------------------
    // Delete a synced ride → tombstone, zero later requests
    // ---------------------------------------------------------------------
    let unconfirmed = shell8
        .delete_ride(&ride_b, false)
        .expect_err("an unconfirmed delete is refused");
    assert!(!unconfirmed.retryable);
    let _ = seen!(seen, "unconfirmed delete refused", unconfirmed);
    assert!(
        store_in(&dir)
            .read_record(&ride_id(&ride_b))
            .expect("the ride reads")
            .is_some(),
        "the unconfirmed delete changes nothing"
    );

    let requests_before = server.request_count();
    let deleted = seen!(
        seen,
        "delete synced ride B",
        shell8
            .delete_ride(&ride_b, true)
            .expect("the confirmed delete writes the tombstone")
    );
    assert_eq!(deleted.ride_id, ride_b);
    assert_eq!(
        deleted.deleted_at_epoch_ms,
        at(SHELL_8_MS),
        "the tombstone carries the core clock's instant"
    );
    {
        let store = store_in(&dir);
        let tombstone = store
            .ride_deletion(&ride_id(&ride_b))
            .expect("the tombstone reads")
            .expect("ride B carries a tombstone");
        assert_eq!(tombstone.deleted_at_ms, SHELL_8_MS);
        assert_eq!(tombstone.reason, DeletionReason::Athlete);
        assert!(tombstone.content_hash.starts_with("fnv1a64:"));
        assert_eq!(
            store
                .read_record(&ride_id(&ride_b))
                .expect("the ride reads"),
            None,
            "the ride rows are gone with the tombstone"
        );
        assert_eq!(
            store
                .queue_row(&ride_id(&ride_b), SyncDestination::Intervals)
                .expect("the queue reads"),
            None,
            "BE-67: the working sync rows go with the tombstone"
        );
        assert_eq!(
            store
                .ride_state(&ride_id(&ride_b), SyncDestination::Intervals)
                .expect("the state reads"),
            None
        );
        assert_eq!(
            store
                .conflict(&ride_id(&ride_b), SyncDestination::Intervals)
                .expect("the conflict reads"),
            None
        );
    }
    let gone_detail = shell8
        .ride_detail(&ride_b)
        .expect_err("a deleted ride has no detail");
    assert!(!gone_detail.retryable);
    let _ = seen!(seen, "deleted ride_detail refused", gone_detail);
    let history_after = seen!(
        seen,
        "post-delete history",
        shell8
            .ride_history(&history_query())
            .expect("history answers")
    );
    assert!(
        history_after.rides.iter().all(|row| row.ride_id != ride_b),
        "the deleted ride is off the history list"
    );
    let audit_b_after = seen!(
        seen,
        "post-delete ride B audit",
        shell8
            .sync_audit(Some(ride_b.clone()))
            .expect("sync_audit answers")
    );
    assert_eq!(
        audit_b_after.entries.len(),
        2,
        "BE-67: the ride's audit rows remain after the delete"
    );
    let status_after_delete = seen!(
        seen,
        "post-delete sync_status",
        shell8.sync_status().expect("sync_status answers")
    );
    assert_eq!(status_after_delete.queue.len(), 0);

    // A due run, `sync_now` and a repair make no request for the deleted ride:
    // the due run's remote-check cadence reads the remaining synced rides (A,
    // D and F — C and E carry conflict records and are skipped), `sync_now` at
    // the shell's instant is not due, and the tombstoned repair is refused.
    let post_delete_reads = script_cadence_reads(&server, &dir, None, &[]);
    assert_eq!(
        post_delete_reads, 3,
        "A, D and F are read; C and E carry conflict records and deleted B is skipped"
    );
    let _ = seen!(
        seen,
        "post-delete sync_tick",
        shell8
            .sync_tick(at(SHELL_8_MS) + 86_400_000)
            .expect("sync_tick answers")
    );
    let _ = seen!(
        seen,
        "post-delete sync_now",
        shell8.sync_now().expect("sync_now answers")
    );
    let refused_repair = shell8
        .repair_ride(&ride_b)
        .expect_err("a tombstoned ride is refused by repair");
    assert!(!refused_repair.retryable);
    let _ = seen!(seen, "tombstoned repair refused", refused_repair);
    let after_delete = server.requests();
    assert_eq!(
        after_delete.len(),
        requests_before + post_delete_reads,
        "only the due cadence pass reads after the delete"
    );
    assert!(
        after_delete[requests_before..]
            .iter()
            .all(|request| request.method == "GET"),
        "the due cadence pass only reads"
    );
    assert!(
        after_delete[requests_before..]
            .iter()
            .all(|request| request.path != "/api/v1/activity/i55751802"),
        "a deleted synced ride makes zero later requests"
    );

    // ---------------------------------------------------------------------
    // The key never appears in any audit row or any DTO JSON
    // ---------------------------------------------------------------------
    let all_audit = seen!(
        seen,
        "final sync_audit",
        shell8
            .sync_audit(None)
            .expect("sync_audit answers all rows")
    );
    // 26 rows: A 2 (queue, upload), B 2 (queue, upload — kept after the
    // delete), C 5 (queue, 429, upload, conflict, keepLocal), D 9 (queue, six
    // ladder failures, repair, upload), E 6 (queue, 401, upload, conflict,
    // repair, upload), F 2 (queue, suppressed).
    assert_eq!(
        all_audit.total_count, 26,
        "every stage wrote its audit rows"
    );
    for entry in &all_audit.entries {
        let text = format!("{entry:?}");
        assert_no_key("an audit row", &text);
        let json = serde_json::to_string(entry).expect("the audit row serialises");
        assert_no_key("an audit row json", &json);
    }
    for text in &seen {
        assert_no_key("a DTO", text);
    }
    assert!(!seen.is_empty());
    shell8.shutdown();
    drop(shell8);
    drop(secrets);
}
