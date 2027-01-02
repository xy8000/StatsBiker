//! The two-node link-state scenarios of `docs/planning/cluster-sync-plan.md`
//! §10.9 on loopback (`127.0.0.1:0`, discovery injected): two `ClusterService`
//! nodes over **real** SQLite stores, a shared `InMemorySecrets` per node (the
//! keystore double with its deletion log) and a `FakeUpload` per node (the
//! destination with its request counter).
//!
//! The scenarios need the real store: the displacement of a link record clears
//! the credential row and the queue rows in one transaction with the link row
//! (`sb-adapter-store/tests/cluster_link_state.rs`), the engine deletes the
//! keystore key on apply and the replication chain carries the setting and
//! upload records. `sb-cluster`'s own `tests/two_nodes.rs` drives the engine
//! over the in-memory double; this file drives the whole path.
//!
//! Run with `cargo test -p sb-shell-core --features cluster --test
//! cluster_link_two_nodes` (the `cluster` feature is off in the plain library
//! build, so the file compiles to nothing there).

#![cfg(feature = "cluster")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sb_adapter_store::{CURRENT_SCHEMA_VERSION, SqliteStore};
use sb_cluster::test_support::StepClock;
use sb_cluster::{ClusterConfig, ClusterService};
use sb_domain::{
    AthleteValueDirection, ControlMode, DeviceId, EndedBy, InterventionKind, Metric, Millis,
    RideHeader, RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{
    ApplyOutcome, AthleteValueProposal, AthleteValueSource, ClockPort, ClusterPlatform,
    ClusterReplicationStorePort, ClusterServicePort, ClusterTransportKind, DeletionReason,
    EntityKind, Hlc, LinkRecord, ReplicatedRecord, ReplicationState, RetentionPort, RideLogPort,
    Secret, SecretPort, SettingsPort, SyncAthleteValuesPort, SyncCredentialsPort, SyncDestination,
    SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
};
use sb_testkit::{FakeRideFile, FakeUpload, InMemoryClusterDiscovery, InMemorySecrets};

const INTERVALS: SyncDestination = SyncDestination::Intervals;
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
const DUMMY_KEY: &str = "test-key-not-real";
const RIDE: &str = "ride-1797444000000";

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-two-nodes-{tag}-{}-{}",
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

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One node: its store, its keystore, its upload target and the cluster
/// service over loopback.
struct Node {
    store: SqliteStore,
    secrets: InMemorySecrets,
    upload: FakeUpload,
    discovery: InMemoryClusterDiscovery,
    service: ClusterService,
    clock: Arc<StepClock>,
}

impl Node {
    /// Open the node in `dir` under `name`: the store with this node's clock,
    /// the identity created by `ClusterService::open` (`cluster_self`), and
    /// the replication lane.
    fn open(name: &str, dir: &TempDir, clock: Arc<StepClock>) -> Self {
        let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        Self::with_store(name, store, clock, InMemorySecrets::new())
    }

    /// Open the node over an already prepared store (the pre-cluster state of
    /// scenario 7 was written before the clock existed).
    fn with_store(
        name: &str,
        store: SqliteStore,
        clock: Arc<StepClock>,
        secrets: InMemorySecrets,
    ) -> Self {
        store.set_replication_clock({
            let clock = Arc::clone(&clock);
            Arc::new(move || clock.epoch_millis() as i64)
        });
        // The reopened handles inherit the clock (`SqliteStore::reopen`).
        let replication = store.reopen().expect("a replication connection");
        let discovery = InMemoryClusterDiscovery::new();
        let config = ClusterConfig::new(name, ClusterPlatform::Laptop, CURRENT_SCHEMA_VERSION)
            .with_bind("127.0.0.1", 0)
            .with_transport(ClusterTransportKind::Unknown);
        let service = ClusterService::open(
            config,
            Box::new(store.reopen().expect("a trust connection")),
            Box::new(secrets.clone()),
            Box::new(discovery.clone()),
            Box::new(replication),
            Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        )
        .expect("the cluster service opens on loopback");
        Self {
            store,
            secrets,
            upload: FakeUpload::new(),
            discovery,
            service,
            clock,
        }
    }

    fn device_id(&self) -> String {
        self.service.snapshot().this_device.id
    }

    fn advert(&self) -> sb_ports::PeerAdvert {
        self.service.local_advert()
    }

    fn discover(&self, other: &Node) {
        self.discovery.inject(other.advert());
        other.discovery.inject(self.advert());
    }

    fn replication_state(&self, peer_id: &str) -> Option<ReplicationState> {
        self.service
            .snapshot()
            .replication_of(peer_id)
            .map(|state| state.state)
    }

    /// Save this node's key for `destination`: the credential row and — with
    /// the identity and the clock in place — this device's own link record
    /// (the connect **and** takeover, plan §10.3).
    fn own_destination(&mut self, destination: SyncDestination, now_ms: i64) {
        self.secrets
            .store(&reference(destination), &Secret::new(DUMMY_KEY))
            .expect("the key stores");
        self.store
            .save_credential_record(destination, &reference(destination), "real", now_ms)
            .expect("the credential row and the own link record");
        self.store
            .set_sync_switch(destination, SyncSwitchKind::RideUpload, true)
            .expect("ride upload on");
    }

    fn credential_row(&self, destination: SyncDestination) -> bool {
        self.store
            .credential_record(destination)
            .expect("the credential record reads")
            .is_some()
    }

    fn link_record(&self, destination: SyncDestination) -> Option<LinkRecord> {
        self.store
            .link_record(destination.word())
            .expect("the link record reads")
    }

    fn queue_rows(&self, destination: SyncDestination) -> usize {
        self.store
            .queue_rows(destination)
            .expect("the queue rows read")
            .len()
    }

    fn key_stored(&self, destination: SyncDestination) -> bool {
        self.secrets
            .read(&reference(destination))
            .expect("the keystore reads")
            .is_some()
    }

    fn key_deleted(&self, destination: SyncDestination) -> bool {
        self.secrets
            .deletions()
            .iter()
            .any(|gone| gone == &reference(destination))
    }

    /// Seed one finalised free ride in this node's store and queue it the way
    /// the shell's finish path does: only the device that holds the link
    /// queues (plan §10.7).
    fn seed_ride(&mut self, ride: &str, start_ms: u64) {
        let header = RideHeader::at_start(
            RideId::new(ride).unwrap(),
            start_ms,
            Watt::new(200).unwrap(),
            0,
            ControlMode::Erg,
            StartModeSource::Carried,
        )
        .with_free_ride();
        let id = header.ride_id.clone();
        self.store.open_ride(&header).expect("the ride opens");
        self.store
            .append_intervention(
                &id,
                &RideIntervention::new(
                    Millis::from_millis(start_ms as i64 + 60_000),
                    0,
                    InterventionKind::EndedBy(EndedBy::Athlete),
                ),
            )
            .expect("the ride ends");
        self.store.finalise(&id).expect("the ride finalises");
        let own = self.device_id();
        let owner = sb_app::link_owner_or_refuse(INTERVALS, Some(&own), &self.store, &self.store)
            .expect("the gate reads");
        if owner {
            let mut queue = self.store.reopen().expect("a queue connection");
            sb_app::enqueue_if_enabled(
                INTERVALS,
                &self.store,
                &self.store,
                &mut queue,
                ride,
                start_ms as i64,
            )
            .expect("the finishing ride queues on the owner");
        }
    }

    /// What the shell's `run_sync` does for the Intervals.icu destination: the
    /// link gate first (plan §10.6 point 3), then the credential prelude, then
    /// the due run against this node's upload double.
    fn run_due(&mut self, now_ms: i64) -> sb_app::SyncRunReport {
        let own = self.device_id();
        let owner = sb_app::link_owner_or_refuse(INTERVALS, Some(&own), &self.store, &self.store)
            .expect("the gate reads");
        if !owner {
            return sb_app::SyncRunReport::default();
        }
        let view = sb_app::credential_state_for(INTERVALS, &self.store, &self.secrets)
            .expect("the credential state reads");
        let mut credential = sb_app::RunCredential::new(view.state);
        let files = FakeRideFile::new();
        let mut queue = self.store.reopen().expect("a queue connection");
        let ports = sb_app::SyncRunPorts {
            destination: INTERVALS,
            switches: &self.store,
            field_mapping: &self.store,
            queue: &mut queue,
            secrets: &self.secrets,
            log: &self.store,
            history: &self.store,
            file: &files,
            upload: &self.upload,
        };
        sb_app::run_due(ports, &mut credential, now_ms).expect("the due run answers")
    }

    fn sync_word(&self, ride: &str) -> String {
        let ride = RideId::new(ride).unwrap();
        let state = self
            .store
            .ride_state(&ride, INTERVALS)
            .expect("the state reads")
            .map(|record| record.state);
        let status = sb_app::sync_status(sb_app::SyncStatusPorts {
            switches: &self.store,
            queue: &self.store,
            records: &self.store,
            secrets: &self.secrets,
            log: &self.store,
            links: &self.store,
            trust: &self.store,
        })
        .expect("the status reads");
        sb_app::ride_summary_sync_state_word(&status, state).to_string()
    }

    fn remote_id(&self, ride: &str) -> Option<String> {
        let ride = RideId::new(ride).unwrap();
        self.store
            .ride_state(&ride, INTERVALS)
            .expect("the state reads")
            .and_then(|record| record.remote_id)
    }

    fn state_word(&self, ride: &str) -> Option<&'static str> {
        let ride = RideId::new(ride).unwrap();
        self.store
            .ride_state(&ride, INTERVALS)
            .expect("the state reads")
            .map(|record| record.state.word())
    }
}

