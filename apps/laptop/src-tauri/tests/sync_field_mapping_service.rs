//! BE-81 — the per-destination field mapping through the shell (SYNC-12):
//! the drawn defaults (Description off, Privacy and Sport type on) on the
//! first attempt, a changed mapping stored in `sync_field_mapping` that
//! survives a restart of the shell, and the next attempt carrying exactly the
//! mapped Strava fields — an opted-out field is absent from the request.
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
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Metric, Millis, RideDevice,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{
    FieldMapping, FieldMappingField, KeystoreAvailability, PortError, RideLogPort, Secret,
    SecretPort, SyncDestination, SyncFieldMappingPort, SyncSwitchKind, SyncSwitchesPort,
};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeAnswer, FakeIntervalsServer, FakeTrainer, InMemorySecrets, ManualClock};

const DUMMY_TOKEN: &str = "test-token-not-real";
const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
const STRAVA: SyncDestination = SyncDestination::Strava;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-sync-field-mapping-service-{tag}-{}-{}",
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
/// `ride upload` on; answers the shared keystore handle the two shells share.
fn configure_strava(dir: &DataDir, now_ms: i64) -> Arc<Mutex<InMemorySecrets>> {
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
    Arc::new(Mutex::new(secrets))
}

fn enqueue(dir: &DataDir, ride: &RideId, now_ms: i64) {
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the log opens");
    let mut queue_store = SqliteStore::open_in_data_dir(dir.path()).expect("the queue opens");
    assert!(
        sb_app::enqueue_if_enabled(
            STRAVA,
            &store,
            &store,
            &mut queue_store,
            ride.as_str(),
            now_ms
        )
        .expect("the enqueue answers")
    );
}

#[test]
fn a_changed_mapping_survives_a_restart_and_the_next_attempt_carries_it() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created("2847193642"));
    server.script(FakeAnswer::strava_upload_created("2847193999"));
    let dir = DataDir::new("restart");
    let first_ride = seed_stored_finalised_ride(&dir, "ride-mapping-a", EPOCH_MS, 210);
    let second_ride = seed_stored_finalised_ride(&dir, "ride-mapping-b", EPOCH_MS + 3_600_000, 215);
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let shared = configure_strava(&dir, now_ms);
    enqueue(&dir, &first_ride, now_ms);

    // First shell: the drawn defaults apply — Description is off, Privacy and
    // Sport type are on, so the Strava request carries name, visibility and
    // sport_type and no description.
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    {
        let shell = Shell::from_runtime(
            runtime_with_secrets(
                &dir,
                Arc::clone(&clock),
                server.base_url(),
                SharedSecrets(Arc::clone(&shared)),
            ),
            SLOW_TICK,
        )
        .expect("the shell opens over the store");
        shell.sync_tick(now_ms).expect("sync_tick answers");
    }
    assert_eq!(server.request_count(), 1, "exactly one Strava request");
    let first = server
        .last_request()
        .expect("the first request was captured");
    assert_eq!(first.path, "/api/v3/uploads");
    assert_eq!(first.form_field("name").as_deref(), Some("Free ride"));
    assert_eq!(
        first.form_field("description"),
        None,
        "Description is off by default: the request carries no description"
    );
    assert_eq!(
        first.form_field("visibility").as_deref(),
        Some("only_me"),
        "Privacy `Private` is on"
    );
    assert_eq!(
        first.form_field("sport_type").as_deref(),
        Some("Ride"),
        "Sport type `Ride` is on"
    );

    // The athlete changes the mapping through the core's use case: description
    // on, name and sport type opted out (privacy stays on).
    {
        let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        let mut settings = sb_app::FieldMappingSettings::new(&mut store);
        settings
            .set_field(STRAVA, FieldMappingField::Description, true)
            .expect("description on");
        settings
            .set_field(STRAVA, FieldMappingField::Name, false)
            .expect("name off");
        settings
            .set_field(STRAVA, FieldMappingField::SportType, false)
            .expect("sport type off");
    }

    // "Restart": a fresh shell over the same data directory (a new runtime and
    // store connection). The mapping is read from the store, not from memory.
    enqueue(&dir, &second_ride, now_ms);
    let reopened = SqliteStore::open_in_data_dir(dir.path()).expect("the store reopens");
    let mut stored = FieldMapping::defaults(STRAVA);
    stored.set_enabled(FieldMappingField::Description, true);
    stored.set_enabled(FieldMappingField::Name, false);
    stored.set_enabled(FieldMappingField::SportType, false);
    assert_eq!(
        reopened.field_mapping(STRAVA).expect("the mapping reads"),
        stored,
        "the changed mapping survived the restart"
    );
    drop(reopened);

    let shell = Shell::from_runtime(
        runtime_with_secrets(
            &dir,
            Arc::clone(&clock),
            server.base_url(),
            SharedSecrets(Arc::clone(&shared)),
        ),
        SLOW_TICK,
    )
    .expect("the shell reopens over the store");
    shell.sync_tick(now_ms + 1_000).expect("sync_tick answers");

    assert_eq!(server.request_count(), 2, "the second attempt was made");
    let second = server
        .last_request()
        .expect("the second request was captured");
    assert_eq!(
        second.form_field("external_id").as_deref(),
        Some("statsbiker:ride-mapping-b")
    );
    assert_eq!(
        second.form_field("name"),
        None,
        "the opted-out name field is absent from the request"
    );
    assert_eq!(
        second.form_field("description").as_deref(),
        Some("Free ride · 1 s"),
        "the changed mapping applies to the next attempt: the ride notes line"
    );
    assert_eq!(
        second.form_field("sport_type"),
        None,
        "the opted-out sport type field is absent from the request"
    );
    assert_eq!(
        second.form_field("visibility").as_deref(),
        Some("only_me"),
        "privacy stayed on"
    );
    let debug = format!("{second:?}");
    assert!(!debug.contains(DUMMY_TOKEN), "{debug}");
}
