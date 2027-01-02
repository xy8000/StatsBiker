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
use sb_domain::{
    AttemptOutcome, AudioCategories, CalendarDate, ConnectionLogEntry, ControlMode, DeviceId,
    GapCause, InterventionKind, MaxHr, Metric, Millis, RideGap, RideHeader, RideId,
    RideIntervention, RidePlanSnapshot, Sample, SetpointAttempt, SourceId, StartModeSource, Watt,
    WorkoutId, build_plan, starter_templates,
};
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
fn migration_36_creates_the_replication_tables_and_migration_39_drops_the_replaced_one() {
    let dir = TempDir::new("migration");
    let (mut store, _folder) = temp(&dir, "data");
    assert_eq!(CURRENT_SCHEMA_VERSION, 41);
    assert_eq!(store_version(&store), 41);
    // Migration 39 dropped the device-local replaced-value table: a newer
    // scalar applies silently (plan §10.12).
    let raw = raw_connection(&dir, "data");
    let replaced: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'cluster_replication_replaced'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(replaced, 0, "the replaced-value table is gone");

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
    store.finalise(&RideId::new("ride-a").unwrap()).unwrap();
    store
        .add_planned_entry(&PlannedEntry::new(
            WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            CalendarDate::parse("2026-12-28").unwrap(),
        ))
        .unwrap();
    assert!(store.changes_after(0).unwrap().is_empty());

    let written = store.seed_missing_meta(OWN).unwrap();
    // 1 ride + 11 settings columns (the ten documented one plus
    // `retention_policy`) + 1 planned entry + the folder's templates.
    let template_files = std::fs::read_dir(folder.dir()).unwrap().count() as u32;
    assert_eq!(written, 1 + 11 + 1 + template_files);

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
    store.finalise(&RideId::new("ride-a").unwrap()).unwrap();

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
}

