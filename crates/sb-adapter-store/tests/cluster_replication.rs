//! Proves the SQLite cluster replication store (CLU-20, CLU-21, CLU-22,
//! PLT-06; `docs/planning/cluster-sync-plan.md` §4.2, §4.3, §4.7): migration
//! 36 with its four tables, the seed of existing records with the deterministic
//! origin stamp, the local write-path stamping, the convergence rule on the
//! real database, the tombstone that keeps a ride deleted, the cursor cascade
//! on unpair, the digest and the format-3 round trip.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use sb_adapter_store::{
    CURRENT_SCHEMA_VERSION, FullStoreExport, FullStoreRestore, SqliteStore, TemplateFolder,
};
use sb_domain::{CalendarDate, ControlMode, RideHeader, RideId, StartModeSource, Watt, WorkoutId};
use sb_ports::{
    ApplyOutcome, ChangeOp, ClusterPlatform, ClusterReplicationStorePort, ClusterTrustStorePort,
    DeletionReason, EntityKind, Hlc, PeerCursor, PlannedEntry, PlannedEntryPort, ReplicationState,
    RetentionPort, RideLogPort, SchemaPort, SettingsPatch, SettingsPort, StoreExportPort,
    StoreRestorePort, ThisDevice, TrustedPeer,
};

const OWN: &str = "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c";
const PEER: &str = "a41f0b2c3d4e5f60718293a4b5c6d7e8";

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-replication-{tag}-{}-{}",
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

fn this_device() -> ThisDevice {
    ThisDevice {
        id: OWN.to_string(),
        short_id: "8f3c".to_string(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        transport: sb_ports::ClusterTransportKind::Unknown,
    }
}

fn seed_identity(store: &mut SqliteStore) {
    store.save_self_identity(&this_device()).unwrap();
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

fn hlc(phys: u64, logical: u32, device: &str) -> Hlc {
    Hlc {
        phys_ms: phys,
        logical,
        device_id: device.to_string(),
    }
}

fn temp(directory: &TempDir, tag: &str) -> (SqliteStore, TemplateFolder) {
    let data_dir = directory.0.join(tag);
    std::fs::create_dir_all(&data_dir).unwrap();
    let store = SqliteStore::open_in_data_dir(&data_dir).unwrap();
    let folder = TemplateFolder::open_in_data_dir(&data_dir, &store).unwrap();
    (store, folder)
}

#[test]
fn migration_36_creates_the_four_tables_and_the_cursor_cascades_with_the_peer() {
    let dir = TempDir::new("migration");
    let (mut store, _folder) = temp(&dir, "data");
    assert_eq!(CURRENT_SCHEMA_VERSION, 36);
    assert_eq!(store_version(&store), 36);

    seed_identity(&mut store);
    store
        .save_cursor(&PeerCursor {
            device_id: PEER.to_string(),
            peer_applied_seq: 3,
            peer_acked_local_seq: 2,
            last_converged_at_ms: Some(100),
            state: ReplicationState::Current,
        })
        .unwrap();
    assert_eq!(store.cursors().unwrap().len(), 1);

    // A cursor needs a paired peer: a foreign key to `cluster_peers`.
    let error = store
        .save_cursor(&PeerCursor {
            device_id: "ffffffffffffffffffffffffffffffff".to_string(),
            peer_applied_seq: 0,
            peer_acked_local_seq: 0,
            last_converged_at_ms: None,
            state: ReplicationState::Pending,
        })
        .unwrap_err();
    assert!(error.to_string().contains("FOREIGN KEY"), "{error}");

    // Unpair removes the peer row and, with ON DELETE CASCADE, the cursor:
    // the replication stops immediately (CLU-22).
    store.remove_peer(PEER).unwrap();
    assert!(store.cursors().unwrap().is_empty());
}

fn store_version(store: &SqliteStore) -> u32 {
    store.schema_status().unwrap().version
}

#[test]
fn seed_missing_meta_stamps_existing_records_with_the_deterministic_origin_stamp() {
    let dir = TempDir::new("seed");
    let (mut store, folder) = temp(&dir, "data");
    // Records written BEFORE the cluster identity existed (a store upgraded
    // from migration 35): no clock, no identity → nothing stamped yet.
    store
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(250).unwrap()),
            start_scale_n: None,
            control_mode: None,
            audio_categories: None,
            max_hr: None,
            retention_policy: None,
            athlete_name: None,
        })
        .unwrap();
    store.open_ride(&ride_header("ride-a")).unwrap();
    store
        .add_planned_entry(&PlannedEntry::new(
            WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            CalendarDate::parse("2026-12-28").unwrap(),
        ))
        .unwrap();
    assert!(store.changes_after(0).unwrap().is_empty());

    let written = store.seed_missing_meta(OWN).unwrap();
    // 1 ride + 10 settings columns + 1 planned entry + the folder's templates.
    let template_files = std::fs::read_dir(folder.dir()).unwrap().count() as u32;
    assert_eq!(written, 1 + 10 + 1 + template_files);

    let changes = store.changes_after(0).unwrap();
    assert_eq!(changes.len() as u32, written);
    assert!(changes.iter().all(|change| change.op == ChangeOp::Upsert));
    assert!(changes.iter().all(|change| {
        change.hlc.phys_ms == 0 && change.hlc.logical == 0 && change.hlc.device_id == OWN
    }));
    let seqs: Vec<u64> = changes.iter().map(|change| change.local_seq).collect();
    let mut sorted = seqs.clone();
    sorted.sort_unstable();
    assert_eq!(seqs, sorted, "one ascending local_seq chain");
    assert_eq!(sorted, (1..=u64::from(written)).collect::<Vec<u64>>());

    // Idempotent: the second seed writes nothing.
    assert_eq!(store.seed_missing_meta(OWN).unwrap(), 0);
}

