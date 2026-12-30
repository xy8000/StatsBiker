//! CLU-20/CLU-21 at the shell boundary (`docs/planning/cluster-sync-plan.md`
//! §10.6 points 3 and 4, §10.7, §10.8): the start-up reconcile runs once per
//! start after the device identity exists and before the sync runner's first
//! tick, the pre-cluster credential is seeded as this device's own link record
//! first, and a device that does not hold a destination's link queues nothing
//! and sends no request.
//!
//! The shell is built over a real SQLite store in a temp directory and a
//! shared `InMemorySecrets` (the keystore double with its deletion log); the
//! upload port is `PanickingUpload`, so any request fails the test loudly.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{
    ApplyOutcome, ClockPort, ClusterPlatform, ClusterReplicationStorePort, ClusterTransportKind,
    ClusterTrustStorePort, EntityKind, Hlc, ReplicatedRecord, RideLogPort, Secret, SecretPort,
    SyncCredentialsPort, SyncDestination, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
    ThisDevice,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets, PanickingUpload};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
const DESTINATION: SyncDestination = SyncDestination::Intervals;
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
const DUMMY_KEY: &str = "test-key-not-real";
/// This device's cluster id (`cluster_self`), 32 hex characters.
const OWN: &str = "9c1f0b2c3d4e5f60718293a4b5c6d8f3";
/// The paired peer that takes the link over.
const PEER: &str = "a1b2c3d4e5f60718293a4b5c6d8f3e9f";

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-cluster-link-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A clock the test drives by hand.
struct SteppingClock {
    epoch: AtomicU64,
    mono: AtomicU64,
}

impl SteppingClock {
    fn new(epoch_ms: u64) -> Self {
        Self {
            epoch: AtomicU64::new(epoch_ms),
            mono: AtomicU64::new(0),
        }
    }

    fn advance_ms(&self, ms: u64) {
        self.epoch.fetch_add(ms, Ordering::SeqCst);
        self.mono.fetch_add(ms, Ordering::SeqCst);
    }
}

impl ClockPort for SteppingClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    fn monotonic_millis(&self) -> u64 {
        self.mono.load(Ordering::SeqCst)
    }
}

/// The trainer capabilities of the fake: the session starts a ride on it.
fn controllable() -> sb_ports::Capabilities {
    sb_ports::Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..sb_ports::Capabilities::default()
    }
}

fn this_device(id: &str, name: &str) -> ThisDevice {
    ThisDevice {
        id: id.to_string(),
        short_id: id.chars().rev().take(4).collect(),
        name: name.to_string(),
        platform: ClusterPlatform::Laptop,
        transport: ClusterTransportKind::Unknown,
    }
}

/// One raw connection to the shell's store: the state a previous run left
/// behind is written here before the shell opens.
fn raw(dir: &DataDir) -> SqliteStore {
    SqliteStore::open_in_data_dir(&dir.0).expect("the store opens")
}

/// Build the shell over `dir` with the shared keystore double and a
/// panic-on-call upload port: any request to a destination fails the test.
fn shell_over(
    dir: &DataDir,
    clock: Arc<SteppingClock>,
    secrets: &InMemorySecrets,
    upload: &PanickingUpload,
) -> Shell {
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: raw(dir),
        trainer: Box::new(FakeTrainer::new(controllable()).with_samples(4)),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(secrets.clone()),
    };
    Shell::from_runtime_with_upload(runtime, SLOW_TICK, Box::new(upload.clone()))
        .expect("the shell opens")
}

/// The link payload a `link` record carries (plan §10.3).
fn link_payload(owner: Option<(&str, &str)>, taken_at_ms: i64) -> Vec<u8> {
    match owner {
        Some((id, name)) => serde_json::json!({
            "ownerDeviceId": id,
            "ownerDeviceName": name,
            "takenAtMs": taken_at_ms,
        }),
        None => serde_json::json!({
            "ownerDeviceId": null,
            "ownerDeviceName": null,
            "takenAtMs": taken_at_ms,
        }),
    }
    .to_string()
    .into_bytes()
}

/// A finished ride in the shell's store: the free ride, five minutes long.
fn finish_a_ride(shell: &Shell, clock: &SteppingClock) -> String {
    shell.pair_trainer(50).expect("the fake trainer pairs");
    let running = shell.start_free_ride().expect("the free ride starts");
    let ride_id = running.ride_id.expect("the free ride has an id");
    clock.advance_ms(600_000);
    shell.end_workout().expect("the ride finishes");
    ride_id
}