#[test]
fn a_foreign_ride_is_written_once_and_its_tombstone_keeps_it_deleted() {
    let dir = TempDir::new("ride");
    let (mut store, _folder) = temp(&dir, "data");
    let (mut other, _other_folder) = temp(&dir, "other");
    seed_identity(&mut other);
    install_clock(&other, &Arc::new(AtomicI64::new(2_000)));
    other.open_ride(&ride_header("ride-b")).unwrap();
    other.finalise(&RideId::new("ride-b").unwrap()).unwrap();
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
                    reason: None,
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

/// Issue 784: a remote ride delete for a ride this device never had applies
/// cleanly (the `ride_deletions.content_hash` CHECK no longer blocks it), the
/// tombstone carries the `absent` sentinel and the remote reason, and the id
/// stays un-reusable; a delete of a ride the device does have keeps the real
/// `fnv1a64:` hash and the remote reason.
#[test]
fn a_remote_delete_of_an_unknown_ride_stores_the_absent_hash_and_the_remote_reason() {
    let dir = TempDir::new("absent-delete");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));

    // The peer deletes a ride this store never had.
    let unknown = sb_ports::RepChange {
        local_seq: 1,
        kind: EntityKind::Ride,
        entity_id: "ride-unknown".to_string(),
        hlc: hlc(6_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: Some(DeletionReason::Retention),
    };
    assert_eq!(
        store.apply_remote_delete(&unknown, OWN, 6_100).unwrap(),
        ApplyOutcome::Applied
    );
    let deletion = store
        .ride_deletion(&RideId::new("ride-unknown").unwrap())
        .unwrap()
        .expect("the tombstone row exists");
    assert_eq!(deletion.content_hash, "absent");
    assert_eq!(deletion.reason, DeletionReason::Retention);
    assert_eq!(deletion.deleted_at_ms, 6_100);
    // The cluster tombstone travels on with the remote reason.
    let changes = store.changes_after(0).unwrap();
    let change = changes
        .iter()
        .find(|change| change.entity_id == "ride-unknown")
        .expect("the delete is in the chain");
    assert_eq!(change.op, ChangeOp::Delete);
    assert_eq!(change.reason, Some(DeletionReason::Retention));
    // A second delete is stale and an upsert never resurrects the id.
    assert_eq!(
        store.apply_remote_delete(&unknown, OWN, 6_200).unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
    let resurrect = sb_ports::ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-unknown".to_string(),
        hlc: hlc(7_000, 0, PEER),
        payload: b"{}".to_vec(),
    };
    assert_eq!(
        store.apply_remote(&resurrect, OWN, 7_100).unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
    // The ride id cannot be re-inserted into the real table either.
    let reuse = raw_connection(&dir, "data").execute(
        "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
         start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
         start_mode_source, free_ride, plan_checksum) \
         VALUES ('ride-unknown', 1, 1, 200, 0, 0, 200, 'coggan-friel-5-zone', NULL, 'erg', 'carried', 1, NULL)",
        [],
    );
    assert!(
        reuse.is_err(),
        "a ride id carrying a tombstone cannot be opened again"
    );

    // A ride this store does have keeps its real hash and the remote reason.
    store.open_ride(&ride_header("ride-known")).unwrap();
    let known_id = RideId::new("ride-known").unwrap();
    let record = store.read_record(&known_id).unwrap().unwrap();
    let expected_hash = sb_domain::content_hash(&record);
    assert!(expected_hash.starts_with("fnv1a64:"));
    let known = sb_ports::RepChange {
        local_seq: 2,
        kind: EntityKind::Ride,
        entity_id: "ride-known".to_string(),
        hlc: hlc(8_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: Some(DeletionReason::Retention),
    };
    assert_eq!(
        store.apply_remote_delete(&known, OWN, 8_100).unwrap(),
        ApplyOutcome::Applied
    );
    let deletion = store.ride_deletion(&known_id).unwrap().unwrap();
    assert_eq!(deletion.content_hash, expected_hash);
    assert_eq!(deletion.reason, DeletionReason::Retention);
    assert!(store.read_record(&known_id).unwrap().is_none());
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
            reason: None,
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
    assert!(
        !dump.contains("cluster_link_state"),
        "the device-local link state never enters the document"
    );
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

fn raw_connection(dir: &TempDir, tag: &str) -> rusqlite::Connection {
    rusqlite::Connection::open(dir.0.join(tag).join("statsbiker.db")).unwrap()
}

#[test]
fn a_vanished_template_file_leaves_a_tombstone_and_a_new_file_gets_the_origin_stamp() {
    let dir = TempDir::new("vanish");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(9_000)));
    let starter = folder.dir().join("starter-sweet-spot-3x20.json");
    assert!(store.seed_missing_meta(OWN).unwrap() > 0);
    assert!(
        store
            .changes_after(0)
            .unwrap()
            .iter()
            .any(|change| change.kind == EntityKind::Template && change.op == ChangeOp::Upsert)
    );
    let counted = store.digest(EntityKind::Template).unwrap().count;

    // The starter file vanishes, a new template file appears beside it.
    std::fs::remove_file(&starter).unwrap();
    std::fs::write(folder.dir().join("own-ramp.json"), b"{\"steps\":[]}").unwrap();
    store.seed_missing_meta(OWN).unwrap();

    let changes = store.changes_after(0).unwrap();
    assert!(
        changes
            .iter()
            .any(|change| change.kind == EntityKind::Template
                && change.entity_id == "starter-sweet-spot-3x20"
                && change.op == ChangeOp::Delete),
        "the vanished file leaves a delete change: {changes:?}"
    );
    assert!(
        changes
            .iter()
            .any(|change| change.kind == EntityKind::Template && change.entity_id == "own-ramp")
    );
    assert_eq!(
        store
            .record_for(EntityKind::Template, "starter-sweet-spot-3x20")
            .unwrap(),
        None
    );
    assert_eq!(
        store.digest(EntityKind::Template).unwrap().count,
        counted + 1,
        "the vanished starter counts as a tombstone, the new file as a record"
    );
    // A second seed does not stamp the tombstones or the new file again.
    let before = store.changes_after(0).unwrap().len();
    store.seed_missing_meta(OWN).unwrap();
    assert_eq!(store.changes_after(0).unwrap().len(), before);
}

#[test]
fn the_change_entry_rejects_an_empty_id_and_the_template_stamp_follows_the_clock() {
    let dir = TempDir::new("stamp");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    // Without a clock the template stamp is a no-op (a store upgraded from
    // migration 35 stamps from the seed instead).
    store
        .stamp_template_change("own-1", ChangeOp::Upsert)
        .unwrap();
    assert!(store.changes_after(0).unwrap().is_empty());
    install_clock(&store, &Arc::new(AtomicI64::new(4_000)));
    store
        .stamp_template_change("own-1", ChangeOp::Upsert)
        .unwrap();
    assert_eq!(store.digest(EntityKind::Template).unwrap().count, 1);
    assert_eq!(
        store.local_value_of(EntityKind::Template, "own-1").unwrap(),
        None,
        "no file behind the stem yet"
    );
    // An empty entity id is refused before anything is written.
    let error = store
        .record_local_change(EntityKind::Ride, "", &hlc(4_000, 0, OWN), ChangeOp::Upsert)
        .unwrap_err();
    assert!(error.to_string().contains("must not be empty"), "{error}");
    let error = store.seed_missing_meta("  ").unwrap_err();
    assert!(
        error.to_string().contains("needs this device's id"),
        "{error}"
    );
}

