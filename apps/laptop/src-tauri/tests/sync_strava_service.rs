//! BE-80 — the Strava ride upload destination wired in the shell (SYNC-11):
//! one `UploadPort` per destination (`SyncUploads`), the Strava credential
//! under `statsbiker.sync.strava`, the Strava switches row, the upload id
//! recorded as the remote id and the state `synced`; a 429 with the
//! destination's rate-limit answer sets the wait and the next due pass after
//! that instant retries; the Intervals.icu destination is untouched.
//!
//! Default build (no trainer adapter): a seeded real temp store, the testkit's
//! `FakeTrainer`, `InMemorySecrets` and the loopback `FakeIntervalsServer`.
//! No wall clock (`ManualClock`), no non-loopback socket, no Strava credential
//! beyond the obvious dummy of §2.3 item 12 (`test-token-not-real`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, ExportFormat, InterventionKind, Metric, Millis,
    RideDevice, RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, SyncState,
    Watt, ride_export,
};
use sb_ports::{
    KeystoreAvailability, PortError, RideLogPort, Secret, SecretPort, SyncDestination,
    SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeAnswer, FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock};

const DUMMY_TOKEN: &str = "test-token-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
const RATE_LIMIT_DATE: &str = "Fri, 02 Jan 1970 20:11:05 GMT";
const STRAVA: SyncDestination = SyncDestination::Strava;
const INTERVALS: SyncDestination = SyncDestination::Intervals;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-sync-strava-service-{tag}-{}-{}",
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

/// Seed a finalised free ride straight into the store.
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

/// The runtime over the temp dir with the shared keystore double and the fake
/// server's loopback URL as the one base URL for both destinations.
fn runtime_with_secrets(
    dir: &DataDir,
    clock: Arc<ManualClock>,
    base_url: String,
    secrets: SharedSecrets,
) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(sb_ports::Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(secrets),
    }
}

/// Save the Strava credential through the core's own call and switch Strava's
/// `ride upload` on; the Intervals.icu switches row stays all off. Answers the
/// shell's keystore double (holding the token) and the shared handle the test
/// keeps to read it back.
fn configure_strava_with_secrets(
    dir: &DataDir,
    now_ms: i64,
) -> (SharedSecrets, Arc<Mutex<InMemorySecrets>>) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let mut secrets = InMemorySecrets::new();
    let view = sb_app::set_credential_for(
        STRAVA,
        &mut secrets,
        &mut store,
        &Secret::new(DUMMY_TOKEN),
        now_ms,
    )
    .expect("the Strava credential saves");
    assert_eq!(view.state, sb_domain::SyncCredentialState::Saved);
    store
        .set_sync_switch(STRAVA, SyncSwitchKind::RideUpload, true)
        .expect("the Strava switch writes");
    let shared = Arc::new(Mutex::new(secrets));
    (SharedSecrets(Arc::clone(&shared)), shared)
}

