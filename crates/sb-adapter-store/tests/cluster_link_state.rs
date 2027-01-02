//! Proves the cluster link state of the store (CLU-20, CLU-21, SYNC-15,
//! SYNC-16; `docs/planning/cluster-sync-plan.md` §10.3–§10.7): the link record
//! and its displacement, the replicated setting keys, the converged upload
//! state, the seed of the link record of a saved credential, the reconcile
//! query and the owner-only upload queue.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use sb_adapter_store::SqliteStore;
use sb_domain::{ControlMode, RideHeader, RideId, StartModeSource, Watt};
use sb_ports::{
    ApplyOutcome, AthleteValueDirection, ClusterPlatform, ClusterReplicationStorePort,
    ClusterTrustStorePort, EntityKind, Hlc, RepChange, ReplicatedRecord, RetentionPort,
    RideLogPort, SecretPort, SettingsPort, SyncAthleteValuesPort, SyncCredentialsPort,
    SyncDestination, SyncFieldMappingPort, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
    ThisDevice, TrainerGearWattsPort, TrustedPeer,
};

const OWN: &str = "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3";
const PEER: &str = "a41f0b2c3d4e5f60718293a4b5c6d7e8";

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-link-state-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn store(dir: &TempDir, tag: &str) -> SqliteStore {
    let data_dir = dir.0.join(tag);
    std::fs::create_dir_all(&data_dir).unwrap();
    SqliteStore::open_in_data_dir(&data_dir).unwrap()
}

fn seed_identity(store: &mut SqliteStore, device_id: &str, name: &str) {
    store
        .save_self_identity(&ThisDevice {
            id: device_id.to_string(),
            short_id: "8f3c".to_string(),
            name: name.to_string(),
            platform: ClusterPlatform::Laptop,
            transport: sb_ports::ClusterTransportKind::Unknown,
        })
        .unwrap();
    store
        .save_certificate(
            "-----BEGIN CERTIFICATE-----\nAA\n-----END CERTIFICATE-----\n",
            "ab",
        )
        .unwrap();
    store
        .upsert_paired(&TrustedPeer {
            device_id: PEER.to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "cd".repeat(32),
            cert_pem: "-----BEGIN CERTIFICATE-----\nBB\n-----END CERTIFICATE-----\n".to_string(),
            paired_at_ms: 1_798_342_697_000,
        })
        .unwrap();
}

fn install_clock(store: &SqliteStore, now: &Arc<AtomicI64>) {
    let now = Arc::clone(now);
    store.set_replication_clock(Arc::new(move || now.load(Ordering::SeqCst)));
}

fn ride_header(ride: &str) -> RideHeader {
    RideHeader::at_start(
        RideId::new(ride).unwrap(),
        1_700_000_000_000,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride()
}

fn hlc(phys_ms: u64, logical: u32, device: &str) -> Hlc {
    Hlc {
        phys_ms,
        logical,
        device_id: device.to_string(),
    }
}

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

fn link_record(owner: Option<(&str, &str)>, taken_at_ms: i64) -> ReplicatedRecord {
    ReplicatedRecord {
        kind: EntityKind::Link,
        entity_id: "intervals".to_string(),
        hlc: hlc(9_000, 0, PEER),
        payload: link_payload(owner, taken_at_ms),
    }
}

fn setting_record(key: &str, payload: &str, at: u64, device: &str) -> ReplicatedRecord {
    ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: key.to_string(),
        hlc: hlc(at, 0, device),
        payload: payload.as_bytes().to_vec(),
    }
}

fn upload_record(ride_id: &str, payload: &str, at: u64, device: &str) -> ReplicatedRecord {
    ReplicatedRecord {
        kind: EntityKind::Upload,
        entity_id: format!("{ride_id}@intervals"),
        hlc: hlc(at, 0, device),
        payload: payload.as_bytes().to_vec(),
    }
}