#[test]
fn a_setting_record_of_each_shape_round_trips_and_bad_ones_are_store_errors() {
    let dir = TempDir::new("shapes");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));
    store.seed_missing_meta(OWN).unwrap();

    for (column, payload) in [
        ("ftp_w", b"300".as_slice()),
        ("ftp_is_default", b"false".as_slice()),
        ("control_mode", b"\"sim\"".as_slice()),
        ("max_hr_bpm", b"null".as_slice()),
    ] {
        let record = sb_ports::ReplicatedRecord {
            kind: EntityKind::Setting,
            entity_id: column.to_string(),
            hlc: hlc(6_000, 0, PEER),
            payload: payload.to_vec(),
        };
        assert_eq!(
            store.apply_remote(&record, OWN, 6_100).unwrap(),
            ApplyOutcome::Applied,
            "{column}"
        );
    }
    let settings = store.load().unwrap();
    assert_eq!(settings.ftp_w, Watt::new(300).unwrap());
    assert!(!settings.ftp_is_default);
    assert_eq!(settings.control_mode, ControlMode::Sim);
    assert_eq!(
        store
            .local_value_of(EntityKind::Setting, "max_hr_bpm")
            .unwrap(),
        None
    );

    // Reading back gives the JSON shape of the stored column.
    assert_eq!(
        store
            .record_for(EntityKind::Setting, "ftp_w")
            .unwrap()
            .unwrap()
            .payload,
        b"300".to_vec()
    );
    assert_eq!(
        store
            .record_for(EntityKind::Setting, "control_mode")
            .unwrap()
            .unwrap()
            .payload,
        b"\"sim\"".to_vec()
    );
    assert_eq!(
        store
            .record_for(EntityKind::Setting, "max_hr_bpm")
            .unwrap()
            .unwrap()
            .payload,
        b"null".to_vec()
    );
    assert_eq!(
        store
            .local_value_of(EntityKind::Setting, "ftp_is_default")
            .unwrap(),
        Some("0".to_string())
    );

    // An unknown key and a payload of the wrong shape are store errors. A
    // device-local column like `remembered_devices` is not a replicated key
    // (plan §10.1 decision 7).
    let unknown = sb_ports::ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: "remembered_devices".to_string(),
        hlc: hlc(7_000, 0, PEER),
        payload: b"\"[]\"".to_vec(),
    };
    assert!(
        store
            .apply_remote(&unknown, OWN, 7_100)
            .unwrap_err()
            .to_string()
            .contains("invalid setting key")
    );
    let wrong_shape = sb_ports::ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: "ftp_w".to_string(),
        hlc: hlc(7_000, 0, PEER),
        payload: b"{\"a\":1}".to_vec(),
    };
    assert!(
        store
            .apply_remote(&wrong_shape, OWN, 7_100)
            .unwrap_err()
            .to_string()
            .contains("invalid settings value")
    );
    assert_eq!(store.load().unwrap().ftp_w, Watt::new(300).unwrap());
}