#[test]
fn local_write_paths_stamp_their_records_and_the_pending_count_follows_the_acknowledged_seq() {
    let dir = TempDir::new("stamp");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    let now = Arc::new(AtomicI64::new(1_798_342_697_000));
    install_clock(&store, &now);

    store
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(292).unwrap()),
            start_scale_n: None,
            control_mode: None,
            audio_categories: None,
            max_hr: None,
            retention_policy: None,
            athlete_name: None,
        })
        .unwrap();
    now.fetch_add(1, Ordering::SeqCst);
    store
        .add_planned_entry(&PlannedEntry::new(
            WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            CalendarDate::parse("2026-12-28").unwrap(),
        ))
        .unwrap();
    now.fetch_add(1, Ordering::SeqCst);
    store.open_ride(&ride_header("ride-a")).unwrap();

    let changes = store.changes_after(0).unwrap();
    let marked: Vec<(EntityKind, String)> = changes
        .iter()
        .map(|change| (change.kind, change.entity_id.clone()))
        .collect();
    assert!(marked.contains(&(EntityKind::Setting, "ftp_w".to_string())));
    assert!(marked.contains(&(EntityKind::Setting, "ftp_is_default".to_string())));
    assert!(marked.contains(&(
        EntityKind::Planned,
        "starter-sweet-spot-3x20@2026-12-28".to_string()
    )));
    assert!(marked.contains(&(EntityKind::Ride, "ride-a".to_string())));
    assert!(changes.iter().all(|change| change.hlc.device_id == OWN));
    assert!(
        changes
            .iter()
            .any(|change| change.hlc.phys_ms == 1_798_342_697_000 && change.hlc.logical == 0)
    );

    let last_seq = changes.last().unwrap().local_seq;
    assert_eq!(store.pending_count(0).unwrap(), changes.len() as u32);
    assert_eq!(store.pending_count(last_seq).unwrap(), 0);
    assert_eq!(store.pending_count(last_seq - 1).unwrap(), 1);

    // The delete path stamps the tombstone in the same transaction as the
    // `ride_deletions` row: the ride leaves the chain and its tombstone
    // enters it.
    let before = store.changes_after(0).unwrap().len();
    store
        .delete_ride(
            &RideId::new("ride-a").unwrap(),
            true,
            DeletionReason::Athlete,
            1_798_342_698_000,
        )
        .unwrap();
    let after = store.changes_after(0).unwrap();
    assert_eq!(
        after.len(),
        before,
        "the tombstone replaces the ride meta row"
    );
    let tombstone = after.last().unwrap();
    assert_eq!(tombstone.kind, EntityKind::Ride);
    assert_eq!(tombstone.entity_id, "ride-a");
    assert_eq!(tombstone.op, ChangeOp::Delete);
    assert!(
        after
            .iter()
            .all(|change| !(change.kind == EntityKind::Ride && change.op == ChangeOp::Upsert)),
        "the ride's meta row left the chain with the ride"
    );
    assert_eq!(store.record_for(EntityKind::Ride, "ride-a").unwrap(), None);
}