#[test]
fn the_shell_uploads_a_strava_queued_ride_records_the_upload_id_and_leaves_intervals_guarded() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created("2847193642"));
    let dir = DataDir::new("upload");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797444000000", EPOCH_MS, 210);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let (secrets_port, _shared) = configure_strava_with_secrets(&dir, now_ms);

    // Enqueue for Strava only (its switches row is the only one on).
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the log opens");
        let mut queue_store = SqliteStore::open_in_data_dir(dir.path()).expect("the queue opens");
        assert!(
            sb_app::enqueue_if_enabled(
                STRAVA,
                &store,
                &store,
                &mut queue_store,
                ride.as_str(),
                now_ms,
            )
            .expect("the enqueue answers")
        );
        assert!(
            !sb_app::enqueue_if_enabled(
                INTERVALS,
                &store,
                &store,
                &mut queue_store,
                ride.as_str(),
                now_ms,
            )
            .expect("the enqueue answers"),
            "the Intervals.icu switch is off: nothing is queued there"
        );
    }
    assert_eq!(
        SqliteStore::open_in_data_dir(dir.path())
            .unwrap()
            .pending_count(STRAVA)
            .unwrap(),
        1
    );

    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_with_secrets(&dir, Arc::clone(&clock), server.base_url(), secrets_port),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");

    // One automatic pass: the Strava destination runs through its own adapter
    // (the Strava client, not the Intervals.icu one) and the fake server
    // answers the scripted Strava 201.
    let status = shell.sync_tick(now_ms).expect("sync_tick answers");
    // The RC-11 status view still names the Intervals.icu destination, whose
    // switches are off: the Strava rows are not its queue rows.
    assert_eq!(status.destination, "intervals");
    assert_eq!(status.queued_count, 0);

    assert_eq!(server.request_count(), 1, "exactly one Strava request");
    let request = server
        .last_request()
        .expect("the Strava request was captured");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/api/v3/uploads");
    request.assert_bearer_auth(DUMMY_TOKEN);
    assert_eq!(request.form_field("data_type").as_deref(), Some("fit"));
    assert_eq!(
        request.form_field("external_id").as_deref(),
        Some("statsbiker:ride-1797444000000")
    );
    assert_eq!(request.form_field("name").as_deref(), Some("Free ride"));
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the verifying store opens");
    let record = store.read_record(&ride).unwrap().expect("the ride reads");
    let fit_bytes = sb_adapter_export::export(&ride_export(&record), ExportFormat::Fit)
        .expect("the FIT render exports");
    request.assert_file_part(&fit_bytes);
    let debug = format!("{request:?}");
    assert!(!debug.contains(DUMMY_TOKEN), "{debug}");

    // The state row names the upload id as the remote id, the queue row is
    // gone and the audit row carries the Strava destination.
    let state = store.ride_state(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("2847193642"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(now_ms));
    assert_eq!(store.queue_row(&ride, STRAVA).unwrap(), None);
    assert_eq!(
        store.ride_state(&ride, INTERVALS).unwrap(),
        None,
        "the Intervals.icu destination is untouched"
    );
    let audit = store.audit_read(Some(&ride)).unwrap();
    let upload = audit
        .entries
        .iter()
        .find(|entry| entry.event == "upload")
        .expect("the upload audit row");
    assert_eq!(upload.destination, STRAVA);
    assert_eq!(upload.outcome, "uploaded");
    assert_eq!(upload.http_status, Some(201));
    for entry in &audit.entries {
        let text = format!("{:?}", entry.error_text);
        assert!(!text.contains(DUMMY_TOKEN), "{text}");
    }
}

#[test]
fn a_strava_429_sets_the_rate_limit_wait_and_the_shell_retries_after_it() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_rate_limited(
        "600,30000",
        "692,29300",
        RATE_LIMIT_DATE,
    ));
    server.script(FakeAnswer::strava_upload_created("2847194000123"));
    let dir = DataDir::new("rate-limit");
    let ride = seed_stored_finalised_ride(&dir, "ride-1797444000001", EPOCH_MS, 230);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let (secrets_port, _shared) = configure_strava_with_secrets(&dir, now_ms);
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the log opens");
        let mut queue_store = SqliteStore::open_in_data_dir(dir.path()).expect("the queue opens");
        assert!(
            sb_app::enqueue_if_enabled(
                STRAVA,
                &store,
                &store,
                &mut queue_store,
                ride.as_str(),
                now_ms,
            )
            .unwrap()
        );
    }

    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_with_secrets(&dir, Arc::clone(&clock), server.base_url(), secrets_port),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");

    // First pass: the documented 429 with the rate-limit headers the Date
    // header pins to 20:11:05Z → the next quarter-hour window is 235 s away.
    shell.sync_tick(now_ms).expect("sync_tick answers");
    assert_eq!(server.request_count(), 1);
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the verifying store opens");
    let state = store.ride_state(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Failed);
    assert_eq!(state.http_status, Some(429));
    let row = store.queue_row(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(row.attempts, 1);
    assert_eq!(row.next_attempt_at_ms, Some(now_ms + 235_000));

    // Before the wait elapsed the shell makes no request.
    shell
        .sync_tick(now_ms + 234_999)
        .expect("sync_tick answers");
    assert_eq!(server.request_count(), 1);

    // At the wait the shell retries with the same external_id and syncs with
    // the upload id the destination answered.
    let retry_ms = now_ms + 235_000;
    shell.sync_tick(retry_ms).expect("sync_tick answers");
    assert_eq!(server.request_count(), 2);
    let requests = server.requests();
    assert_eq!(
        requests[0].form_field("external_id"),
        requests[1].form_field("external_id")
    );
    assert_eq!(
        requests[1].form_field("external_id").as_deref(),
        Some("statsbiker:ride-1797444000001")
    );
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the verifying store opens");
    let state = store.ride_state(&ride, STRAVA).unwrap().unwrap();
    assert_eq!(state.state, SyncState::Synced);
    assert_eq!(state.remote_id.as_deref(), Some("2847194000123"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(retry_ms));
    assert_eq!(store.queue_row(&ride, STRAVA).unwrap(), None);
}