#[test]
fn a_newer_foreign_template_over_an_own_file_applies_raw() {
    let dir = TempDir::new("replace");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));
    store.seed_missing_meta(OWN).unwrap();
    let stem = "starter-sweet-spot-3x20";
    let path = folder.dir().join(format!("{stem}.json"));
    let before = std::fs::read_to_string(&path).unwrap();
    let new_bytes = b"{\"steps\":[{\"watts\":250}]}".to_vec();
    let record = sb_ports::ReplicatedRecord {
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(6_000, 0, PEER),
        payload: new_bytes.clone(),
    };
    assert_eq!(
        store.apply_remote(&record, OWN, 6_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(std::fs::read(&path).unwrap(), new_bytes);
    assert_ne!(before, String::from_utf8_lossy(&new_bytes));
    // A stale record leaves the file alone.
    let stale = sb_ports::ReplicatedRecord {
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(5_500, 0, PEER),
        payload: b"{\"steps\":[]}".to_vec(),
    };
    assert_eq!(
        store.apply_remote(&stale, OWN, 6_200).unwrap(),
        ApplyOutcome::RejectedStale
    );
    assert_eq!(std::fs::read(&path).unwrap(), new_bytes);
}

#[test]
fn a_delete_of_a_setting_is_refused_and_a_stale_template_delete_keeps_the_file() {
    let dir = TempDir::new("delete-edge");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));
    store.seed_missing_meta(OWN).unwrap();
    let stem = "starter-sweet-spot-3x20";
    let path = folder.dir().join(format!("{stem}.json"));

    // Settings are never deleted: the delete is refused, the value stays.
    let setting_delete = sb_ports::RepChange {
        local_seq: 1,
        kind: EntityKind::Setting,
        entity_id: "ftp_w".to_string(),
        hlc: hlc(9_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store
            .apply_remote_delete(&setting_delete, OWN, 9_100)
            .unwrap(),
        ApplyOutcome::RejectedStale
    );
    assert_eq!(
        store.local_value_of(EntityKind::Setting, "ftp_w").unwrap(),
        Some("200".to_string())
    );

    // A planned id without the `<workout>@<date>` shape is a store error.
    let bad_planned = sb_ports::RepChange {
        local_seq: 2,
        kind: EntityKind::Planned,
        entity_id: "no-separator".to_string(),
        hlc: hlc(9_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert!(
        store
            .apply_remote_delete(&bad_planned, OWN, 9_100)
            .unwrap_err()
            .to_string()
            .contains("invalid planned entity id")
    );

    // A template that first gets a foreign newer record only goes away on a
    // delete that is newer still.
    let record = sb_ports::ReplicatedRecord {
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(6_000, 0, PEER),
        payload: b"{\"steps\":[{\"watts\":250}]}".to_vec(),
    };
    assert_eq!(
        store.apply_remote(&record, OWN, 6_100).unwrap(),
        ApplyOutcome::Applied
    );
    let stale_delete = sb_ports::RepChange {
        local_seq: 3,
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(5_500, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store
            .apply_remote_delete(&stale_delete, OWN, 6_200)
            .unwrap(),
        ApplyOutcome::RejectedStale
    );
    assert!(path.exists());
    let fresh_delete = sb_ports::RepChange {
        local_seq: 4,
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(7_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store
            .apply_remote_delete(&fresh_delete, OWN, 7_100)
            .unwrap(),
        ApplyOutcome::Applied
    );
    assert!(!path.exists());
    assert_eq!(store.record_for(EntityKind::Template, stem).unwrap(), None);
    // Deleting again is refused by the tombstone.
    let again = sb_ports::RepChange {
        local_seq: 5,
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(7_500, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store.apply_remote_delete(&again, OWN, 7_600).unwrap(),
        ApplyOutcome::RejectedTombstoned
    );
}

#[test]
fn a_missing_record_is_none_and_out_of_range_meta_and_cursor_rows_fail_loudly() {
    let dir = TempDir::new("corrupt");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));
    assert_eq!(
        store.record_for(EntityKind::Ride, "no-such-ride").unwrap(),
        None
    );
    assert_eq!(
        store
            .record_for(EntityKind::Planned, "starter@2026-12-28")
            .unwrap(),
        None
    );
    assert_eq!(
        store
            .local_value_of(EntityKind::Template, "no-such-template")
            .unwrap(),
        None
    );
    store.seed_missing_meta(OWN).unwrap();
    store
        .save_cursor(&PeerCursor {
            device_id: PEER.to_string(),
            peer_applied_seq: 3,
            peer_acked_local_seq: 4,
            last_converged_at_ms: Some(5_000),
            state: ReplicationState::Current,
        })
        .unwrap();

    // A meta row whose HLC counter is out of the u32 range.
    raw_connection(&dir, "data")
        .execute(
            "UPDATE cluster_replication_meta SET hlc_logical = 5000000000 \
             WHERE entity_kind = 'setting' AND entity_id = 'ftp_w'",
            [],
        )
        .unwrap();
    assert!(
        store
            .changes_after(0)
            .unwrap_err()
            .to_string()
            .contains("invalid hlc_logical")
    );

    // The same two shapes in a tombstone row.
    let stem = "starter-sweet-spot-3x20";
    let delete = sb_ports::RepChange {
        local_seq: 9,
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(6_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store.apply_remote_delete(&delete, OWN, 6_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert!(!folder.dir().join(format!("{stem}.json")).exists());
    raw_connection(&dir, "data")
        .execute(
            "UPDATE cluster_replication_tombstones SET hlc_logical = 5000000000 \
             WHERE entity_kind = 'template'",
            [],
        )
        .unwrap();
    assert!(
        store
            .changes_after(0)
            .unwrap_err()
            .to_string()
            .contains("invalid hlc_logical")
    );
}

#[test]
fn a_corrupt_planned_payload_and_a_missing_settings_row_are_store_errors() {
    let dir = TempDir::new("payload");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));
    store.seed_missing_meta(OWN).unwrap();

    for (payload, needle) in [
        (b"not json".as_slice(), "invalid planned payload"),
        (b"{}".as_slice(), "workoutId missing"),
        (b"{\"workoutId\":\"w-1\"}".as_slice(), "plannedOn missing"),
    ] {
        let record = sb_ports::ReplicatedRecord {
            kind: EntityKind::Planned,
            entity_id: "w-1@2026-12-28".to_string(),
            hlc: hlc(6_000, 0, PEER),
            payload: payload.to_vec(),
        };
        let error = store.apply_remote(&record, OWN, 6_100).unwrap_err();
        assert!(error.to_string().contains(needle), "{error}");
    }

    // A setting record without the settings row cannot be written.
    raw_connection(&dir, "data")
        .execute("DELETE FROM settings", [])
        .unwrap();
    let record = sb_ports::ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: "ftp_w".to_string(),
        hlc: hlc(6_000, 0, PEER),
        payload: b"292".to_vec(),
    };
    assert!(
        store
            .apply_remote(&record, OWN, 6_100)
            .unwrap_err()
            .to_string()
            .contains("settings row is missing")
    );
    assert!(
        store
            .record_for(EntityKind::Setting, "ftp_w")
            .unwrap()
            .is_none()
    );
}

#[test]
fn every_settings_column_and_the_full_ride_write_path_are_stamped_and_a_restart_ticks_above() {
    let dir = TempDir::new("paths");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    let now = Arc::new(AtomicI64::new(20_000));
    install_clock(&store, &now);

    // Every settings column is its own LWW key; the retention policy stays
    // device-local and is never stamped.
    store
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(250).unwrap()),
            start_scale_n: Some(10),
            control_mode: Some(ControlMode::Sim),
            audio_categories: Some(AudioCategories {
                countdown: false,
                workout_end: true,
                notice: false,
            }),
            max_hr: Some(MaxHr::measured(185).unwrap()),
            retention_policy: None,
            athlete_name: Some("Ada".to_string()),
        })
        .unwrap();
    let stamped: Vec<String> = store
        .changes_after(0)
        .unwrap()
        .into_iter()
        .filter(|change| change.kind == EntityKind::Setting)
        .map(|change| change.entity_id)
        .collect();
    for column in [
        "ftp_w",
        "ftp_is_default",
        "start_scale_n",
        "control_mode",
        "audio_countdown",
        "audio_workout_end",
        "audio_notice",
        "max_hr_bpm",
        "max_hr_source",
        "athlete_name",
    ] {
        assert!(
            stamped.iter().any(|known| known == column),
            "stamped {column}: {stamped:?}"
        );
    }
    assert!(
        !stamped.iter().any(|known| known == "retention_policy"),
        "the retention policy stays local"
    );

    // The full ride write path stamps the ride once, at its finalisation.
    now.fetch_add(1, Ordering::SeqCst);
    let ride = RideId::new("ride-full").unwrap();
    store.open_ride(&ride_header("ride-full")).unwrap();
    store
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
        .unwrap();
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(Millis::ZERO, 0, InterventionKind::Pause),
        )
        .unwrap();
    store
        .append_gap(
            &ride,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(1_000),
                Millis::from_millis(5_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .unwrap();
    store
        .append_connection_entry(
            &ride,
            &ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
                at: Millis::from_millis(1_000),
                target: Watt::new(200).unwrap(),
                write: 1,
                outcome: AttemptOutcome::Refused {
                    code: Some(4),
                    permanent: true,
                },
            }),
        )
        .unwrap();
    store.finalise(&ride).unwrap();
    let ride_record = store
        .record_for(EntityKind::Ride, "ride-full")
        .unwrap()
        .expect("the ride travels after its write path");
    assert_eq!(ride_record.hlc.device_id, OWN);

    // A planned ride stamps too (the plan snapshot in its own path).
    let templates = starter_templates();
    let plan = build_plan(&templates[0], None).expect("a starter plan builds");
    let planned = RideHeader::at_start(
        RideId::new("ride-planned").unwrap(),
        1_700_000_000_000,
        Watt::new(200).unwrap(),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(plan.checksum());
    store
        .open_planned_ride(&planned, &RidePlanSnapshot::from_plan(&plan))
        .unwrap();
    assert_eq!(
        store.record_for(EntityKind::Ride, "ride-planned").unwrap(),
        None,
        "the planned ride travels only after its finalisation"
    );
    store
        .finalise(&RideId::new("ride-planned").unwrap())
        .unwrap();
    assert!(
        store
            .record_for(EntityKind::Ride, "ride-planned")
            .unwrap()
            .is_some()
    );

    // A restart reads the HLC floor from its own rows: the next stamp beats
    // the persisted one even with the same wall clock.
    let before = store
        .record_for(EntityKind::Setting, "ftp_w")
        .unwrap()
        .unwrap()
        .hlc;
    drop(store);
    let mut reopened = SqliteStore::open_in_data_dir(dir.0.join("data")).unwrap();
    install_clock(&reopened, &Arc::new(AtomicI64::new(20_001)));
    reopened
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(260).unwrap()),
            start_scale_n: None,
            control_mode: None,
            audio_categories: None,
            max_hr: None,
            retention_policy: None,
            athlete_name: None,
        })
        .unwrap();
    let after = reopened
        .record_for(EntityKind::Setting, "ftp_w")
        .unwrap()
        .unwrap()
        .hlc;
    assert!(
        after.beats(&before),
        "the restarted store ticks above the persisted HLC: {after:?} vs {before:?}"
    );
    assert_eq!(after.device_id, OWN);

    // Without a cluster identity the clock stamps nothing: the record travels
    // from the seed on the first contact instead.
    let orphan_dir = TempDir::new("no-identity");
    let (mut orphan, _other) = temp(&orphan_dir, "data");
    install_clock(&orphan, &Arc::new(AtomicI64::new(30_000)));
    orphan
        .save(&SettingsPatch {
            ftp_w: Some(Watt::new(270).unwrap()),
            start_scale_n: None,
            control_mode: None,
            audio_categories: None,
            max_hr: None,
            retention_policy: None,
            athlete_name: None,
        })
        .unwrap();
    assert!(orphan.changes_after(0).unwrap().is_empty());
    orphan.seed_missing_meta(OWN).unwrap();
    assert!(!orphan.changes_after(0).unwrap().is_empty());
}

