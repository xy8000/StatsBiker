//! UI-48 — the shell surface behind the Strava destination row and the Field
//! mapping sheet (SYNC-11, SYNC-12, DSN-07 `DESTINATIONS` + `Field mapping —
//! Strava — phone`):
//!
//! * `sync_status()` carries the destination list — Intervals.icu and Strava,
//!   each with its own state word, upload instant, waiting count and newest
//!   upload identity — and the Strava field mapping with the `3 of 4` count of
//!   the entry row;
//! * `set_field_mapping { destination, field, enabled }` writes one opt-out
//!   through the app use case and answers the stored mapping, so the count
//!   follows the toggle; a restart reads the same record back;
//! * an unknown destination or field word is refused non-retryably and writes
//!   nothing;
//! * a Strava upload records the upload id as the remote id and the ride id,
//!   and that is what the Strava row prints; the Intervals.icu row of the same
//!   status never takes the Strava upload's instant (the audit log is one
//!   table for both destinations).
//!
//! Default build (no trainer adapter): a temp store, the testkit's
//! `FakeTrainer`, `InMemorySecrets` and the loopback `FakeIntervalsServer`.
//! No wall clock (`ManualClock`), no non-loopback socket, no real credential
//! (`test-token-not-real`, §2.3 item 12).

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
    ClockPort, KeystoreAvailability, PortError, RideLogPort, Secret, SecretPort, SyncDestination,
    SyncSwitchKind, SyncSwitchesPort,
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
            "sb-ui-48-destination-list-{tag}-{}-{}",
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
    sb_app::set_credential_for(
        STRAVA,
        &mut secrets,
        &mut store,
        &Secret::new(DUMMY_TOKEN),
        now_ms,
    )
    .expect("the Strava credential saves");
    store
        .set_sync_switch(STRAVA, SyncSwitchKind::RideUpload, true)
        .expect("the Strava switch writes");
    Arc::new(Mutex::new(secrets))
}

#[test]
fn the_destination_list_and_the_field_mapping_come_from_the_stored_records() {
    let server = FakeIntervalsServer::start();
    let dir = DataDir::new("list");
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_with_secrets(
            &dir,
            Arc::clone(&clock),
            server.base_url(),
            SharedSecrets(Arc::new(Mutex::new(InMemorySecrets::new()))),
        ),
        SLOW_TICK,
    )
    .expect("the shell opens over the store");

    // A fresh store: both destinations of the list are present and read their
    // own `notConfigured` word; the mapping is the drawn DSN-07 default —
    // Name on, Description off, Privacy on, Sport type on, three of four.
    let status = shell.sync_status().expect("sync_status answers");
    let words: Vec<&str> = status
        .destinations
        .iter()
        .map(|row| row.destination)
        .collect();
    assert_eq!(words, ["intervals", "strava"]);
    for row in &status.destinations {
        assert_eq!(row.state, "notConfigured");
        assert_eq!(row.queued_count, 0);
        assert!(row.remote_id.is_none());
        assert!(row.ride_id.is_none());
    }
    let mapping = status
        .field_mapping
        .as_ref()
        .expect("the status carries the Strava field mapping");
    assert_eq!(mapping.destination, "strava");
    assert_eq!(mapping.field_count, 4);
    assert_eq!(mapping.enabled_count, 3);
    let fields: Vec<&str> = mapping.fields.iter().map(|field| field.field).collect();
    assert_eq!(fields, ["name", "description", "privacy", "sportType"]);
    let sources: Vec<&str> = mapping
        .fields
        .iter()
        .map(|field| field.source.as_str())
        .collect();
    assert_eq!(sources, ["Ride title", "Ride notes", "Private", "Ride"]);
    let off: Vec<&str> = mapping
        .fields
        .iter()
        .filter(|field| !field.enabled)
        .map(|field| field.field)
        .collect();
    assert_eq!(off, ["description"]);

    // The toggle writes one opt-out and answers the stored mapping: the count
    // follows (4 of 4), the other three keep their value.
    let toggled = shell
        .set_field_mapping("strava", "description", true)
        .expect("set_field_mapping answers");
    assert_eq!(toggled.enabled_count, 4);
    assert_eq!(toggled.field_count, 4);
    assert!(
        toggled.fields.iter().all(|field| field.enabled),
        "all four fields are on after Description was turned on"
    );
    // ... and the next status read prints the new count: the record is the
    // store's, not a value the screen keeps.
    let after = shell.sync_status().expect("sync_status answers");
    assert_eq!(
        after
            .field_mapping
            .as_ref()
            .expect("the status carries the mapping")
            .enabled_count,
        4
    );

    // Turning Privacy off is the second change: the count follows it back.
    let privacy_off = shell
        .set_field_mapping("strava", "privacy", false)
        .expect("set_field_mapping answers");
    assert_eq!(privacy_off.enabled_count, 3);
    let privacy = privacy_off
        .fields
        .iter()
        .find(|field| field.field == "privacy")
        .expect("the privacy row");
    assert!(!privacy.enabled);
    assert_eq!(privacy.source, "Private");

    // An unknown destination or field word is refused non-retryably and
    // changes nothing.
    let bad_field = shell
        .set_field_mapping("strava", "sport", true)
        .expect_err("an unknown field word is refused");
    assert!(!bad_field.retryable);
    let bad_destination = shell
        .set_field_mapping("garmin", "name", true)
        .expect_err("a pull-only destination has no mapping");
    assert!(!bad_destination.retryable);
    let unchanged = shell.sync_status().expect("sync_status answers");
    assert_eq!(
        unchanged
            .field_mapping
            .as_ref()
            .expect("the status carries the mapping")
            .enabled_count,
        3
    );

    let json = serde_json::to_string(&unchanged).expect("the status serialises");
    assert!(!json.contains(DUMMY_TOKEN), "never a key: {json}");
    drop(shell);

    // "Restart": a fresh shell over the same data directory reads the same
    // record back — the mapping is stored, not remembered.
    let reopened = Shell::from_runtime(
        runtime_with_secrets(
            &dir,
            Arc::clone(&clock),
            server.base_url(),
            SharedSecrets(Arc::new(Mutex::new(InMemorySecrets::new()))),
        ),
        SLOW_TICK,
    )
    .expect("the shell reopens over the store");
    let stored = reopened.sync_status().expect("sync_status answers");
    let stored_mapping = stored
        .field_mapping
        .as_ref()
        .expect("the status carries the mapping");
    assert_eq!(stored_mapping.enabled_count, 3);
    let privacy = stored_mapping
        .fields
        .iter()
        .find(|field| field.field == "privacy")
        .expect("the privacy row");
    assert!(!privacy.enabled, "the opt-out survived the restart");
    assert!(
        stored_mapping
            .fields
            .iter()
            .find(|field| field.field == "description")
            .expect("the description row")
            .enabled
    );
    let _ = now_ms;
}