#[test]
fn a_foreign_setting_wins_by_its_hlc_and_names_the_replaced_own_value() {
    let dir = TempDir::new("lww");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    let now = Arc::new(AtomicI64::new(1_000));
    install_clock(&store, &now);
    store
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(285).unwrap()),
            start_scale_n: None,
            control_mode: None,
            audio_categories: None,
            max_hr: None,
            retention_policy: None,
            athlete_name: None,
        })
        .unwrap();
    assert_eq!(
        store.local_value_of(EntityKind::Setting, "ftp_w").unwrap(),
        Some("285".to_string())
    );

    // A newer foreign value wins.
    let winner = sb_ports::ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: "ftp_w".to_string(),
        hlc: hlc(2_000, 0, PEER),
        payload: b"292".to_vec(),
    };
    assert_eq!(
        store.apply_remote(&winner, OWN, 2_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(store.load().unwrap().ftp_w, Watt::new(292).unwrap());
    // The meta names the foreign writer — the value was not re-stamped.
    let stored = store
        .record_for(EntityKind::Setting, "ftp_w")
        .unwrap()
        .unwrap();
    assert_eq!(stored.hlc, hlc(2_000, 0, PEER));
    // The replaced value was this device's own: it is named.
    let replaced = store.latest_replaced().unwrap().expect("replaced row");
    assert_eq!(replaced.old_value, "285");
    assert_eq!(replaced.new_value, "292");
    assert_eq!(replaced.from_device_id, PEER);
    assert_eq!(replaced.key, "ftp_w");
    assert_eq!(
        store
            .last_replaced(EntityKind::Setting, "ftp_w")
            .unwrap()
            .unwrap(),
        replaced
    );

    // An older foreign value is stale and changes nothing.
    let stale = sb_ports::ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: "ftp_w".to_string(),
        hlc: hlc(1_500, 0, PEER),
        payload: b"300".to_vec(),
    };
    assert_eq!(
        store.apply_remote(&stale, OWN, 2_200).unwrap(),
        ApplyOutcome::RejectedStale
    );
    assert_eq!(store.load().unwrap().ftp_w, Watt::new(292).unwrap());
    assert_eq!(store.latest_replaced().unwrap().unwrap().new_value, "292");
}