#[test]
fn a_store_without_a_data_dir_and_odd_names_answer_none_or_a_loud_error() {
    // `SqliteStore::open` on a bare file: no data dir, so no template folder.
    let dir = TempDir::new("no-data-dir");
    let path = dir.0.join("bare.db");
    let mut store = SqliteStore::open(&path).unwrap();
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(7_000)));

    // The seed stamps the ten settings and any ride, but reads no templates.
    assert!(store.seed_missing_meta(OWN).unwrap() >= 10);
    assert_eq!(store.digest(EntityKind::Ride).unwrap().count, 0);
    assert_eq!(store.digest(EntityKind::Ride).unwrap().newest_hlc, None);

    // A template row without a folder reads as absent (never an error) and a
    // foreign template record cannot be written to it.
    let stamp = hlc(7_100, 0, OWN);
    let seq = store
        .record_local_change(EntityKind::Template, "own-1", &stamp, ChangeOp::Upsert)
        .unwrap();
    assert!(seq >= 10);
    assert_eq!(
        store.record_for(EntityKind::Template, "own-1").unwrap(),
        None
    );
    assert_eq!(
        store.local_value_of(EntityKind::Template, "own-1").unwrap(),
        None
    );
    // A foreign template record writes its file beside the bare database and
    // leaves a meta row that reads the file back.
    let record = sb_ports::ReplicatedRecord {
        kind: EntityKind::Template,
        entity_id: "own-1".to_string(),
        hlc: hlc(8_000, 0, PEER),
        payload: b"{\"steps\":[]}".to_vec(),
    };
    assert_eq!(
        store.apply_remote(&record, OWN, 8_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        store
            .record_for(EntityKind::Template, "own-1")
            .unwrap()
            .unwrap()
            .payload,
        b"{\"steps\":[]}".to_vec()
    );

    // A planned id that is not `<workout>@<date>` is not a record.
    store
        .record_local_change(EntityKind::Planned, "w-1@", &stamp, ChangeOp::Upsert)
        .unwrap();
    store
        .record_local_change(EntityKind::Planned, "@2026-12-28", &stamp, ChangeOp::Upsert)
        .unwrap();
    assert_eq!(store.record_for(EntityKind::Planned, "w-1@").unwrap(), None);
    assert_eq!(
        store
            .record_for(EntityKind::Planned, "@2026-12-28")
            .unwrap(),
        None
    );

    // A planned entry that is present reads as its two-field JSON text.
    store
        .add_planned_entry(&PlannedEntry::new(
            WorkoutId::new("starter-sweet-spot-3x20").unwrap(),
            CalendarDate::parse("2026-12-28").unwrap(),
        ))
        .unwrap();
    assert_eq!(
        store
            .local_value_of(EntityKind::Planned, "starter-sweet-spot-3x20@2026-12-28")
            .unwrap(),
        Some(
            "{\"plannedOn\":\"2026-12-28\",\"workoutId\":\"starter-sweet-spot-3x20\"}".to_string()
        )
    );

    // A setting payload that is not JSON at all is a store error.
    let bad = sb_ports::ReplicatedRecord {
        kind: EntityKind::Setting,
        entity_id: "ftp_w".to_string(),
        hlc: hlc(9_000, 0, PEER),
        payload: b"{nope".to_vec(),
    };
    assert!(
        store
            .apply_remote(&bad, OWN, 9_100)
            .unwrap_err()
            .to_string()
            .contains("invalid setting payload")
    );
}