#[test]
fn a_foreign_link_record_releases_the_credential_and_the_queue_rows_in_one_transaction() {
    let dir = TempDir::new("displace");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    let now = Arc::new(AtomicI64::new(8_000));
    install_clock(&store, &now);

    // This device connected: credential row, link record naming this device.
    store
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            8_000,
        )
        .unwrap();
    let link = store
        .link_record("intervals")
        .unwrap()
        .expect("the connect wrote the link record");
    assert_eq!(link.owner_device_id.as_deref(), Some(OWN));
    assert_eq!(link.owner_device_name.as_deref(), Some("Laptop"));

    // A ride, its sync state, a queued upload and an audit row exist.
    store.open_ride(&ride_header("ride-a")).unwrap();
    let ride = RideId::new("ride-a".to_string()).unwrap();
    store
        .enqueue(&ride, SyncDestination::Intervals, 8_100, "fnv1a64:aaaa")
        .unwrap();
    assert_eq!(
        store.queue_rows(SyncDestination::Intervals).unwrap().len(),
        1
    );

    // A newer link record names the other device: the credential row and the
    // queue rows go in the same apply, everything else stays.
    let outcome = store
        .apply_remote(&link_record(Some((PEER, "Pixel 8")), 9_000), OWN, 9_100)
        .unwrap();
    assert_eq!(outcome, ApplyOutcome::Applied);
    let link = store.link_record("intervals").unwrap().expect("link row");
    assert_eq!(link.owner_device_id.as_deref(), Some(PEER));
    assert_eq!(link.owner_device_name.as_deref(), Some("Pixel 8"));
    assert!(
        store
            .credential_record(SyncDestination::Intervals)
            .unwrap()
            .is_none(),
        "the displaced credential row is gone"
    );
    assert!(
        store
            .queue_rows(SyncDestination::Intervals)
            .unwrap()
            .is_empty(),
        "the queue rows of the released destination are gone"
    );
    assert!(
        store.read_record(&ride).unwrap().is_some(),
        "every ride stays"
    );
    assert!(
        store
            .ride_state(&ride, SyncDestination::Intervals)
            .unwrap()
            .is_some(),
        "the converged upload state row stays"
    );
    assert_eq!(
        store.audit_read(None).unwrap().entries.len(),
        0,
        "no audit row was written by the displacement"
    );

    // An unowned link record (a disconnect elsewhere) releases the same way.
    let unowned = ReplicatedRecord {
        hlc: hlc(10_000, 0, PEER),
        ..link_record(None, 10_000)
    };
    let outcome = store.apply_remote(&unowned, OWN, 10_100).unwrap();
    assert_eq!(outcome, ApplyOutcome::Applied);
    assert!(
        store
            .link_record("intervals")
            .unwrap()
            .unwrap()
            .owner_device_id
            .is_none()
    );
    // A stale link record is rejected and changes nothing.
    let stale = ReplicatedRecord {
        hlc: hlc(1_000, 0, PEER),
        ..link_record(Some((PEER, "Pixel 8")), 1_000)
    };
    assert_eq!(
        store.apply_remote(&stale, OWN, 11_000).unwrap(),
        ApplyOutcome::RejectedStale
    );
    assert!(
        store
            .link_record("intervals")
            .unwrap()
            .unwrap()
            .owner_device_id
            .is_none(),
        "the stale record did not restore an owner"
    );
}

#[test]
fn the_link_and_the_upload_record_have_no_delete() {
    let dir = TempDir::new("no-delete");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    install_clock(&store, &Arc::new(AtomicI64::new(8_000)));

    for kind in [EntityKind::Link, EntityKind::Upload] {
        let change = RepChange {
            local_seq: 1,
            kind,
            entity_id: "intervals".to_string(),
            hlc: hlc(9_000, 0, PEER),
            op: sb_ports::ChangeOp::Delete,
            reason: None,
        };
        assert_eq!(
            store.apply_remote_delete(&change, OWN, 9_100).unwrap(),
            ApplyOutcome::RejectedStale,
            "{}",
            kind.word()
        );
        let error = store
            .record_local_change(
                kind,
                "intervals",
                &hlc(9_000, 0, OWN),
                sb_ports::ChangeOp::Delete,
            )
            .unwrap_err();
        assert!(error.to_string().contains("has no delete"), "{error}");
    }
}