/// Plan §10.6 point 4, §10.8: a link record that stopped naming this device
/// (the takeover while this device was offline) has its keystore key deleted
/// **at the next start, before the sync runner's first tick** — the start-up
/// reconcile. The credential row and the queue rows are already gone through
/// the displacement transaction; every ride stays.
#[test]
fn a_displaced_link_loses_its_key_row_and_queue_at_the_next_start() {
    let dir = DataDir::new("displaced");
    let clock = Arc::new(SteppingClock::new(EPOCH_MS));
    let mut secrets = InMemorySecrets::new();
    let upload = PanickingUpload::new();

    // The previous run: this device owned the link, had the key and the
    // credential row, and queued a finished ride.
    {
        let mut store = raw(&dir);
        store
            .save_self_identity(&this_device(OWN, "Laptop"))
            .unwrap();
        let clock_handle = Arc::clone(&clock);
        store.set_replication_clock(Arc::new(move || clock_handle.epoch_millis() as i64));
        secrets
            .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
            .unwrap();
        store
            .save_credential_record(
                DESTINATION,
                CREDENTIAL_REFERENCE,
                "real",
                clock.epoch_millis() as i64,
            )
            .expect("the credential row and this device's link record");
        store
            .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
            .unwrap();
    }
    let shell = shell_over(&dir, Arc::clone(&clock), &secrets, &upload);
    let ride_id = finish_a_ride(&shell, &clock);
    let status = shell.sync_status().expect("the status reads");
    assert_eq!(status.queued_count, 1, "the owner queues the ride");
    // The owner's earlier-ride answer queues through the owner's queue loop.
    shell
        .enqueue_earlier_rides("upload")
        .expect("the answer applies on the owner");
    assert!(
        status.destinations[0].link.owned_here,
        "this device holds the link: ownedHere"
    );
    assert!(!status.destinations[0].link.can_connect_here);
    assert_eq!(
        status.destinations[0].link.owner_device_name.as_deref(),
        Some("Laptop")
    );
    shell.shutdown();

    // The takeover happened while this device was offline: the newer link
    // record names the peer, applied at the next contact (the displacement
    // transaction clears the credential row and the queue rows).
    {
        let mut store = raw(&dir);
        let clock_handle = Arc::clone(&clock);
        store.set_replication_clock(Arc::new(move || clock_handle.epoch_millis() as i64));
        let record = ReplicatedRecord {
            kind: EntityKind::Link,
            entity_id: "intervals".to_string(),
            hlc: Hlc {
                phys_ms: clock.epoch_millis() + 5_000,
                logical: 0,
                device_id: PEER.to_string(),
            },
            payload: link_payload(Some((PEER, "Pixel 8")), clock.epoch_millis() as i64),
        };
        let outcome = store
            .apply_remote(&record, OWN, clock.epoch_millis() as i64)
            .expect("the foreign link record applies");
        assert_eq!(outcome, ApplyOutcome::Applied);
        assert!(
            store.credential_record(DESTINATION).unwrap().is_none(),
            "the displacement cleared the credential row"
        );
        assert!(store.queue_rows(DESTINATION).unwrap().is_empty());
        assert!(
            secrets.read(CREDENTIAL_REFERENCE).unwrap().is_some(),
            "the crash window: the key is still in this machine's keystore"
        );
    }

    // The next start: the reconcile deletes the key before the runner's first
    // tick, and releases the credential row and the queue rows again
    // (idempotent).
    let shell = shell_over(&dir, Arc::clone(&clock), &secrets, &upload);
    assert!(
        secrets
            .deletions()
            .iter()
            .any(|reference| reference == CREDENTIAL_REFERENCE),
        "the keystore key was deleted at start: {:?}",
        secrets.deletions()
    );
    assert!(
        secret_absent(&secrets, CREDENTIAL_REFERENCE),
        "no key of the released destination is left in the keystore"
    );
    let status = shell.sync_status().expect("the status reads");
    assert_eq!(
        status.credential.state, "none",
        "no credential record is left"
    );
    assert_eq!(status.queued_count, 0, "the queue rows are gone");
    let link = &status.destinations[0].link;
    assert_eq!(link.owner_device_id.as_deref(), Some(PEER));
    assert_eq!(link.owner_device_name.as_deref(), Some("Pixel 8"));
    assert!(!link.owned_here);
    assert!(
        !link.connected_through_cluster,
        "the peer is not paired here"
    );
    assert!(link.can_connect_here, "Connect on this device is offered");
    // Every ride stays; the sync runner's pass sends nothing.
    let history = shell
        .ride_history(&sb_ipc::HistoryQueryDto {
            range: "all".to_owned(),
            workout_id: None,
            sort: "newest".to_owned(),
        })
        .expect("the history reads");
    assert_eq!(history.rides.len(), 1);
    assert_eq!(history.rides[0].ride_id, ride_id);
    shell.sync_now().expect("the manual run answers");
    assert_eq!(
        upload.call_count(),
        0,
        "a displaced device sends no request"
    );
    let store = raw(&dir);
    assert!(
        store
            .read_record(&sb_domain::RideId::new(ride_id).unwrap())
            .unwrap()
            .is_some(),
        "the ride stays in the store"
    );
    shell.shutdown();
}