#[test]
fn a_template_file_that_is_back_after_its_tombstone_is_stamped_above_the_tombstone() {
    let dir = TempDir::new("recreate");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(11_000)));
    store.seed_missing_meta(OWN).unwrap();
    let stem = "starter-sweet-spot-3x20";
    let path = folder.dir().join(format!("{stem}.json"));
    let bytes = std::fs::read(&path).unwrap();

    // A foreign delete removes the file and leaves the tombstone.
    let delete = sb_ports::RepChange {
        local_seq: 50,
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(12_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    assert_eq!(
        store.apply_remote_delete(&delete, OWN, 12_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert!(!path.exists());

    // The same file is put back into the library: the seed stamps a record
    // that sits one tick above the tombstone.
    std::fs::write(&path, &bytes).unwrap();
    assert!(store.seed_missing_meta(OWN).unwrap() >= 1);
    let record = store
        .record_for(EntityKind::Template, stem)
        .unwrap()
        .expect("the re-created file travels");
    assert_eq!(record.hlc.phys_ms, 12_000);
    assert_eq!(record.hlc.logical, 1);
    assert_eq!(record.hlc.device_id, OWN);
    // A store that had the old tombstone would take the re-created file.
    let other_dir = TempDir::new("recreate-other");
    let (mut other, other_folder) = temp(&other_dir, "data");
    seed_identity(&mut other);
    install_clock(&other, &Arc::new(AtomicI64::new(11_000)));
    other.seed_missing_meta(OWN).unwrap();
    let other_path = other_folder.dir().join(format!("{stem}.json"));
    std::fs::remove_file(&other_path).unwrap();
    assert_eq!(
        other.apply_remote_delete(&delete, OWN, 12_100).unwrap(),
        ApplyOutcome::Applied
    );
    assert_eq!(
        other.apply_remote(&record, OWN, 12_200).unwrap(),
        ApplyOutcome::Applied,
        "delete-then-recreate is a real user action"
    );
    assert_eq!(std::fs::read(&other_path).unwrap(), bytes);
    // A second seed does not stamp it again.
    let changes = store.changes_after(0).unwrap().len();
    store.seed_missing_meta(OWN).unwrap();
    assert_eq!(store.changes_after(0).unwrap().len(), changes);
}

#[test]
fn a_foreign_ride_payload_of_another_ride_or_no_json_is_a_store_error() {
    let dir = TempDir::new("ride-payload");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(13_000)));
    store.open_ride(&ride_header("ride-a")).unwrap();
    assert_eq!(
        store.record_for(EntityKind::Ride, "ride-a").unwrap(),
        None,
        "an unfinished ride never travels"
    );
    store.finalise(&RideId::new("ride-a").unwrap()).unwrap();
    let good = store
        .record_for(EntityKind::Ride, "ride-a")
        .unwrap()
        .expect("the local ride payload");

    // No JSON at all.
    let garbage = sb_ports::ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-b".to_string(),
        hlc: hlc(14_000, 0, PEER),
        payload: b"{not json".to_vec(),
    };
    assert!(
        store
            .apply_remote(&garbage, OWN, 14_100)
            .unwrap_err()
            .to_string()
            .contains("does not parse")
    );

    // The payload of another ride under a new ride id.
    let other = sb_ports::ReplicatedRecord {
        kind: EntityKind::Ride,
        entity_id: "ride-b".to_string(),
        hlc: hlc(14_000, 0, PEER),
        payload: good.payload.clone(),
    };
    assert!(
        store
            .apply_remote(&other, OWN, 14_100)
            .unwrap_err()
            .to_string()
            .contains("names ride-a instead of ride-b")
    );
    assert_eq!(store.record_for(EntityKind::Ride, "ride-b").unwrap(), None);
}

