//! BE-57 — the upload seam: one stored ride uploads to the local fake
//! Intervals.icu server (SYNC-01, SYNC-03, NFR-64, Q45 = a, D-V4-17).
//!
//! One rehearsal through the shell's service layer over `sb-adapter-sim`, a
//! temporary data dir and a hand-advanced `ManualClock`: record and finish
//! one planned ride through the existing three-tap flow, point the runtime's
//! `upload_base_url` at `sb_testkit::FakeIntervalsServer`, then call
//! `Shell::upload_ride_once`. The captured request carries the stable
//! `external_id=statsbiker:<ride id>`, the multipart `file` part equals the
//! FIT export of the same stored ride and Basic `API_KEY:<dummy>`; a second
//! call sends the same `external_id` and the scripted all-dups answer is
//! `AlreadySynced`. With `ride_upload` off (the fresh-store default) the call
//! refuses non-retryably and the fake server observes zero requests.
//!
//! No wall clock (ManualClock only), no non-loopback network, no webview, no
//! Tauri command in Phase A. Only the `sim` build has a trainer to ride
//! against (Q9 = a); without the feature this target compiles to zero tests,
//! and `tests/sync_upload_service.rs` covers the same seam in the default
//! build.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ipc::ExportFormatDto;
use sb_ports::{SyncDestination, SyncSwitchKind, SyncSwitchesPort, UploadOutcome};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, ManualClock};

/// The obvious dummy of §2.3 item 12 — never a real key.
const DUMMY_KEY: &str = "test-key-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during the test.
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-sync-upload-{tag}-{}-{}",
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

/// Turn `ride_upload` on in the stored switches before the shell opens (the
/// switch port on the store is the writer; the shell seam only reads it).
fn enable_ride_upload(dir: &DataDir) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let switches = store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .expect("ride upload switches on");
    assert!(switches.ride_upload);
}

/// A deterministic runtime: the simulator, the temp SQLite store, a manual
/// clock and the fake server's loopback base URL as the upload destination.
fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

/// Record and finish one planned ride through the existing sim flow (list →
/// choose → GO → pump → finish) and answer its ride id.
fn record_and_finish_planned_ride(shell: &Shell, clock: &ManualClock) -> String {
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
    let pre_ride = shell
        .choose_workout(&highlighted)
        .expect("the highlighted entry is in the library");
    assert_eq!(pre_ride.workout_id, highlighted);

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
    assert!(summary.finalised, "DATA-02: the ride is finalised");
    ride_id
}

#[test]
fn one_stored_ride_uploads_to_the_fake_server_and_a_repeat_is_already_synced() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");
    server.script_already_exists("i55751783");

    let dir = DataDir::new("upload");
    enable_ride_upload(&dir);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");

    let ride_id = record_and_finish_planned_ride(&shell, &clock);

    // The same ride's FIT export through the shell — the bytes the multipart
    // `file` part must carry (DATA-11: the native record is canonical, FIT is
    // derived; the uploaded FIT is the athlete's own export rendering).
    let fit_path = dir.path().join("ride.fit");
    let exported = shell
        .export_ride(&ride_id, ExportFormatDto::Fit, &fit_path.to_string_lossy())
        .expect("the ride's FIT export writes");
    assert!(
        exported.byte_count > 0,
        "the FIT export carries bytes: {exported:?}"
    );
    let fit_bytes = fs::read(&fit_path).expect("the FIT export file reads");

    // First call: 201 created → Uploaded with the remote id.
    let report = shell
        .upload_ride_once(&ride_id, DUMMY_KEY)
        .expect("the upload answers a report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(report.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(report.retry_after_s, None);
    assert_eq!(report.error_text, None);
    let debug = format!("{report:?}");
    assert!(
        !debug.contains(DUMMY_KEY),
        "the key never prints in the report: {debug}"
    );

    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the upload was captured");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/athlete/0/activities");
    request.assert_external_id(&ride_id);
    assert_eq!(
        request.external_id().as_deref(),
        Some(format!("statsbiker:{ride_id}").as_str())
    );
    assert_eq!(request.part_names(), vec!["file"]);
    request.assert_file_part(&fit_bytes);
    request.assert_basic_auth(DUMMY_KEY);
    let part = request.file_part().expect("the file part");
    assert_eq!(
        part.filename.as_deref(),
        Some(format!("{ride_id}.fit").as_str())
    );

    // Second call: the same stable external_id and the same FIT bytes; the
    // server's 200 all-dups answer is AlreadySynced naming the existing id.
    let repeat = shell
        .upload_ride_once(&ride_id, DUMMY_KEY)
        .expect("the repeat answers a report");
    assert_eq!(repeat.outcome, UploadOutcome::AlreadySynced);
    assert_eq!(repeat.http_status, Some(200));
    assert_eq!(repeat.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(repeat.retry_after_s, None);
    assert_eq!(repeat.error_text, None);

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        request.assert_external_id(&ride_id);
        request.assert_file_part(&fit_bytes);
        request.assert_basic_auth(DUMMY_KEY);
    }
    assert_eq!(
        requests[1].external_id(),
        requests[0].external_id(),
        "every attempt carries the one stable external_id"
    );
    assert_eq!(server.answers_remaining(), 0);

    shell.shutdown();
}

#[test]
fn with_ride_upload_off_the_seam_refuses_and_makes_zero_requests() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");

    // A fresh store: all four switches off (SYNC-16, D-V4-8). Nothing turns
    // ride upload on.
    let dir = DataDir::new("off");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");

    let ride_id = record_and_finish_planned_ride(&shell, &clock);

    let error = shell
        .upload_ride_once(&ride_id, DUMMY_KEY)
        .expect_err("ride upload is off");
    assert!(!error.retryable, "the switch-off refusal is not retryable");
    assert!(
        error.message.contains("ride upload is off"),
        "the refusal says why: {error:?}"
    );
    assert!(
        !error.message.contains(DUMMY_KEY),
        "the refusal never echoes the key: {error:?}"
    );

    assert_eq!(
        server.request_count(),
        0,
        "zero requests left the client with the switch off"
    );
    assert_eq!(
        server.answers_remaining(),
        1,
        "the scripted answer was never consumed"
    );

    shell.shutdown();
}

#[test]
fn an_unknown_ride_is_refused_before_any_request() {
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");

    let dir = DataDir::new("unknown");
    enable_ride_upload(&dir);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens");

    let error = shell
        .upload_ride_once("ride-missing", DUMMY_KEY)
        .expect_err("an unknown ride never uploads");
    assert!(!error.retryable);
    assert!(
        error.message.contains("ride-missing"),
        "the refusal names the ride: {error:?}"
    );
    assert_eq!(server.request_count(), 0);
    assert_eq!(server.answers_remaining(), 1);

    shell.shutdown();
}