#[test]
fn a_strava_upload_identifies_its_own_row_and_leaves_the_intervals_row_alone() {
    let server = FakeIntervalsServer::start();
    server.script(FakeAnswer::strava_upload_created("2847193642"));
    let dir = DataDir::new("upload");
    let now_ms = i64::try_from(EPOCH_MS).unwrap();
    let ride = seed_stored_finalised_ride(&dir, "ride-8f3c2a1b", EPOCH_MS, 210);
    let shared = configure_strava(&dir, now_ms);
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
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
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
    assert_eq!(server.request_count(), 1, "exactly one Strava request");

    let status = shell.sync_status().expect("sync_status answers");
    let intervals = status
        .destinations
        .iter()
        .find(|row| row.destination == "intervals")
        .expect("the Intervals.icu row");
    let strava = status
        .destinations
        .iter()
        .find(|row| row.destination == "strava")
        .expect("the Strava row");

    // The Strava tile: synced, the upload id as the remote id and the ride it
    // belongs to — DSN-07's `upload 2847193642 · ride 8f3c2a1b`.
    assert_eq!(strava.state, "synced");
    assert_eq!(strava.remote_id.as_deref(), Some("2847193642"));
    assert_eq!(strava.ride_id.as_deref(), Some("ride-8f3c2a1b"));
    assert_eq!(strava.queued_count, 0);
    assert_eq!(
        strava.last_synced_at_epoch_ms,
        Some(clock.epoch_millis() as i64)
    );

    // The Intervals.icu row never takes the Strava upload: it has nothing
    // queued, nothing uploaded and no upload instant of its own.
    assert_eq!(intervals.state, "notConfigured");
    assert_eq!(intervals.queued_count, 0);
    assert!(intervals.remote_id.is_none());
    assert!(intervals.ride_id.is_none());
    assert_eq!(intervals.last_synced_at_epoch_ms, None);

    // The legacy single-destination fields stay the Intervals.icu status.
    assert_eq!(status.destination, "intervals");
    assert_eq!(status.state, "notConfigured");
    assert!(status.queue.is_empty());

    let json = serde_json::to_string(&status).expect("the status serialises");
    assert!(!json.contains(DUMMY_TOKEN), "never a key: {json}");
    let _ = shared;
}