#[test]
fn a_template_path_that_is_a_folder_and_not_a_file_is_a_store_error() {
    let dir = TempDir::new("template-dir");
    let (mut store, folder) = temp(&dir, "data");
    seed_identity(&mut store);
    store.seed_missing_meta(OWN).unwrap();
    let stem = "starter-sweet-spot-3x20";
    let path = folder.dir().join(format!("{stem}.json"));
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir_all(&path).unwrap();
    let error = store
        .record_for(EntityKind::Template, stem)
        .unwrap_err()
        .to_string();
    assert!(error.contains("cluster replication: template"), "{error}");
    let error = store
        .local_value_of(EntityKind::Template, stem)
        .unwrap_err()
        .to_string();
    assert!(error.contains("cluster replication: template"), "{error}");
    // And a foreign delete cannot remove the folder either.
    let delete = sb_ports::RepChange {
        local_seq: 60,
        kind: EntityKind::Template,
        entity_id: stem.to_string(),
        hlc: hlc(15_000, 0, PEER),
        op: ChangeOp::Delete,
        reason: None,
    };
    let error = store
        .apply_remote_delete(&delete, OWN, 15_100)
        .unwrap_err()
        .to_string();
    assert!(error.contains("remove template"), "{error}");
}

#[test]
fn an_unfinished_ride_writes_no_meta_row_and_no_change_until_finalised() {
    let dir = TempDir::new("unfinished-no-meta");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    let now = Arc::new(AtomicI64::new(5_000));
    install_clock(&store, &now);
    let ride = RideId::new("ride-a").unwrap();
    store.open_ride(&ride_header("ride-a")).unwrap();
    store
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
        .unwrap();
    store
        .append_connection_entry(
            &ride,
            &ConnectionLogEntry::from_setpoint_attempt(&SetpointAttempt {
                at: Millis::from_millis(1_000),
                target: Watt::new(200).unwrap(),
                write: 1,
                outcome: AttemptOutcome::Refused {
                    code: Some(4),
                    permanent: true,
                },
            }),
        )
        .unwrap();
    assert!(
        store.changes_after(0).unwrap().is_empty(),
        "open, append and the connection log stamp no change"
    );
    assert_eq!(store.pending_count(0).unwrap(), 0);
    assert_eq!(store.record_for(EntityKind::Ride, "ride-a").unwrap(), None);
    let digest = store.digest(EntityKind::Ride).unwrap();
    assert_eq!(digest.count, 0);
    assert_eq!(digest.newest_hlc, None);

    now.fetch_add(1, Ordering::SeqCst);
    store.finalise(&ride).unwrap();
    let changes = store.changes_after(0).unwrap();
    assert_eq!(changes.len(), 1, "finalise stamps the ride once");
    assert_eq!(changes[0].kind, EntityKind::Ride);
    assert_eq!(changes[0].entity_id, "ride-a");
    assert_eq!(changes[0].op, ChangeOp::Upsert);
    let stamped = store
        .record_for(EntityKind::Ride, "ride-a")
        .unwrap()
        .expect("the finalised ride travels");
    assert_eq!(stamped.hlc.phys_ms, 5_001);
    assert_eq!(stamped.hlc.device_id, OWN);
    assert_eq!(store.digest(EntityKind::Ride).unwrap().count, 1);

    // A repeat finalise answers the stored row and adds no second stamp.
    store.finalise(&ride).unwrap();
    assert_eq!(store.changes_after(0).unwrap().len(), 1);
    assert_eq!(
        store
            .record_for(EntityKind::Ride, "ride-a")
            .unwrap()
            .unwrap()
            .hlc,
        stamped.hlc
    );
}