#[test]
fn a_foreign_ride_is_written_once_and_its_tombstone_keeps_it_deleted() {
    let dir = TempDir::new("ride");
    let (mut store, _folder) = temp(&dir, "data");
    let (mut other, _other_folder) = temp(&dir, "other");
    seed_identity(&mut other);
    install_clock(&other, &Arc::new(AtomicI64::new(2_000)));
    other.open_ride(&ride_header("ride-b")).unwrap();
    let payload = other
        .record_for(EntityKind::Ride, "ride-b")
        .unwrap()
        .map(|record| record.payload)
        .expect("the other store has the ride");
    let json: serde_json::Value = serde_json::from_slice(&payload).unwrap();
    assert_eq!(json["header"]["ride_id"], "ride-b");

    let record = sb_ports::ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-b".to_string(),
        hlc: hlc(3_000, 0, PEER),
        payload: payload.clone(),
    };
    assert_eq!(
        store.apply_remote(&record, OWN, 3_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert!(
        store
            .read_record(&RideId::new("ride-b").unwrap())
            .unwrap()
            .is_some()
    );
    // The same ride again (another instant, same bytes) is no conflict.
    let mut again = record.clone();
    again.hlc = hlc(3_500, 0, PEER);
    assert_eq!(
        store.apply_remote(&again, OWN, 3_600).unwrap(),
        ApplyOutcome::Applied
    );
    // A different content under the same ride id keeps the local copy.
    let mut other_content = record.clone();
    other_content.hlc = hlc(4_000, 0, PEER);
    other_content.payload = b"{\"header\":{\"ride_id\":\"ride-b\"}}".to_vec();
    assert_eq!(
        store.apply_remote(&other_content, OWN, 4_100).unwrap(),
        ApplyOutcome::KeptLocalConflict
    );

    // The foreign delete removes the local copy through the deletion path
    // and writes the tombstone.
    assert_eq!(
        store
            .apply_remote_delete(
                &sb_ports::RepChange {
                    local_seq: 1,
                    kind: EntityKind::Ride,
                    entity_id: "ride-b".to_string(),
                    hlc: hlc(5_000, 0, PEER),
                    op: ChangeOp::Delete,
                },
                OWN,
                5_100,
            )
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert!(
        store
            .read_record(&RideId::new("ride-b").unwrap())
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .ride_deletion(&RideId::new("ride-b").unwrap())
            .unwrap()
            .is_some()
    );
    // The ride does not come back: a later upsert is rejected as tombstoned.
    let mut resurrect = record.clone();
    resurrect.hlc = hlc(9_000, 0, PEER);
    assert_eq!(
        store.apply_remote(&resurrect, OWN, 9_100).unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
    // The digest counts the tombstone, not the meta row.
    let digest = store.digest(EntityKind::Ride).unwrap();
    assert_eq!(digest.count, 1);
    assert_eq!(digest.newest_hlc.unwrap().phys_ms, 5_000);
}

#[test]
fn a_template_and_a_planned_entry_travel_as_their_payloads() {
    let dir = TempDir::new("template");
    let (mut store, folder) = temp(&dir, "data");
    let (mut other, other_folder) = temp(&dir, "other");
    seed_identity(&mut other);
    install_clock(&other, &Arc::new(AtomicI64::new(6_000)));

    // A template on the sender: the starter file of the folder, stamped by
    // the seed (template files have no database row).
    let starter = other_folder.dir().join("starter-sweet-spot-3x20.json");
    assert!(starter.exists(), "the starter was seeded");
    other.seed_missing_meta(PEER).unwrap();
    let template = other
        .record_for(EntityKind::Template, "starter-sweet-spot-3x20")
        .unwrap()
        .expect("the template record");
    let expected_bytes = std::fs::read(&starter).unwrap();
    assert_eq!(template.payload, expected_bytes);
    assert!(folder.dir().join("starter-sweet-spot-3x20.json").exists());

    // Applying it writes the same file bytes into the receiver's folder.
    let mut record = template.clone();
    record.hlc = hlc(7_000, 0, PEER);
    let written = std::fs::read(folder.dir().join("starter-sweet-spot-3x20.json")).unwrap();
    std::fs::remove_file(folder.dir().join("starter-sweet-spot-3x20.json")).unwrap();
    assert_eq!(
        store.apply_remote(&record, OWN, 7_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        std::fs::read(folder.dir().join("starter-sweet-spot-3x20.json")).unwrap(),
        written
    );

    // A planned entry is the set member `<workout_id>@<planned_on>`: its
    // payload is the two-field JSON object.
    other
        .add_planned_entry(&PlannedEntry::new(
            WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            CalendarDate::parse("2026-12-28").unwrap(),
        ))
        .unwrap();
    let planned = other
        .record_for(EntityKind::Planned, "starter-sweet-spot-3x20@2026-12-28")
        .unwrap()
        .expect("the planned record");
    let json: serde_json::Value = serde_json::from_slice(&planned.payload).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "workoutId": "starter-sweet-spot-3x20",
            "plannedOn": "2026-12-28"
        })
    );
    let mut record = planned.clone();
    record.hlc = hlc(7_200, 0, PEER);
    assert_eq!(
        store.apply_remote(&record, OWN, 7_300).unwrap(),
        ApplyOutcome::Applied
    );
    let entries = store
        .planned_entries_from(&CalendarDate::parse("2026-12-01").unwrap())
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].workout_id.as_str(), "starter-sweet-spot-3x20");
    assert_eq!(entries[0].date.to_string(), "2026-12-28");

    // A foreign delete of the planned entry and of the template removes the
    // local copies and leaves the tombstones.
    for (kind, entity_id) in [
        (EntityKind::Planned, "starter-sweet-spot-3x20@2026-12-28"),
        (EntityKind::Template, "starter-sweet-spot-3x20"),
    ] {
        let change = sb_ports::RepChange {
            local_seq: 1,
            kind,
            entity_id: entity_id.to_string(),
            hlc: hlc(8_000, 0, PEER),
            op: ChangeOp::Delete,
        };
        assert_eq!(
            store.apply_remote_delete(&change, OWN, 8_100).unwrap(),
            ApplyOutcome::Applied
        );
        assert_eq!(store.record_for(kind, entity_id).unwrap(), None);
        assert_eq!(store.digest(kind).unwrap().count, 1);
    }
    assert_eq!(
        store
            .planned_entries_from(&CalendarDate::parse("2026-12-01").unwrap())
            .unwrap()
            .len(),
        0
    );
    assert!(!folder.dir().join("starter-sweet-spot-3x20.json").exists());
}