fn reference(destination: SyncDestination) -> String {
    sb_ports::credential_reference(destination.word())
}

fn wait_until(timeout_ms: u64, mut check: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        if check() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Pair `host` and `joiner` over loopback and wait until both lanes are
/// `Current`.
fn pair_and_converge(host: &Node, joiner: &Node) {
    host.discover(joiner);
    let state = host.service.start_pairing();
    let code = state.pairing.expect("host shows a code").code;
    let host_id = host.device_id();
    let result = joiner.service.pair_with_code(&host_id, &code);
    assert_eq!(result.paired.len(), 1, "joiner pins the host");
    let joiner_id = joiner.device_id();
    assert!(
        wait_until(6_000, || host.replication_state(&joiner_id)
            == Some(ReplicationState::Current)
            && joiner.replication_state(&host_id)
                == Some(ReplicationState::Current)),
        "both peers converge after pairing"
    );
}

fn disconnect_both(a: &Node, b: &Node) {
    let a_id = a.device_id();
    let b_id = b.device_id();
    a.service.disconnect(&b_id);
    b.service.disconnect(&a_id);
    assert!(wait_until(4_000, || {
        !a.service.snapshot().link_of(&b_id).0 && !b.service.snapshot().link_of(&a_id).0
    }));
}

fn reconnect_and_converge(a: &Node, b: &Node) {
    let a_id = a.device_id();
    let b_id = b.device_id();
    // Both sides hold a manual-disconnect block and both clear it again: a
    // block is honoured in both directions (CLU-01, issue 633).
    a.service.connect(&b_id);
    b.service.connect(&a_id);
    assert!(
        wait_until(8_000, || a.replication_state(&b_id)
            == Some(ReplicationState::Current)
            && b.replication_state(&a_id) == Some(ReplicationState::Current)),
        "both peers converge on return"
    );
}

/// Scenario 1: A owns, A+B pair and sync; the channel goes down; B takes the
/// link over (`set_credential`, the link record names B); the channel returns
/// → A applies the record: the keystore key is deleted before any further
/// request, the credential row and the queue rows are gone, the requests stay
/// at zero and every ride survives.
#[test]
fn a_takeover_while_the_owner_is_offline_deletes_the_key_before_any_request() {
    let clock_a = Arc::new(StepClock::new(1_000_000));
    let clock_b = Arc::new(StepClock::new(1_000_000));
    let dir_a = TempDir::new("takeover-a");
    let dir_b = TempDir::new("takeover-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let mut b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 1_000_000);
    a.seed_ride(RIDE, 1_000_000);
    pair_and_converge(&a, &b);

    // A finished and uploaded the ride while it was the owner.
    let report = a.run_due(1_000_100);
    assert_eq!(report.attempted, 1, "{report:?}");
    assert_eq!(a.upload.call_count(), 1);
    assert!(
        wait_until(6_000, || b.state_word(RIDE) == Some("synced")),
        "the upload record reached B: {:?}",
        b.state_word(RIDE)
    );
    assert_eq!(b.remote_id(RIDE), a.remote_id(RIDE));

    // The channel goes down: B takes the link over while A is offline.
    disconnect_both(&a, &b);
    b.clock.advance(50_000);
    b.own_destination(INTERVALS, 1_050_000);
    assert_eq!(
        b.link_record(INTERVALS).unwrap().owner_device_id.as_deref(),
        Some(b.device_id().as_str())
    );

    // The channel returns: A learns of the takeover only through the link
    // record and releases its key in the same step.
    reconnect_and_converge(&a, &b);
    assert!(
        wait_until(6_000, || a.key_deleted(INTERVALS)),
        "A deleted the key on the applied link record: {:?}",
        a.secrets.deletions()
    );
    assert!(
        !a.key_stored(INTERVALS),
        "the key is gone from the keystore"
    );
    assert!(!a.credential_row(INTERVALS), "the credential row is gone");
    assert_eq!(a.queue_rows(INTERVALS), 0, "the queue rows are gone");
    assert_eq!(
        a.link_record(INTERVALS).unwrap().owner_device_id.as_deref(),
        Some(b.device_id().as_str())
    );
    // The displaced device makes no request and keeps every ride.
    let after = a.run_due(1_100_000);
    assert_eq!(after.attempted, 0);
    assert_eq!(
        a.upload.call_count(),
        1,
        "no further request after the takeover"
    );
    assert!(
        a.store
            .read_record(&RideId::new(RIDE).unwrap())
            .expect("the ride reads")
            .is_some(),
        "the rides on A are intact"
    );
    assert_eq!(a.remote_id(RIDE), a.remote_id(RIDE));
    // B owns the link now and holds the credential record.
    assert!(b.credential_row(INTERVALS));
    assert!(b.key_stored(INTERVALS));
}

/// Scenario 2: a config change on the non-owner (`sync_switches.
/// intervals.ride_upload` off) converges to the owner and is enforced there:
/// the owner makes zero upload attempts for a waiting ride. A later higher HLC
/// wins again.
#[test]
fn a_config_change_on_the_non_owner_converges_to_the_owner_and_is_enforced() {
    let clock_a = Arc::new(StepClock::new(2_000_000));
    let clock_b = Arc::new(StepClock::new(2_000_000));
    let dir_a = TempDir::new("config-a");
    let dir_b = TempDir::new("config-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let mut b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 2_000_000);
    a.seed_ride(RIDE, 2_000_000);
    pair_and_converge(&a, &b);
    // The ride enters A's queue (the owner) and the converged upload record
    // reaches B.
    assert!(
        wait_until(6_000, || b.state_word(RIDE) == Some("queued")),
        "the converged upload state reached B: {:?}",
        b.state_word(RIDE)
    );

    // B (the non-owner) turns `ride upload` off.
    b.clock.advance(10_000);
    b.store
        .set_sync_switch(INTERVALS, SyncSwitchKind::RideUpload, false)
        .expect("B writes the switch");
    assert!(
        wait_until(6_000, || !a
            .store
            .sync_switches(INTERVALS)
            .expect("the switches read")
            .is_on(SyncSwitchKind::RideUpload)),
        "the switch converged to the owner"
    );
    let report = a.run_due(2_100_000);
    assert_eq!(report.stop, Some(sb_app::RunStop::SwitchOff), "{report:?}");
    assert_eq!(
        a.upload.call_count(),
        0,
        "ride upload off on the owner: zero attempts"
    );

    // A later, higher HLC on B turns it on again; the owner uploads once.
    b.clock.advance(10_000);
    b.store
        .set_sync_switch(INTERVALS, SyncSwitchKind::RideUpload, true)
        .expect("B writes the switch again");
    assert!(
        wait_until(6_000, || a
            .store
            .sync_switches(INTERVALS)
            .expect("the switches read")
            .is_on(SyncSwitchKind::RideUpload)),
        "the newer value won on the owner"
    );
    let report = a.run_due(2_200_000);
    assert_eq!(report.attempted, 1, "{report:?}");
    assert_eq!(a.upload.call_count(), 1);
}

/// Scenario 3: a ride recorded on the non-owner replicates to the owner, which
/// queues it **once**, uploads it **once** (`external_id` of the ride) and the
/// upload record replicates back — both stores show `synced` with the same
/// remote id and B holds no queue row.
#[test]
fn a_ride_uploads_once_and_both_nodes_show_the_same_state() {
    let clock_a = Arc::new(StepClock::new(3_000_000));
    let clock_b = Arc::new(StepClock::new(3_000_000));
    let dir_a = TempDir::new("ride-a");
    let dir_b = TempDir::new("ride-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let mut b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 3_000_000);
    pair_and_converge(&a, &b);

    // B records the ride; the non-owner queues nothing locally.
    b.seed_ride(RIDE, 3_000_000);
    assert_eq!(b.queue_rows(INTERVALS), 0, "a non-owner queues nothing");
    let report = b.run_due(3_000_100);
    assert_eq!(report.attempted, 0);
    assert_eq!(b.upload.call_count(), 0);

    // The ride replicates to the owner, which queues it once.
    assert!(
        wait_until(6_000, || a.queue_rows(INTERVALS) == 1),
        "the owner queued the replicated ride: {}",
        a.queue_rows(INTERVALS)
    );
    let report = a.run_due(3_000_500);
    assert_eq!(report.attempted, 1, "{report:?}");
    assert_eq!(report.synced, 1, "{report:?}");
    assert_eq!(a.upload.call_count(), 1, "one upload");
    assert_eq!(
        a.upload.requests()[0].external_id,
        sb_domain::external_id(&RideId::new(RIDE).unwrap()),
        "the stable external_id of the ride (SYNC-01)"
    );
    // The upload record replicates back: both show `synced`, the same remote
    // id, and B holds no queue row.
    assert!(
        wait_until(6_000, || b.state_word(RIDE) == Some("synced")),
        "B reads the converged state: {:?}",
        b.state_word(RIDE)
    );
    assert_eq!(a.state_word(RIDE), Some("synced"));
    assert!(a.remote_id(RIDE).is_some());
    assert_eq!(b.remote_id(RIDE), a.remote_id(RIDE));
    assert_eq!(b.queue_rows(INTERVALS), 0, "B never queues the ride");
    assert_eq!(b.upload.call_count(), 0, "B never uploads");
}

/// Scenario 4: the owner is offline. B records a ride: both read `pending` and
/// nothing uploads anywhere; the owner returns, applies the ride, uploads it
/// once and both read `synced`.
#[test]
fn a_ride_waits_pending_while_the_owner_is_offline_and_uploads_once_on_return() {
    let clock_a = Arc::new(StepClock::new(4_000_000));
    let clock_b = Arc::new(StepClock::new(4_000_000));
    let dir_a = TempDir::new("offline-a");
    let dir_b = TempDir::new("offline-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let mut b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 4_000_000);
    pair_and_converge(&a, &b);
    disconnect_both(&a, &b);

    b.seed_ride(RIDE, 4_000_000);
    let report = b.run_due(4_000_100);
    assert_eq!(report.attempted, 0);
    assert_eq!(b.upload.call_count(), 0, "nothing uploads on the non-owner");
    assert_eq!(b.sync_word(RIDE), "pending", "the ride waits pending on B");

    // The owner comes back: the ride replicates, is queued and uploaded once.
    reconnect_and_converge(&a, &b);
    assert!(
        wait_until(6_000, || a.queue_rows(INTERVALS) == 1),
        "the owner queued the waiting ride"
    );
    let report = a.run_due(4_100_000);
    assert_eq!(report.attempted, 1, "{report:?}");
    assert_eq!(a.upload.call_count(), 1);
    assert!(
        wait_until(6_000, || b.state_word(RIDE) == Some("synced")),
        "both read synced: {:?}",
        b.state_word(RIDE)
    );
    assert_eq!(b.remote_id(RIDE), a.remote_id(RIDE));
}

/// Scenario 5: `local only`, where no destination holds the ride — a link
/// record exists but `ride upload` is off, and the destination without a link
/// record at all.
#[test]
fn a_destination_that_does_not_hold_the_ride_reads_local_only() {
    let clock_a = Arc::new(StepClock::new(5_000_000));
    let clock_b = Arc::new(StepClock::new(5_000_000));
    let dir_a = TempDir::new("local-a");
    let dir_b = TempDir::new("local-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 5_000_000);
    // ride upload is off again: the link exists, nothing is uploaded.
    a.store
        .set_sync_switch(INTERVALS, SyncSwitchKind::RideUpload, false)
        .expect("ride upload off");
    pair_and_converge(&a, &b);
    a.seed_ride(RIDE, 5_000_000);
    let _ = a.run_due(5_000_100);
    assert_eq!(a.upload.call_count(), 0);
    assert_eq!(a.sync_word(RIDE), "localOnly");
    assert_eq!(b.sync_word(RIDE), "localOnly");
    assert_eq!(b.state_word(RIDE), None);
    // No link record for Strava on either node: nothing holds it.
    assert!(a.link_record(SyncDestination::Strava).is_none());
    assert!(b.link_record(SyncDestination::Strava).is_none());
}

/// Scenario 6: a takeover does not upload the ride twice. A uploaded the ride;
/// B takes over while A is offline; A rejoins and drops its key; the
/// converged upload record says `synced`, so the new owner queues and uploads
/// nothing — one remote activity under the same `external_id`.
#[test]
fn a_takeover_does_not_upload_the_ride_twice() {
    let clock_a = Arc::new(StepClock::new(6_000_000));
    let clock_b = Arc::new(StepClock::new(6_000_000));
    let dir_a = TempDir::new("twice-a");
    let dir_b = TempDir::new("twice-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let mut b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 6_000_000);
    a.seed_ride(RIDE, 6_000_000);
    pair_and_converge(&a, &b);
    assert!(
        wait_until(6_000, || a.queue_rows(INTERVALS) == 1),
        "the owner queued its own ride"
    );
    let report = a.run_due(6_000_100);
    assert_eq!(report.synced, 1, "{report:?}");
    assert_eq!(a.upload.call_count(), 1);
    let remote = a.remote_id(RIDE).expect("A recorded the remote id");
    assert!(
        wait_until(6_000, || b.state_word(RIDE) == Some("synced")),
        "the upload record reached B"
    );

    // B takes over while A is offline.
    disconnect_both(&a, &b);
    b.clock.advance(50_000);
    b.own_destination(INTERVALS, 6_050_000);
    b.run_due(6_050_100);
    assert_eq!(
        b.upload.call_count(),
        0,
        "the converged `synced` record keeps the new owner from queuing"
    );
    assert_eq!(b.queue_rows(INTERVALS), 0);
    assert_eq!(b.remote_id(RIDE).as_deref(), Some(remote.as_str()));

    // A rejoins and deletes its key; nothing uploads a second time.
    reconnect_and_converge(&a, &b);
    assert!(wait_until(6_000, || a.key_deleted(INTERVALS)));
    assert_eq!(a.upload.call_count(), 1);
    assert_eq!(b.upload.call_count(), 0);
    assert_eq!(b.remote_id(RIDE).as_deref(), Some(remote.as_str()));
}

/// Scenario 7: both devices held a key before this slice. The seed writes one
/// `link` record per device with the origin HLC `(0, 0, own id)`; the smaller
/// device id wins, and the loser deletes its key and its credential row and
/// uploads nothing.
#[test]
fn two_pre_cluster_keys_leave_the_smaller_device_id_as_the_owner() {
    let clock_a = Arc::new(StepClock::new(7_000_000));
    let clock_b = Arc::new(StepClock::new(7_000_000));
    let dir_a = TempDir::new("precluster-a");
    let dir_b = TempDir::new("precluster-b");
    let prepare = |dir: &TempDir| {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        store
            .save_credential_record(INTERVALS, CREDENTIAL_REFERENCE, "real", 7_000_000)
            .expect("the pre-cluster credential row");
        store
            .set_sync_switch(INTERVALS, SyncSwitchKind::RideUpload, true)
            .expect("ride upload on");
        assert!(
            store.link_record("intervals").unwrap().is_none(),
            "no link record before the seed"
        );
        store
    };
    let mut secrets_a = InMemorySecrets::new();
    let mut secrets_b = InMemorySecrets::new();
    secrets_a
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .unwrap();
    secrets_b
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .unwrap();
    let mut a = Node::with_store("Laptop", prepare(&dir_a), clock_a, secrets_a);
    let mut b = Node::with_store("Pixel 8", prepare(&dir_b), clock_b, secrets_b);
    let a_id = a.device_id();
    let b_id = b.device_id();
    let winner = if a_id < b_id {
        a_id.clone()
    } else {
        b_id.clone()
    };

    pair_and_converge(&a, &b);
    // The loser applies the winner's link record and releases its key.
    let loser_is_a = winner == b_id;
    assert!(
        wait_until(8_000, || if loser_is_a {
            a.key_deleted(INTERVALS)
        } else {
            b.key_deleted(INTERVALS)
        }),
        "the loser deleted its key: {:?} / {:?}",
        a.secrets.deletions(),
        b.secrets.deletions()
    );
    for (node, is_loser) in [(&a, loser_is_a), (&b, !loser_is_a)] {
        if is_loser {
            assert!(!node.credential_row(INTERVALS));
            assert!(!node.key_stored(INTERVALS));
        } else {
            assert!(node.credential_row(INTERVALS));
            assert!(node.key_stored(INTERVALS));
        }
        assert_eq!(
            node.link_record(INTERVALS)
                .expect("a link record")
                .owner_device_id
                .as_deref(),
            Some(winner.as_str()),
            "both link records name the smaller device id"
        );
    }
    // The loser uploads nothing; the winner uploads the ride once and the
    // converged state reaches the other node.
    if loser_is_a {
        b.seed_ride(RIDE, 7_000_100);
        let report = b.run_due(7_000_200);
        assert_eq!(report.attempted, 1, "{report:?}");
        assert_eq!(b.upload.call_count(), 1);
        assert_eq!(a.upload.call_count(), 0);
        assert!(wait_until(6_000, || a.state_word(RIDE) == Some("synced")));
        assert_eq!(a.remote_id(RIDE), b.remote_id(RIDE));
    } else {
        a.seed_ride(RIDE, 7_000_100);
        let report = a.run_due(7_000_200);
        assert_eq!(report.attempted, 1, "{report:?}");
        assert_eq!(a.upload.call_count(), 1);
        assert_eq!(b.upload.call_count(), 0);
        assert!(wait_until(6_000, || b.state_word(RIDE) == Some("synced")));
        assert_eq!(b.remote_id(RIDE), a.remote_id(RIDE));
    }
}

/// Scenario 8: SYNC-15 across two nodes. A destination's proposal replicates
/// to the other node; a decline there converges, so the offering node no
/// longer offers it; a new proposal accepted on the other node writes the
/// replicated FTP scalar on both.
#[test]
fn an_athlete_value_proposal_and_its_decline_converge_across_two_nodes() {
    let clock_a = Arc::new(StepClock::new(8_000_000));
    let clock_b = Arc::new(StepClock::new(8_000_000));
    let dir_a = TempDir::new("values-a");
    let dir_b = TempDir::new("values-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let mut b = Node::open("Pixel 8", &dir_b, clock_b);
    a.own_destination(INTERVALS, 8_000_000);
    pair_and_converge(&a, &b);

    // A (the owner) loaded a proposal from the destination.
    a.clock.advance(1_000);
    a.store
        .set_athlete_value_direction(INTERVALS, AthleteValueDirection::Download)
        .expect("the direction");
    a.store
        .save_athlete_value_proposal(&AthleteValueProposal {
            destination: INTERVALS,
            value: Watt::new(270).unwrap(),
            source: AthleteValueSource::Intervals,
            fetched_at_ms: 8_001_000,
            current_local: Watt::new(250).unwrap(),
            remote_updated_at_ms: Some(8_000_500),
            declined: false,
        })
        .expect("the proposal");
    assert!(
        wait_until(6_000, || b
            .store
            .athlete_value_proposal(INTERVALS)
            .expect("the proposal reads")
            .is_some_and(
                |proposal| !proposal.declined && proposal.value == Watt::new(270).unwrap()
            )),
        "the proposal replicated to B"
    );

    // B declines it: the decline converges back, so A no longer offers it.
    // (A later wall-clock tick: the decline must beat A's proposal record.)
    b.clock.advance(2_000);
    sb_app::decline_athlete_value_proposal(&mut b.store, INTERVALS).expect("B declines");
    assert!(
        wait_until(6_000, || a
            .store
            .athlete_value_proposal(INTERVALS)
            .expect("the proposal reads")
            .is_some_and(|proposal| proposal.declined)),
        "the decline converged to A"
    );
    let state = sb_app::athlete_value_state(&a.store, &a.store, &a.store, INTERVALS)
        .expect("the athlete value state reads");
    assert!(
        state.proposal.is_none(),
        "a declined proposal is not offered"
    );

    // A new proposal on B, accepted there, writes the FTP scalar on both.
    b.clock.advance(1_000);
    b.store
        .save_athlete_value_proposal(&AthleteValueProposal {
            destination: INTERVALS,
            value: Watt::new(265).unwrap(),
            source: AthleteValueSource::Intervals,
            fetched_at_ms: 8_003_000,
            current_local: Watt::new(250).unwrap(),
            remote_updated_at_ms: Some(8_002_500),
            declined: false,
        })
        .expect("the new proposal on B");
    assert!(
        wait_until(6_000, || a
            .store
            .athlete_value_proposal(INTERVALS)
            .expect("the proposal reads")
            .is_some_and(
                |proposal| !proposal.declined && proposal.value == Watt::new(265).unwrap()
            )),
        "the new proposal reached A"
    );
    // Accepting on B writes the replicated ftp_w scalar.
    let mut b_store = b.store.reopen().expect("a write connection");
    sb_app::accept_athlete_value_proposal(&mut b_store, &mut b.store, INTERVALS)
        .expect("B accepts the proposal");
    assert!(
        wait_until(6_000, || a.store.load().expect("the settings read").ftp_w
            == Watt::new(265).unwrap()),
        "the accepted FTP converged to A: {:?}",
        a.store.load().expect("the settings read").ftp_w
    );
    assert_eq!(
        b.store.load().expect("the settings read").ftp_w,
        Watt::new(265).unwrap()
    );
}

/// Issue 784: the phone applies a delete of a ride it never had. The laptop
/// opens a ride, deletes it with the retention reason while it is the only
/// holder, and the phone's first contact carries only the tombstone — the
/// apply must not fail on the `ride_deletions.content_hash` CHECK. The phone
/// stores the tombstone with the `absent` sentinel and the remote reason,
/// the lane ends `Current` (not blocked), and the ride id stays un-reusable.
#[test]
fn a_delete_of_a_ride_the_peer_never_had_applies_and_keeps_the_id_unusable() {
    let clock_a = Arc::new(StepClock::new(10_000_000));
    let clock_b = Arc::new(StepClock::new(10_000_000));
    let dir_a = TempDir::new("delete-unknown-a");
    let dir_b = TempDir::new("delete-unknown-b");
    let mut a = Node::open("LP-XPS 15", &dir_a, clock_a);
    let b = Node::open("Pixel 8", &dir_b, clock_b);
    let ride = RideId::new(RIDE).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        10_000_000,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride();
    a.store.open_ride(&header).expect("the ride opens");
    a.clock.advance(1_000);
    a.store
        .delete_ride(&ride, true, DeletionReason::Retention, 10_001_000)
        .expect("the ride deletes on the laptop");

    pair_and_converge(&a, &b);

    let deletion = b
        .store
        .ride_deletion(&ride)
        .expect("the deletion reads")
        .expect("the phone stored the tombstone");
    assert_eq!(deletion.content_hash, "absent");
    assert_eq!(deletion.reason, DeletionReason::Retention);
    assert!(
        b.store
            .read_record(&ride)
            .expect("the record reads")
            .is_none()
    );
    let tombstone = b
        .store
        .changes_after(0)
        .expect("the chain reads")
        .into_iter()
        .find(|change| change.entity_id == RIDE && change.op == sb_ports::ChangeOp::Delete)
        .expect("the phone's chain carries the tombstone");
    assert_eq!(tombstone.reason, Some(DeletionReason::Retention));
    // A later upsert of the ride id does not bring it back.
    let mut b_store = b.store.reopen().expect("a write connection");
    let resurrect = ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: RIDE.to_string(),
        hlc: Hlc {
            phys_ms: 10_002_000,
            logical: 0,
            device_id: a.device_id(),
        },
        payload: b"{}".to_vec(),
    };
    assert_eq!(
        b_store
            .apply_remote(&resurrect, &b.device_id(), 10_002_100)
            .expect("the upsert answers"),
        ApplyOutcome::RejectedTombstoned
    );
}

/// Issue #801 Card 1: a ride replicates once, at its finalisation. While the
/// ride is still recording (open, sample append, intervention), node A sends
/// no ride record and both digests stay equal; at `finalise` the complete ride
/// travels once and both peers settle `Current`.
#[test]
fn an_unfinished_ride_never_travels_and_the_finalised_one_does() {
    let clock_a = Arc::new(StepClock::new(12_000_000));
    let clock_b = Arc::new(StepClock::new(12_000_000));
    let dir_a = TempDir::new("live-ride-a");
    let dir_b = TempDir::new("live-ride-b");
    let mut a = Node::open("Laptop", &dir_a, clock_a);
    let b = Node::open("Pixel 8", &dir_b, clock_b);
    pair_and_converge(&a, &b);
    let a_id = a.device_id();
    let b_id = b.device_id();

    let ride = RideId::new(RIDE).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        12_000_000,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride();
    a.store.open_ride(&header).expect("the ride opens");
    a.store
        .append(
            &ride,
            &[Sample {
                seq: 1,
                at: Millis::from_millis(1_000),
                source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
                power: Some(Watt::new(210).unwrap()),
                cadence_rpm: Some(90),
                heart_rate_bpm: Some(150),
                speed_kmh: None,
            }],
        )
        .expect("the sample appends");
    a.store
        .append_intervention(
            &ride,
            &RideIntervention::new(Millis::from_millis(1_000), 0, InterventionKind::Pause),
        )
        .expect("the intervention appends");

    // Give the lane time to push if it wanted to: nothing travels.
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        b.store
            .read_record(&ride)
            .expect("the read works")
            .is_none(),
        "an unfinished ride never reaches the peer"
    );
    let a_digest = a.store.digest(EntityKind::Ride).expect("the digest reads");
    let b_digest = b.store.digest(EntityKind::Ride).expect("the digest reads");
    assert_eq!(a_digest.count, 0);
    assert_eq!(a_digest.newest_hlc, b_digest.newest_hlc);
    assert_eq!(a.replication_state(&b_id), Some(ReplicationState::Current));
    assert_eq!(b.replication_state(&a_id), Some(ReplicationState::Current));

    a.store.finalise(&ride).expect("the ride finalises");
    assert!(
        wait_until(6_000, || b
            .store
            .read_record(&ride)
            .expect("the read works")
            .is_some()),
        "the finalised ride reaches the peer"
    );
    let stored = b
        .store
        .read_record(&ride)
        .expect("the read works")
        .expect("the peer stored the ride");
    assert_eq!(stored.samples.len(), 1, "the complete ride arrived once");
    let a_digest = a.store.digest(EntityKind::Ride).expect("the digest reads");
    let b_digest = b.store.digest(EntityKind::Ride).expect("the digest reads");
    assert_eq!(a_digest.count, 1);
    assert_eq!(a_digest.newest_hlc, b_digest.newest_hlc);
    assert!(
        wait_until(6_000, || a.replication_state(&b_id)
            == Some(ReplicationState::Current)
            && b.replication_state(&a_id) == Some(ReplicationState::Current)),
        "both peers settle after the one ride record"
    );
}