#[test]
fn seed_missing_meta_skips_an_unfinished_ride_and_stamps_it_after_finalise() {
    let dir = TempDir::new("seed-unfinished");
    let (mut store, _folder) = temp(&dir, "data");
    // No identity yet: the clock stamps nothing, the seed gives the origin stamp.
    store.open_ride(&ride_header("ride-a")).unwrap();
    store.seed_missing_meta(OWN).unwrap();
    assert_eq!(
        store.record_for(EntityKind::Ride, "ride-a").unwrap(),
        None,
        "the seed skips an unfinished ride"
    );
    assert_eq!(store.digest(EntityKind::Ride).unwrap().count, 0);
    assert!(
        !store
            .changes_after(0)
            .unwrap()
            .iter()
            .any(|change| change.kind == EntityKind::Ride),
        "no ride change row is in the chain"
    );

    store.finalise(&RideId::new("ride-a").unwrap()).unwrap();
    let written = store.seed_missing_meta(OWN).unwrap();
    assert!(written >= 1, "the finalised ride is seeded now");
    let record = store
        .record_for(EntityKind::Ride, "ride-a")
        .unwrap()
        .expect("the sealed ride travels");
    assert_eq!(record.hlc, hlc(0, 0, OWN));
    assert_eq!(store.digest(EntityKind::Ride).unwrap().count, 1);
    // Idempotent: a second seed writes nothing for the ride.
    assert_eq!(store.seed_missing_meta(OWN).unwrap(), 0);
}

#[test]
fn migration_41_drops_the_meta_row_of_an_unfinished_ride() {
    let dir = TempDir::new("migration-41");
    let (mut store, _folder) = temp(&dir, "data");
    seed_identity(&mut store);
    install_clock(&store, &Arc::new(AtomicI64::new(5_000)));
    store.open_ride(&ride_header("ride-open")).unwrap();
    store.open_ride(&ride_header("ride-done")).unwrap();
    store.finalise(&RideId::new("ride-done").unwrap()).unwrap();
    // A build before migration 41 left a meta row for the unfinished ride.
    let raw = raw_connection(&dir, "data");
    raw.execute(
        "INSERT INTO cluster_replication_meta \
         (entity_kind, entity_id, hlc_phys_ms, hlc_logical, origin_device_id, local_seq) \
         VALUES ('ride', 'ride-open', 6000, 0, ?1, 999)",
        [OWN],
    )
    .unwrap();
    raw.pragma_update(None, "user_version", 40).unwrap();
    drop(raw);
    drop(store);

    let reopened = SqliteStore::open_in_data_dir(dir.0.join("data")).unwrap();
    assert_eq!(reopened.schema_status().unwrap().version, 41);
    assert_eq!(
        reopened.record_for(EntityKind::Ride, "ride-open").unwrap(),
        None,
        "the unfinished ride's orphan meta row is gone"
    );
    let digest = reopened.digest(EntityKind::Ride).unwrap();
    assert_eq!(
        digest.count, 1,
        "the digest no longer counts the unfinished ride"
    );
    assert_eq!(
        reopened
            .record_for(EntityKind::Ride, "ride-done")
            .unwrap()
            .expect("the finalised ride's meta row stays")
            .hlc
            .device_id,
        OWN
    );
    let raw = raw_connection(&dir, "data");
    let orphans: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM cluster_replication_meta \
             WHERE entity_kind = 'ride' AND entity_id = 'ride-open'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(orphans, 0);
}