#[test]
fn the_format_3_document_carries_the_meta_and_tombstones_and_never_the_cursor() {
    let dir = TempDir::new("backup");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    let now = Arc::new(AtomicI64::new(1_000));
    install_clock(&store, &now);
    store.open_ride(&ride_header("ride-a")).unwrap();
    store
        .delete_ride(
            &RideId::new("ride-a").unwrap(),
            true,
            DeletionReason::Athlete,
            1_500,
        )
        .unwrap();
    store
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(320).unwrap()),
            start_scale_n: None,
            control_mode: None,
            audio_categories: None,
            max_hr: None,
            retention_policy: None,
            athlete_name: None,
        })
        .unwrap();
    store
        .save_cursor(&PeerCursor {
            device_id: PEER.to_string(),
            peer_applied_seq: 4,
            peer_acked_local_seq: 2,
            last_converged_at_ms: Some(1_100),
            state: ReplicationState::Current,
        })
        .unwrap();

    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .unwrap();
    let doc: serde_json::Value = serde_json::from_str(&dump).unwrap();
    assert_eq!(doc["format_version"], 3);
    assert!(!dump.contains("cluster_replication_cursors"));
    assert!(!dump.contains("cluster_replication_replaced"));
    let meta = doc["cluster_replication"]["meta"].as_array().unwrap();
    let tombstones = doc["cluster_replication"]["tombstones"].as_array().unwrap();
    assert!(
        meta.iter()
            .any(|row| row["entity_id"] == "ftp_w" && row["entity_kind"] == "setting")
    );
    assert!(
        tombstones
            .iter()
            .any(|row| row["entity_id"] == "ride-a" && row["reason"] == "athlete")
    );

    // Restore into a fresh directory: the meta and tombstone rows are back,
    // the cursor is not (the restored device has no trust list).
    let target = dir.0.join("restored");
    let report = FullStoreRestore::new(&target)
        .restore(&dump)
        .expect("the format-3 document restores");
    assert_eq!(report.format_version, 3);
    let restored = SqliteStore::open_in_data_dir(&target).unwrap();
    let replay = FullStoreExport::new(
        &restored,
        &TemplateFolder::open_in_data_dir(&target, &restored).unwrap(),
    )
    .export_store()
    .unwrap();
    let replayed: serde_json::Value = serde_json::from_str(&replay).unwrap();
    assert_eq!(
        replayed["cluster_replication"], doc["cluster_replication"],
        "the meta and tombstone rows survive the round trip unchanged"
    );
    assert!(restored.cursors().unwrap().is_empty());
}
