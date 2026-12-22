//! BE-57 — the shell's `upload_ride_once` seam in the default build (no
//! trainer adapter, SYNC-01, SYNC-03, NFR-64).
//!
//! The feature-complete rehearsal lives in `tests/sync_upload.rs` behind
//! `sim`; this target drives the same service method with a seeded real temp
//! store, the testkit's fake trainer and `FakeIntervalsServer` so the shell's
//! upload seam is measured in the workspace test and coverage jobs the same
//! way as `device_pairing_service` / `forget_device_service`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{RideLogPort, SyncDestination, SyncSwitchKind, SyncSwitchesPort, UploadOutcome};
use sb_shell_laptop::{DEFAULT_UPLOAD_BASE_URL, Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeTrainer, ManualClock};

const DUMMY_KEY: &str = "test-key-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean application-data directory for one run, removed on drop.
struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-sync-upload-service-{tag}-{}-{}",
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

/// Seed a finalised free ride straight into the store (a finalised ride the
/// shell's upload seam can render and send).
fn seed_stored_finalised_ride(dir: &DataDir, raw_id: &str, started_at_ms: u64) -> RideId {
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
        .append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 215)])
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

fn enable_ride_upload(dir: &DataDir) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let switches = store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .expect("ride upload switches on");
    assert!(switches.ride_upload);
}

fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

#[test]
fn the_default_build_seam_uploads_a_stored_ride_and_refuses_with_the_switch_off() {
    // With ride upload on: one stored ride reaches the fake server.
    let server = FakeIntervalsServer::start();
    server.script_upload_created("i55751783");
    let dir = DataDir::new("on");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797444000000", EPOCH_MS);
    enable_ride_upload(&dir);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock), server.base_url()),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");

    let report = shell
        .upload_ride_once(ride.as_str(), DUMMY_KEY)
        .expect("the upload answers a report");
    assert_eq!(report.outcome, UploadOutcome::Uploaded);
    assert_eq!(report.http_status, Some(201));
    assert_eq!(report.remote_id.as_deref(), Some("i55751783"));
    assert_eq!(server.request_count(), 1);
    let request = server.last_request().expect("the upload was captured");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v1/athlete/0/activities");
    request.assert_external_id(ride.as_str());
    assert_eq!(request.query_param("name").as_deref(), Some("Free ride"));
    assert_eq!(request.part_names(), vec!["file"]);
    request.assert_basic_auth(DUMMY_KEY);
    shell.shutdown();

    // A fresh store has all four switches off: the call refuses non-retryably
    // and the server observes zero requests. The production default base URL is
    // what wire() puts on the runtime when no test overrides it.
    let off_server = FakeIntervalsServer::start();
    off_server.script_upload_created("i55751783");
    let off_dir = DataDir::new("off");
    let off_ride = seed_stored_finalised_ride(&off_dir, "ride-1797444000001", EPOCH_MS);
    let off_clock = Arc::new(ManualClock::new(EPOCH_MS));
    let off_shell = Shell::from_runtime(
        runtime_in(
            &off_dir,
            Arc::clone(&off_clock),
            off_server.base_url().to_owned(),
        ),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");

    let error = off_shell
        .upload_ride_once(off_ride.as_str(), DUMMY_KEY)
        .expect_err("ride upload is off");
    assert!(!error.retryable);
    assert!(
        error.message.contains("ride upload is off"),
        "the refusal says why: {error:?}"
    );
    assert_eq!(off_server.request_count(), 0);
    assert_eq!(off_server.answers_remaining(), 1);
    assert_eq!(DEFAULT_UPLOAD_BASE_URL, "https://intervals.icu");
    off_shell.shutdown();
}