/// CLU-20/CLU-21 (issue 692): the max-HR pair replicates as two scalar keys,
/// while the settings table CHECK forbids a half-set pair — applying either
/// record keeps the pair consistent and the second record completes it.
#[test]
fn a_remote_max_hr_pair_applies_in_either_order_without_a_half_set_violation() {
    let dir = TempDir::new("max-hr-pair");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    install_clock(&store, &Arc::new(AtomicI64::new(8_000)));
    store.seed_missing_meta(OWN).unwrap();

    // Source first, then bpm.
    assert_eq!(
        store
            .apply_remote(
                &setting_record("max_hr_source", "\"estimated\"", 9_000, PEER),
                OWN,
                9_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store
            .apply_remote(
                &setting_record("max_hr_bpm", "185", 9_000, PEER),
                OWN,
                9_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    let settings = store.load().expect("the settings read");
    assert_eq!(settings.max_hr.map(|max| max.bpm()), Some(185));
    assert_eq!(
        settings.max_hr.map(|max| max.source().word()),
        Some("estimated")
    );

    // bpm first, then source (the local write's order).
    assert_eq!(
        store
            .apply_remote(
                &setting_record("max_hr_bpm", "190", 10_000, PEER),
                OWN,
                10_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store
            .apply_remote(
                &setting_record("max_hr_source", "\"measured\"", 10_000, PEER),
                OWN,
                10_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    let settings = store.load().expect("the settings read");
    assert_eq!(settings.max_hr.map(|max| max.bpm()), Some(190));
    assert_eq!(
        settings.max_hr.map(|max| max.source().word()),
        Some("measured")
    );
}

#[test]
fn the_replicated_configuration_keys_are_last_writer_wins_and_written_raw() {
    let dir = TempDir::new("config");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    install_clock(&store, &Arc::new(AtomicI64::new(8_000)));
    store.seed_missing_meta(OWN).unwrap();

    // The four SYNC-16 switches of one destination.
    let key = "sync_switches.intervals.ride_upload";
    assert_eq!(
        store
            .apply_remote(&setting_record(key, "1", 9_000, PEER), OWN, 9_100)
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert!(
        store
            .sync_switches(SyncDestination::Intervals)
            .unwrap()
            .ride_upload
    );
    assert_eq!(
        store
            .apply_remote(&setting_record(key, "0", 8_000, PEER), OWN, 9_200)
            .unwrap(),
        ApplyOutcome::RejectedStale
    );
    assert!(
        store
            .sync_switches(SyncDestination::Intervals)
            .unwrap()
            .ride_upload,
        "the older value lost"
    );
    assert_eq!(
        store.local_value_of(EntityKind::Setting, key).unwrap(),
        Some("1".to_string()),
        "the value is the canonical JSON text"
    );

    // The SYNC-15 direction and the proposal.
    let direction = "sync_athlete_values.intervals.direction";
    assert_eq!(
        store
            .apply_remote(
                &setting_record(direction, "\"twoWay\"", 9_000, PEER),
                OWN,
                9_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store
            .athlete_value_direction(SyncDestination::Intervals)
            .unwrap(),
        AthleteValueDirection::TwoWay
    );
    let proposal = "sync_athlete_values.intervals.proposal";
    let payload = r#"{"ftpW":310,"source":"intervals","fetchedAtMs":9000,"currentLocalW":290,"remoteUpdatedAtMs":null,"declined":0}"#;
    assert_eq!(
        store
            .apply_remote(&setting_record(proposal, payload, 9_000, PEER), OWN, 9_100)
            .unwrap(),
        ApplyOutcome::Applied
    );
    let stored = store
        .athlete_value_proposal(SyncDestination::Intervals)
        .unwrap()
        .expect("the proposal arrived");
    assert_eq!(stored.value.value(), 310);
    assert!(!stored.declined);
    // A cleared proposal is the `null` payload, not a delete.
    assert_eq!(
        store
            .apply_remote(&setting_record(proposal, "null", 9_500, PEER), OWN, 9_600)
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert!(
        store
            .athlete_value_proposal(SyncDestination::Intervals)
            .unwrap()
            .is_none()
    );

    // A field-mapping flag of a destination with no row yet.
    let field = "sync_field_mapping.strava.name_enabled";
    assert_eq!(
        store
            .apply_remote(&setting_record(field, "0", 9_000, PEER), OWN, 9_100)
            .unwrap(),
        ApplyOutcome::Applied
    );
    let mapping = store.field_mapping(SyncDestination::Strava).unwrap();
    assert!(!mapping.name.enabled);
    assert_eq!(mapping.name.source, "Ride title", "the drawn default stays");

    // The two whole-table keys.
    let priority = r#"[{"metric":"power","deviceId":"dev-a","rank":0}]"#;
    assert_eq!(
        store
            .apply_remote(
                &setting_record("source_priority", priority, 9_000, PEER),
                OWN,
                9_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store
            .load_source_priority()
            .unwrap()
            .order(sb_domain::Metric::Power)
            .len(),
        1
    );
    let gear = r#"[{"deviceId":"dev-a","gear":1,"watts":18,"updatedAtMs":9000}]"#;
    assert_eq!(
        store
            .apply_remote(
                &setting_record("trainer_gear_watts", gear, 9_000, PEER),
                OWN,
                9_100
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    let model = store
        .load_trainer_gear_watts(&sb_domain::DeviceId::new("dev-a"))
        .unwrap();
    assert_eq!(
        model
            .watts(sb_domain::GearLevel::new(1).unwrap())
            .map(sb_domain::Watt::value),
        Some(18)
    );
}

#[test]
fn the_seed_stamps_the_config_keys_and_one_link_record_per_saved_credential() {
    let dir = TempDir::new("seed");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");

    // A credential saved before the cluster identity existed: no clock is
    // installed, so the connect stamped nothing.
    store
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            7_000,
        )
        .unwrap();
    store
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    assert!(store.changes_after(0).unwrap().is_empty());

    let written = store.seed_missing_meta(OWN).unwrap();
    let changes = store.changes_after(0).unwrap();
    assert_eq!(changes.len() as u32, written);
    let kinds: Vec<EntityKind> = changes.iter().map(|change| change.kind).collect();
    assert!(kinds.contains(&EntityKind::Link));

    // Exactly one link record — for the destination with a saved credential.
    let links: Vec<&RepChange> = changes
        .iter()
        .filter(|change| change.kind == EntityKind::Link)
        .collect();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].entity_id, "intervals");
    let link = store.link_record("intervals").unwrap().unwrap();
    assert_eq!(link.owner_device_id.as_deref(), Some(OWN));
    assert_eq!(link.owner_device_name.as_deref(), Some("Laptop"));

    // The switch that has a row seeds its four keys; the mapping keys do not
    // exist because no mapping row exists.
    let keys: Vec<String> = changes
        .iter()
        .filter(|change| change.kind == EntityKind::Setting)
        .map(|change| change.entity_id.clone())
        .collect();
    for switch in [
        "metadata",
        "planned_workouts",
        "template_library",
        "ride_upload",
    ] {
        assert!(
            keys.contains(&format!("sync_switches.intervals.{switch}")),
            "{switch}"
        );
    }
    assert!(!keys.iter().any(|key| key.starts_with("sync_field_mapping")));
    assert!(keys.contains(&"retention_policy".to_string()));
    // A second seed writes nothing.
    assert_eq!(store.seed_missing_meta(OWN).unwrap(), 0);
}

#[test]
fn the_reconcile_names_the_destinations_a_link_record_does_not_give_to_this_device() {
    let dir = TempDir::new("reconcile");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    let now = Arc::new(AtomicI64::new(8_000));
    install_clock(&store, &now);

    // This device owns intervals ...
    store
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            8_000,
        )
        .unwrap();
    assert!(store.links_to_release(OWN).unwrap().is_empty());

    // ... and the link record then moves to the peer (the takeover), while
    // this device still holds its credential row (the crash window).
    let takeover = link_record(Some((PEER, "Pixel 8")), 9_000);
    assert_eq!(
        store.apply_remote(&takeover, PEER, 9_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store.links_to_release(OWN).unwrap(),
        vec!["intervals".to_string()]
    );
    assert_eq!(
        store.links_to_release(PEER).unwrap(),
        Vec::<String>::new(),
        "the owner has nothing to release"
    );

    store.release_link_destination("intervals").unwrap();
    assert!(
        store
            .credential_record(SyncDestination::Intervals)
            .unwrap()
            .is_none()
    );
    assert!(store.links_to_release(OWN).unwrap().is_empty());
    // Idempotent.
    store.release_link_destination("intervals").unwrap();
}

#[test]
fn an_upload_record_converges_the_ride_state_and_a_deleted_ride_tombstones_it() {
    let dir = TempDir::new("upload");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    install_clock(&store, &Arc::new(AtomicI64::new(8_000)));
    store.open_ride(&ride_header("ride-a")).unwrap();
    let ride = RideId::new("ride-a".to_string()).unwrap();

    let payload = r#"{"state":"synced","remoteId":"i123456","uploadedAtEpochMs":9000,"contentHash":"fnv1a64:aaaa"}"#;
    assert_eq!(
        store
            .apply_remote(&upload_record("ride-a", payload, 9_000, PEER), OWN, 9_500)
            .unwrap(),
        ApplyOutcome::Applied
    );
    let state = store
        .ride_state(&ride, SyncDestination::Intervals)
        .unwrap()
        .expect("the converged state row was created");
    assert_eq!(state.state.word(), "synced");
    assert_eq!(state.remote_id.as_deref(), Some("i123456"));
    assert_eq!(state.uploaded_at_epoch_ms, Some(9_000));
    assert_eq!(state.updated_at_ms, 9_500, "the apply sets updated_at_ms");

    // A newer record wins; the local attempt columns stay untouched.
    let newer = r#"{"state":"failed","remoteId":null,"uploadedAtEpochMs":null,"contentHash":null}"#;
    assert_eq!(
        store
            .apply_remote(&upload_record("ride-a", newer, 10_000, PEER), OWN, 10_500)
            .unwrap(),
        ApplyOutcome::Applied
    );
    let state = store
        .ride_state(&ride, SyncDestination::Intervals)
        .unwrap()
        .unwrap();
    assert_eq!(state.state.word(), "failed");
    assert_eq!(state.remote_id, None);
    // An older record is stale.
    assert_eq!(
        store
            .apply_remote(&upload_record("ride-a", payload, 9_000, PEER), OWN, 10_600)
            .unwrap(),
        ApplyOutcome::RejectedStale
    );

    // The ride is deleted: an upload record of it is tombstoned.
    let delete = RepChange {
        local_seq: 1,
        kind: EntityKind::Ride,
        entity_id: "ride-a".to_string(),
        hlc: hlc(11_000, 0, PEER),
        op: sb_ports::ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store.apply_remote_delete(&delete, OWN, 11_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store
            .apply_remote(&upload_record("ride-a", payload, 12_000, PEER), OWN, 12_100)
            .unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
}

#[test]
fn the_owner_queues_a_replicated_ride_and_a_non_owner_queues_nothing() {
    let dir = TempDir::new("owner-queue");
    // A source store writes one ride to replicate from.
    let mut source = store(&dir, "source");
    seed_identity(&mut source, OWN, "Laptop");
    install_clock(&source, &Arc::new(AtomicI64::new(8_000)));
    source.open_ride(&ride_header("ride-a")).unwrap();
    source.finalise(&RideId::new("ride-a").unwrap()).unwrap();
    let payload = source
        .record_for(EntityKind::Ride, "ride-a")
        .unwrap()
        .expect("the ride record")
        .payload;

    // The owner: link record names this device and `ride upload` is on.
    let mut owner = store(&dir, "owner");
    seed_identity(&mut owner, OWN, "Laptop");
    install_clock(&owner, &Arc::new(AtomicI64::new(8_000)));
    owner
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            8_000,
        )
        .unwrap();
    owner
        .set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    let record = ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-a".to_string(),
        hlc: hlc(9_000, 0, PEER),
        payload: payload.clone(),
    };
    assert_eq!(
        owner.apply_remote(&record, OWN, 9_100).unwrap(),
        ApplyOutcome::Applied
    );
    let queue = owner.queue_rows(SyncDestination::Intervals).unwrap();
    assert_eq!(queue.len(), 1, "the owner queues the replicated ride");
    assert_eq!(queue[0].ride_id.as_str(), "ride-a");
    let ride = RideId::new("ride-a".to_string()).unwrap();
    assert_eq!(
        owner
            .ride_state(&ride, SyncDestination::Intervals)
            .unwrap()
            .unwrap()
            .state
            .word(),
        "queued"
    );
    // The owner stamped an `upload` record for it.
    assert!(
        owner
            .changes_after(0)
            .unwrap()
            .iter()
            .any(|change| change.kind == EntityKind::Upload
                && change.entity_id == "ride-a@intervals")
    );

    // The non-owner: same ride, no link record naming it → nothing queued and
    // no upload record stamped.
    let mut peer = store(&dir, "peer");
    seed_identity(&mut peer, OWN, "Phone");
    install_clock(&peer, &Arc::new(AtomicI64::new(8_000)));
    peer.set_sync_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    assert_eq!(
        peer.apply_remote(&record, OWN, 9_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert!(
        peer.queue_rows(SyncDestination::Intervals)
            .unwrap()
            .is_empty(),
        "a non-owner queues nothing"
    );
    assert!(
        !peer
            .changes_after(0)
            .unwrap()
            .iter()
            .any(|change| change.kind == EntityKind::Upload),
        "a non-owner stamps no upload record"
    );
}

#[test]
fn the_tombstone_prune_follows_the_retention_window() {
    let dir = TempDir::new("prune");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");
    install_clock(&store, &Arc::new(AtomicI64::new(8_000)));
    store
        .record_local_change(
            EntityKind::Ride,
            "ride-old",
            &hlc(1_000, 0, OWN),
            sb_ports::ChangeOp::Delete,
        )
        .unwrap();
    store
        .record_local_change(
            EntityKind::Ride,
            "ride-new",
            &hlc(5_000, 0, OWN),
            sb_ports::ChangeOp::Delete,
        )
        .unwrap();

    // keepForever prunes nothing (Q60).
    assert_eq!(store.prune_replication_tombstones(None).unwrap(), 0);
    // A cutoff between the two tombstones drops the older one only.
    assert_eq!(store.prune_replication_tombstones(Some(3_000)).unwrap(), 1);
    let deletes: Vec<String> = store
        .changes_after(0)
        .unwrap()
        .into_iter()
        .filter(|change| change.op == sb_ports::ChangeOp::Delete)
        .map(|change| change.entity_id)
        .collect();
    assert_eq!(deletes, vec!["ride-new".to_string()]);
    // A second prune of the same window removes nothing.
    assert_eq!(store.prune_replication_tombstones(Some(3_000)).unwrap(), 0);
}

#[test]
fn the_secret_reference_is_the_one_statsbiker_sync_reference() {
    assert_eq!(
        sb_ports::credential_reference("intervals"),
        "statsbiker.sync.intervals"
    );
    // The double records its deletions (the takeover test reads them).
    let mut secrets = sb_testkit::InMemorySecrets::new();
    secrets
        .store("statsbiker.sync.intervals", &sb_ports::Secret::new("key"))
        .unwrap();
    secrets.delete("statsbiker.sync.intervals").unwrap();
    assert_eq!(
        secrets.deletions(),
        vec!["statsbiker.sync.intervals".to_string()]
    );
    assert!(secrets.read("statsbiker.sync.intervals").unwrap().is_none());
}

/// The replication clock belongs to the device, not to one connection: a
/// reopened handle (the shell's sync store, the engine's log, the cluster's
/// replication store) stamps with the same clock, and a store that never got
/// a clock stamps nothing on any handle.
#[test]
fn a_reopened_handle_stamps_with_the_same_clock_and_a_clockless_one_stamps_nothing() {
    let dir = TempDir::new("reopen");
    let mut store = store(&dir, "data");
    seed_identity(&mut store, OWN, "Laptop");

    // No clock installed: neither the handle nor a reopened one stamps the
    // credential write (no link record, no meta row).
    let mut plain = store.reopen().expect("reopens");
    plain
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            8_000,
        )
        .unwrap();
    assert_eq!(
        plain.link_record("intervals").unwrap(),
        None,
        "a handle without a clock writes no link record"
    );

    // With the clock installed, a reopened handle stamps the same way.
    let now = Arc::new(AtomicI64::new(8_000));
    install_clock(&store, &now);
    let mut stamped = store.reopen().expect("reopens");
    stamped
        .save_credential_record(
            SyncDestination::Intervals,
            "statsbiker.sync.intervals",
            "7f2a",
            8_500,
        )
        .unwrap();
    let record = stamped
        .link_record("intervals")
        .unwrap()
        .expect("the reopened handle wrote the link record");
    assert_eq!(record.owner_device_id.as_deref(), Some(OWN));
    assert_eq!(record.owner_device_name.as_deref(), Some("Laptop"));
    let meta = stamped
        .record_for(EntityKind::Link, "intervals")
        .unwrap()
        .expect("the reopened handle stamped the meta row");
    assert_eq!(meta.hlc.device_id, OWN);
    assert_eq!(
        meta.hlc.phys_ms, 8_000,
        "the reopened handle's clock ticked"
    );
}