fn secret_absent(secrets: &InMemorySecrets, reference: &str) -> bool {
    !secrets.references().iter().any(|held| held == reference)
}

/// Plan §10.4, §10.6 point 4: a credential saved before this slice carries no
/// link record yet. The start-up reconcile seeds it as this device's own link
/// record **first** — the pre-cluster uploader is the first owner — so the
/// upgrade never drops the athlete's key.
#[test]
fn a_pre_cluster_credential_is_seeded_as_the_own_link_and_keeps_its_key() {
    let dir = DataDir::new("upgrade");
    let clock = Arc::new(SteppingClock::new(EPOCH_MS));
    let mut secrets = InMemorySecrets::new();
    let upload = PanickingUpload::new();
    {
        let mut store = raw(&dir);
        // The pre-cluster state: a saved credential and the key, no link
        // record at all (the cluster identity exists since the cluster MVP).
        secrets
            .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
            .unwrap();
        store
            .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "real", 1_797_444_000_000)
            .expect("the credential row");
        store
            .save_self_identity(&this_device(OWN, "Laptop"))
            .unwrap();
        assert!(store.link_record("intervals").unwrap().is_none());
    }
    let shell = shell_over(&dir, Arc::clone(&clock), &secrets, &upload);
    assert!(
        secrets.deletions().is_empty(),
        "the seeded own link keeps the key: {:?}",
        secrets.deletions()
    );
    let status = shell.sync_status().expect("the status reads");
    assert_eq!(
        status.credential.state, "saved",
        "the credential record and the key stay"
    );
    let link = &status.destinations[0].link;
    assert_eq!(link.owner_device_id.as_deref(), Some(OWN));
    assert_eq!(link.owner_device_name.as_deref(), Some("Laptop"));
    assert!(link.owned_here);
    assert!(!link.can_connect_here);
    assert!(!link.connected_through_cluster);
    assert!(
        raw(&dir).link_record("intervals").unwrap().is_some(),
        "the seed wrote this device's own link record"
    );
    shell.shutdown();
}

/// Plan §10.6 point 3, §10.7: a device that does not hold the link queues
/// nothing when a ride finishes, and every request path answers its own
/// no-credential stop with zero requests.
#[test]
fn a_non_owner_queues_nothing_and_sends_no_request() {
    let dir = DataDir::new("non-owner");
    let clock = Arc::new(SteppingClock::new(EPOCH_MS));
    let secrets = InMemorySecrets::new();
    let upload = PanickingUpload::new();
    {
        let mut store = raw(&dir);
        store
            .save_self_identity(&this_device(OWN, "Laptop"))
            .unwrap();
        let clock_handle = Arc::clone(&clock);
        store.set_replication_clock(Arc::new(move || clock_handle.epoch_millis() as i64));
        // The link record names the peer: this device is not the owner.
        let record = ReplicatedRecord {
            kind: EntityKind::Link,
            entity_id: "intervals".to_string(),
            hlc: Hlc {
                phys_ms: clock.epoch_millis() + 1_000,
                logical: 0,
                device_id: PEER.to_string(),
            },
            payload: link_payload(Some((PEER, "Pixel 8")), clock.epoch_millis() as i64),
        };
        store
            .apply_remote(&record, OWN, clock.epoch_millis() as i64)
            .expect("the foreign link record applies");
    }
    let shell = shell_over(&dir, Arc::clone(&clock), &secrets, &upload);
    shell
        .set_sync_switch("rideUpload", true)
        .expect("the switch writes");
    // A ride finished here is queued by nobody: the owner's queue loop takes
    // it when the replicated ride reaches the owner (plan §10.7).
    finish_a_ride(&shell, &clock);
    let status = shell.sync_status().expect("the status reads");
    assert!(
        status.queue.is_empty() && status.queued_count == 0,
        "a non-owner queues nothing: {:?}",
        status.queue
    );
    // Every request path answers its own stop (switch off or no credential)
    // and makes no request.
    shell.sync_now().expect("the manual run answers");
    assert_eq!(upload.call_count(), 0, "no upload attempt");
    let values = shell.sync_athlete_values().expect("the values run answers");
    assert!(!values.outcome.made_a_request(), "{:?}", values.outcome);
    let workouts = shell.import_workouts_now().expect("the import answers");
    assert!(
        workouts.stop.is_some(),
        "the workout import stopped before a request"
    );
    let garmin = shell.import_now().expect("the garmin import answers");
    assert!(
        garmin.stop.is_some(),
        "the garmin import stopped before a request"
    );
    assert_eq!(upload.call_count(), 0, "still no request anywhere");
    // The earlier-ride prompt queues nothing on a non-owner either.
    shell
        .enqueue_earlier_rides("upload")
        .expect("the answer applies");
    assert_eq!(
        shell.sync_status().expect("reads").queued_count,
        0,
        "the owner uploads the earlier rides, not this device"
    );
    shell.shutdown();
}
