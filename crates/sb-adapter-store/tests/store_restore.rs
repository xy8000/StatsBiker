//! Proves the full-store restore (BE-72, DATA-10, D-V4-13, D-V4-11): the
//! documented document [`StoreExportPort`] produced restores into a fresh data
//! directory with identical ride ids, summaries, spot-checked samples,
//! settings, templates and sync rows; a newer `format_version` is refused with
//! the target untouched; a non-empty target is refused; a corrupt content hash
//! aborts the whole restore and leaves nothing behind; a format-1 document
//! restores with the sync sections empty.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sb_adapter_store::{
    DATABASE_FILE_NAME, FullStoreExport, FullStoreRestore, SqliteStore, TemplateFolder,
};
use sb_domain::{
    ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, DeviceState, EndedBy, GapCause,
    GearLevel, GearWattModel, InterventionKind, Metric, Millis, RideDevice, RideGap, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource,
    SyncConflictField, SyncConflictReason, Watt, WorkoutTemplate, build_plan, starter_templates,
    summarize_ride,
};
use sb_ports::FieldMappingField;
use sb_ports::{
    AthleteValueDirection, AthleteValueProposal, AthleteValueSource, DeletionReason,
    DuplicatesPort, ImportAuditPort, PlannedEntry, PlannedEntryPort, RememberedDevice,
    RememberedDevicesPort, RestoreReport, RetentionPolicy, RetentionPort, RideLogPort, Secret,
    SecretPort, SettingsPatch, SettingsPort, StoreExportPort, StoreRestorePort, SyncActor,
    SyncAthleteValuesPort, SyncAuditEntry, SyncCredentialsPort, SyncDestination,
    SyncFieldMappingPort, SyncQueuePort, SyncRemoteCheckPort, SyncSwitchKind, SyncSwitchesPort,
    TrainerGearWattsPort,
};
use sb_testkit::InMemorySecrets;
use serde_json::{Value, json};

const DAY_MS: u64 = 86_400_000;
const DESTINATION: SyncDestination = SyncDestination::Intervals;
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
/// A dummy key: not a secret, stored only in `InMemorySecrets` and asserted
/// absent from the document and the restored store.
const DUMMY_KEY: &str = "test-key-not-real";
/// The nine sync sections the format-2 writer emits (BE-71, BE-81, D-V4-13).
const SYNC_SECTIONS: [&str; 9] = [
    "sync_switches",
    "sync_field_mapping",
    "sync_queue",
    "ride_sync_state",
    "ride_sync_conflicts",
    "ride_sync_conflict_fields",
    "sync_audit_log",
    "sync_credentials",
    "sync_remote_checks",
];

/// A valid user template that is not one of the starters.
const OWN_TEMPLATE: &str = r#"{
    "version": 1,
    "name": "My Threshold 4 x 8",
    "description": "Four eight-minute threshold blocks.",
    "sport": "bike",
    "segments": [
        { "type": "steady", "label": "Steady", "duration_s": 600,
          "target": { "kind": "power", "value": "70%" } }
    ]
}"#;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-restore-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn dir(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn header(ride: &str, started_at_epoch_ms: u64, device_ids: &[&str]) -> RideHeader {
    let devices = device_ids
        .iter()
        .map(|raw| {
            RideDevice::new(
                DeviceId::new(*raw),
                format!("Device {raw}"),
                [DeviceRole::Control, DeviceRole::Power],
            )
        })
        .collect();
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(devices)
    .with_free_ride()
}

fn power_sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

fn hr_sample(seq: u64, at_ms: i64, bpm: u8) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("strap"), Metric::HeartRate),
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(bpm),
        speed_kmh: None,
    }
}

fn seed_free(store: &mut SqliteStore, header: &RideHeader, ended_at_ms: i64) {
    let ride = header.ride_id.clone();
    store.open_ride(header).unwrap();
    store
        .append(&ride, &[power_sample(1, 0, 200)])
        .expect("append samples");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(ended_at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    store.finalise(&ride).unwrap();
}

/// One planned ride populating every ride table: header with plan checksum
/// and max-HR source, devices and roles, samples (power and HR), a pause and
/// an `ended_by` intervention, a gap, a connection-log entry, the executed
/// plan with its blocks, the finalisation index row and the five HR-zone time
/// rows.
fn seed_rich(
    store: &mut SqliteStore,
    ride: &str,
    started_at_epoch_ms: u64,
    template: &WorkoutTemplate,
    ended_at_ms: i64,
) -> sb_ports::Finalised {
    let mut header = header(ride, started_at_epoch_ms, &["kickr", "strap"]);
    header.devices = vec![
        RideDevice::new(
            DeviceId::new("kickr"),
            "Kickr".to_string(),
            [DeviceRole::Control, DeviceRole::Power],
        ),
        RideDevice::new(
            DeviceId::new("strap"),
            "HR strap".to_string(),
            [DeviceRole::HeartRate],
        ),
    ];
    header.free_ride = false;
    header.max_hr_bpm = Some(185);
    header.max_hr_source = Some(sb_domain::MaxHrSource::Measured);
    let plan = build_plan(template, None).expect("a valid plan");
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    header.plan_checksum = Some(plan.checksum());
    let ride_id = ride_id(ride);
    store
        .open_planned_ride(&header, &snapshot)
        .expect("open planned ride");
    store
        .append(
            &ride_id,
            &[
                power_sample(1, 0, 200),
                hr_sample(2, 0, 100),
                power_sample(3, 1_000, 210),
                hr_sample(4, 1_000, 105),
            ],
        )
        .unwrap();
    store
        .append_intervention(
            &ride_id,
            &RideIntervention::new(Millis::from_millis(500), 0, InterventionKind::Pause),
        )
        .unwrap();
    store
        .append_intervention(
            &ride_id,
            &RideIntervention::new(
                Millis::from_millis(ended_at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .unwrap();
    store
        .append_gap(
            &ride_id,
            &RideGap::new(
                SourceId::new(DeviceId::new("kickr"), Metric::Power),
                Millis::from_millis(0),
                Millis::from_millis(3_000),
                GapCause::NoSample,
                1_000,
            ),
        )
        .unwrap();
    store
        .append_connection_entry(
            &ride_id,
            &ConnectionLogEntry::device(
                Millis::from_millis(0),
                DeviceId::new("kickr"),
                DeviceState::Idle,
                DeviceState::Ready,
            ),
        )
        .unwrap();
    store.finalise(&ride_id).expect("finalise")
}

/// A store in its data dir with every record kind seeded: settings with max HR
/// and retention, source priority, a remembered device, a planned entry and
/// last-ridden, a rich planned ride, a second ride merged into it, a third
/// ride deleted through the confirmed path, an own template file beside the
/// five starters, and one row of every sync table.
fn seeded_fixture(tag: &str) -> (TempDir, SqliteStore, TemplateFolder, InMemorySecrets) {
    let dir = TempDir::new(tag);
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    std::fs::write(
        dir.dir().join("workouts").join("own-threshold.json"),
        OWN_TEMPLATE,
    )
    .unwrap();

    store
        .save(&SettingsPatch {
            ftp_w: Some(watts(250)),
            max_hr: Some(sb_domain::MaxHr::new(185, sb_domain::MaxHrSource::Measured).unwrap()),
            retention_policy: Some(RetentionPolicy::Months12),
            athlete_name: Some("Ada Lovelace".to_string()),
            ..SettingsPatch::default()
        })
        .unwrap();
    store
        .save_metric_priority(
            Metric::Power,
            &[DeviceId::new("kickr"), DeviceId::new("kickr-2")],
        )
        .unwrap();
    store
        .remember_device(&RememberedDevice::new(
            DeviceId::new("kickr"),
            "Kickr",
            DeviceRole::Control,
        ))
        .unwrap();
    store
        .store_trainer_gear_watts(
            &DeviceId::new("kickr"),
            &GearWattModel::from_pairs([(GearLevel::new(2).unwrap(), Watt::new(150).unwrap())]),
        )
        .unwrap();
    store
        .add_planned_entry(&PlannedEntry::new(
            sb_domain::WorkoutId::new("own-threshold").unwrap(),
            sb_domain::CalendarDate::parse("2026-12-20").unwrap(),
        ))
        .unwrap();
    store
        .add_planned_entry(&PlannedEntry::new(
            sb_domain::WorkoutId::new("starter-vo2max-30-15").unwrap(),
            sb_domain::CalendarDate::parse("2026-12-19").unwrap(),
        ))
        .unwrap();
    store
        .set_last_ridden(&sb_domain::WorkoutId::new("own-threshold").unwrap())
        .unwrap();

    let now = 1_800_000_000_000u64;
    let templates = starter_templates();
    let rich_finalised = seed_rich(
        &mut store,
        "ride-rich",
        now - 2 * DAY_MS,
        &templates[0],
        60_000,
    );
    seed_free(
        &mut store,
        &header("ride-dup", now - 2 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .merge_rides(&ride_id("ride-rich"), &ride_id("ride-dup"), now - 1_000)
        .expect("merge the duplicate into the rich ride");
    seed_free(
        &mut store,
        &header("ride-deleted", now - 20 * DAY_MS, &["kickr"]),
        60_000,
    );
    store
        .delete_ride(
            &ride_id("ride-deleted"),
            true,
            DeletionReason::Retention,
            now,
        )
        .expect("confirmed delete");

    let now_ms = i64::try_from(now).unwrap();
    store
        .set_sync_switch(DESTINATION, SyncSwitchKind::RideUpload, true)
        .expect("flip the ride-upload switch");
    store
        .enqueue(
            &ride_id("ride-rich"),
            DESTINATION,
            now_ms - 2 * DAY_MS as i64,
            &rich_finalised.content_hash,
        )
        .expect("enqueue the rich ride");
    store
        .record_conflict(
            &ride_id("ride-dup"),
            DESTINATION,
            SyncConflictReason::RemoteEdited,
            &[SyncConflictField {
                field: "name".to_string(),
                local_value: "Sweet Spot 60".to_string(),
                remote_value: "Sweet Spot".to_string(),
            }],
            now_ms - 5_000,
        )
        .expect("record a conflict on the duplicate");
    store
        .audit_append(&SyncAuditEntry {
            ride_id: Some(ride_id("ride-rich")),
            at_ms: now_ms - 4_000,
            destination: DESTINATION,
            category: "rideUpload".to_string(),
            event: "upload".to_string(),
            outcome: "uploaded".to_string(),
            http_status: Some(200),
            error_text: None,
            actor: SyncActor::Automatic,
        })
        .expect("append an audit row");
    let mut secrets = InMemorySecrets::new();
    secrets
        .store(CREDENTIAL_REFERENCE, &Secret::new(DUMMY_KEY))
        .expect("hold the key in the test keystore");
    store
        .save_credential_record(DESTINATION, CREDENTIAL_REFERENCE, "real", now_ms - 3_000)
        .expect("save the credential record");
    store
        .record_remote_check(DESTINATION, now_ms - 2_000)
        .expect("stamp the remote check");
    store
        .set_field_enabled(DESTINATION, FieldMappingField::Description, true)
        .expect("opt the description field in");
    store
        .set_field_enabled(DESTINATION, FieldMappingField::SportType, false)
        .expect("opt the sport type field out");
    // BE-83: one import audit row and the watermark travel in the document.
    store
        .append_import_audit(&sb_ports::ImportAuditEntry {
            at_ms: now_ms - 1_000,
            destination: SyncDestination::Garmin,
            activity_id: "1234567890".to_string(),
            started_at_epoch_ms: Some(now_ms - 3 * DAY_MS as i64),
            ride_id: None,
            event: sb_domain::IMPORT_EVENT_ACTIVITY.to_string(),
            outcome: sb_ports::ImportAuditOutcome::Imported,
            detail: None,
            actor: SyncActor::Automatic,
        })
        .expect("append an import audit row");
    store
        .record_import_run(
            SyncDestination::Garmin,
            now_ms - 3 * DAY_MS as i64,
            now_ms - 1_000,
        )
        .expect("record the import watermark");
    // BE-84: the athlete-value direction, the athlete record with its push
    // bookkeeping and the proposal on the table travel in the document.
    store
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .expect("turn the athlete-value direction on");
    store
        .save_athlete_value_record(
            DESTINATION,
            watts(255),
            AthleteValueSource::Local,
            now_ms - 6_000,
        )
        .expect("seed the athlete record");
    store
        .record_athlete_value_pushed(DESTINATION, watts(255), now_ms - 5_500)
        .expect("seed the push bookkeeping");
    store
        .save_athlete_value_proposal(&AthleteValueProposal {
            destination: DESTINATION,
            value: watts(270),
            source: AthleteValueSource::Intervals,
            fetched_at_ms: now_ms - 4_500,
            current_local: watts(255),
            remote_updated_at_ms: Some(now_ms - 9_000),
            declined: false,
        })
        .expect("seed the proposal on the table");

    (dir, store, folder, secrets)
}

fn seed_dump(
    tag: &str,
) -> (
    TempDir,
    SqliteStore,
    TemplateFolder,
    InMemorySecrets,
    String,
) {
    let (dir, store, folder, secrets) = seeded_fixture(tag);
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");
    (dir, store, folder, secrets, dump)
}

fn dump_doc(dump: &str) -> Value {
    serde_json::from_str(dump).expect("the dump is valid JSON")
}

fn template_file_names(dir: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(dir.join("workouts")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            names.insert(path.file_name().unwrap().to_str().unwrap().to_string());
        }
    }
    names
}

/// BE-72, DATA-10: dump a seeded store, restore into a fresh data directory,
/// and prove every ride id, the `summarize_ride` summaries, the spot-checked
/// samples, the settings, the templates and the sync rows are identical — the
/// restored store dumps byte-for-byte the same document.
#[test]
fn a_seeded_store_round_trips_into_a_fresh_data_dir() {
    let (_source_dir, source_store, _source_folder, secrets, dump) = seed_dump("round-trip");
    assert_eq!(
        secrets
            .read(CREDENTIAL_REFERENCE)
            .unwrap()
            .unwrap()
            .expose(),
        DUMMY_KEY,
        "the key is held in the test keystore, not in the store"
    );
    assert_eq!(dump_doc(&dump)["format_version"], json!(3));
    assert!(!dump.contains(DUMMY_KEY));

    let target_root = TempDir::new("round-trip-target");
    let target = target_root.dir().join("fresh");
    let mut restore = FullStoreRestore::new(&target);
    assert_eq!(restore.data_dir(), target.as_path());
    let report = restore.restore(&dump).expect("the restore succeeds");
    assert_eq!(
        report,
        RestoreReport {
            format_version: 3,
            rides: 2,
            templates: 6,
            settings: true,
            skipped_operational: 0,
        }
    );

    // The restored store and folder open like any other store.
    let restored = SqliteStore::open_in_data_dir(&target).unwrap();
    let restored_folder = TemplateFolder::open_in_data_dir(&target, &restored).unwrap();

    // Every ride id is back, with an equal record and an equal summarize_ride
    // summary, and the spot-checked samples are identical.
    for raw in ["ride-rich", "ride-dup"] {
        let id = ride_id(raw);
        let original = source_store.read_record(&id).unwrap().expect("stored");
        let restored_record = restored.read_record(&id).unwrap().expect("restored");
        assert_eq!(restored_record, original, "ride {raw}: the whole record");
        assert_eq!(
            summarize_ride(&restored_record, None, true),
            summarize_ride(&original, None, true),
            "ride {raw}: the summary is identical"
        );
        assert!(
            !restored
                .read_record(&id)
                .unwrap()
                .unwrap()
                .samples
                .is_empty()
        );
    }
    let rich = restored
        .read_record(&ride_id("ride-rich"))
        .unwrap()
        .unwrap();
    assert_eq!(rich.samples.len(), 4, "spot-checked sample count");
    assert_eq!(rich.samples[0].power, Some(watts(200)));
    assert_eq!(rich.samples[1].heart_rate_bpm, Some(100));
    assert_eq!(rich.samples[3].heart_rate_bpm, Some(105));
    assert_eq!(rich.samples[3].at, Millis::from_millis(1_000));
    assert_eq!(rich.gaps.len(), 1);
    assert_eq!(rich.connection_log.len(), 1);
    assert!(rich.plan.is_some(), "the executed plan is restored");
    let source_fin = source_store
        .finalisation(&ride_id("ride-rich"))
        .unwrap()
        .expect("source finalisation row");
    let restored_fin = restored
        .finalisation(&ride_id("ride-rich"))
        .unwrap()
        .expect("restored finalisation row");
    assert_eq!(
        restored_fin.content_hash, source_fin.content_hash,
        "the finalisation content hash is restored unchanged"
    );
    assert!(restored_fin.content_hash.starts_with("fnv1a64:"));
    assert_eq!(restored_fin.last_seq, source_fin.last_seq);
    assert_eq!(restored_fin.ended_at_ms, source_fin.ended_at_ms);
    assert_eq!(restored_fin.duration_ms, source_fin.duration_ms);
    assert_eq!(restored_fin.work_kj, source_fin.work_kj);
    assert_eq!(restored_fin.avg_power_w, source_fin.avg_power_w);
    assert_eq!(restored_fin.finalised_at_ms, source_fin.finalised_at_ms);

    // The settings (max HR and retention included) are identical.
    let source_settings = source_store.load().unwrap();
    let restored_settings = restored.load().unwrap();
    assert_eq!(restored_settings, source_settings);
    assert_eq!(restored_settings.ftp_w, watts(250));
    assert_eq!(
        restored_settings.max_hr,
        Some(sb_domain::MaxHr::new(185, sb_domain::MaxHrSource::Measured).unwrap())
    );
    assert_eq!(
        restored_settings.retention_policy,
        RetentionPolicy::Months12
    );
    assert_eq!(restored_settings.athlete_name, "Ada Lovelace");

    // The templates are identical, byte for byte, including the own file.
    assert_eq!(
        template_file_names(&target),
        template_file_names(_source_dir.dir())
    );
    assert_eq!(
        std::fs::read_to_string(target.join("workouts").join("own-threshold.json")).unwrap(),
        OWN_TEMPLATE
    );

    // The deleted ride stays deleted, its tombstone restored; the merge row
    // is back; the dump is byte-for-byte identical (every table, every row,
    // every sync section, every template).
    assert!(
        restored
            .read_record(&ride_id("ride-deleted"))
            .unwrap()
            .is_none()
    );
    let restored_dump = FullStoreExport::new(&restored, &restored_folder)
        .export_store()
        .expect("the restored store dumps");
    assert_eq!(
        restored_dump, dump,
        "the restored store dumps the identical v2 document"
    );
    assert!(
        !restored_dump.contains(DUMMY_KEY),
        "no key material restored"
    );
    let doc = dump_doc(&restored_dump);
    assert_eq!(doc["ride_deletions"][0]["ride_id"], json!("ride-deleted"));
    assert_eq!(doc["ride_merges"][0]["ride_id"], json!("ride-dup"));
    assert_eq!(doc["ride_merges"][0]["merged_into"], json!("ride-rich"));
    assert_eq!(doc["sync_switches"][0]["ride_upload"], json!(true));
    assert_eq!(doc["sync_queue"][0]["ride_id"], json!("ride-rich"));
    assert_eq!(doc["sync_audit_log"][0]["outcome"], json!("uploaded"));
    assert_eq!(
        doc["sync_credentials"][0]["secret_ref"],
        json!(CREDENTIAL_REFERENCE)
    );
    assert_eq!(doc["sync_credentials"][0]["last_four"], json!("real"));
    assert_eq!(
        doc["sync_remote_checks"][0]["destination"],
        json!("intervals")
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["description_enabled"],
        json!(true),
        "the restored field mapping carries the stored opt-ins"
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["sport_type_enabled"],
        json!(false)
    );
    assert_eq!(doc["sync_field_mapping"][0]["name_enabled"], json!(true));
    assert_eq!(
        doc["sync_field_mapping"][0]["description_source"],
        json!("Ride notes")
    );
    // BE-84: the athlete-value direction, the athlete record and the proposal
    // on the table are restored row for row.
    assert_eq!(
        doc["sync_athlete_values"][0]["destination"],
        json!("intervals")
    );
    assert_eq!(doc["sync_athlete_values"][0]["direction"], json!("twoWay"));
    assert_eq!(doc["sync_athlete_values"][0]["ftp_w"], json!(255));
    assert_eq!(doc["sync_athlete_values"][0]["source"], json!("local"));
    assert_eq!(doc["sync_athlete_values"][0]["pushed_ftp_w"], json!(255));
    assert_eq!(doc["sync_athlete_value_proposals"][0]["ftp_w"], json!(270));
    assert_eq!(
        doc["sync_athlete_value_proposals"][0]["source"],
        json!("intervals")
    );
    assert_eq!(
        doc["sync_athlete_value_proposals"][0]["declined"],
        json!(false)
    );

    // The port reads answer the restored sync rows too.
    assert_eq!(
        restored
            .credential_record(DESTINATION)
            .unwrap()
            .expect("credential record")
            .last_four,
        "real"
    );
    assert_eq!(
        restored
            .athlete_value_direction(DESTINATION)
            .expect("the direction reads back"),
        AthleteValueDirection::TwoWay
    );
    assert_eq!(
        restored
            .athlete_value_record(DESTINATION)
            .expect("the record reads back")
            .expect("the record exists")
            .ftp_w,
        watts(255)
    );
    assert_eq!(
        restored
            .athlete_value_proposal(DESTINATION)
            .expect("the proposal reads back")
            .expect("the proposal exists")
            .value,
        watts(270)
    );
}

/// BE-72, DATA-10: the shared port-contract points the adapter must satisfy —
/// an empty store round-trips through the port, a second restore into the
/// same (now non-empty) target is refused, and a refused newer document
/// leaves the fresh target so untouched that a valid restore succeeds after
/// it.
#[test]
fn the_sqlite_restore_passes_the_store_restore_port_contract() {
    let source = TempDir::new("contract-source");
    let store = SqliteStore::open_in_data_dir(source.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(source.dir(), &store).unwrap();
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("an empty store dumps");

    let root = TempDir::new("contract-target");
    let target = root.dir().join("fresh");
    let mut port = FullStoreRestore::new(&target);
    let report = port.restore(&dump).expect("an empty store restores");
    assert_eq!(
        report,
        RestoreReport {
            format_version: 3,
            rides: 0,
            templates: 5,
            settings: true,
            skipped_operational: 0,
        }
    );
    let reopened = SqliteStore::open_in_data_dir(&target).unwrap();
    let reopened_folder = TemplateFolder::open_in_data_dir(&target, &reopened).unwrap();
    assert_eq!(
        FullStoreExport::new(&reopened, &reopened_folder)
            .export_store()
            .unwrap(),
        dump
    );
    // The target is no longer fresh: a second restore is refused.
    let error = port
        .restore(&dump)
        .expect_err("the target is no longer empty");
    match error {
        sb_ports::PortError::Store(message) => assert!(message.contains("not empty")),
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }

    // A refused newer document leaves the fresh target untouched: the valid
    // restore on the same port succeeds afterwards.
    let retry = root.dir().join("retry");
    let mut port = FullStoreRestore::new(&retry);
    let mut newer = dump_doc(&dump);
    newer["format_version"] = json!(9);
    let error = port
        .restore(&serde_json::to_string(&newer).unwrap())
        .expect_err("version 9 is refused");
    assert!(matches!(error, sb_ports::PortError::Store(_)));
    let report = port.restore(&dump).expect("the valid document restores");
    assert_eq!(report.templates, 5);
}

/// BE-72, DATA-10: a document with `format_version` 3 is refused loudly and
/// neither a fresh empty target nor a not-yet-existing target is touched.
#[test]
fn a_newer_format_version_is_refused_and_the_target_is_untouched() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("newer-version");
    let mut doc = dump_doc(&dump);
    doc["format_version"] = json!(4);
    let newer = serde_json::to_string(&doc).unwrap();

    let root = TempDir::new("newer-version-target");
    let existing_empty = root.dir().join("empty");
    std::fs::create_dir_all(&existing_empty).unwrap();
    let mut restore = FullStoreRestore::new(&existing_empty);
    let error = restore.restore(&newer).expect_err("format 4 is refused");
    match error {
        sb_ports::PortError::Store(message) => {
            assert!(
                message.contains("format_version 4") && message.contains("newer"),
                "the refusal names the newer version: {message}"
            );
        }
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }
    assert_eq!(
        std::fs::read_dir(&existing_empty).unwrap().count(),
        0,
        "the empty target stays empty"
    );

    let absent = root.dir().join("absent");
    let mut restore = FullStoreRestore::new(&absent);
    let error = restore.restore(&newer).expect_err("format 4 is refused");
    assert!(matches!(error, sb_ports::PortError::Store(_)));
    assert!(!absent.exists(), "a not-yet-existing target is not created");
}

/// BE-72, DATA-10: restore is into a fresh instance only — a non-empty target
/// data directory is refused and left exactly as it was.
#[test]
fn a_non_empty_target_data_directory_is_refused() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("non-empty");
    let root = TempDir::new("non-empty-target");
    let target = root.dir().join("data");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("already.txt"), b"keep me").unwrap();

    let mut restore = FullStoreRestore::new(&target);
    let error = restore
        .restore(&dump)
        .expect_err("a non-empty target is refused");
    match error {
        sb_ports::PortError::Store(message) => assert!(
            message.contains("not empty"),
            "the refusal says why: {message}"
        ),
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }
    let names: Vec<String> = std::fs::read_dir(&target)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["already.txt".to_string()]);
    assert_eq!(
        std::fs::read_to_string(target.join("already.txt")).unwrap(),
        "keep me"
    );
    assert!(!target.join(DATABASE_FILE_NAME).exists());
    assert!(!target.join("workouts").exists());
}

/// BE-72, DATA-10: a corrupt document — a finalisation whose content hash does
/// not recompute from the restored record — aborts the whole restore with
/// nothing written, and the same fresh target can then be restored cleanly.
#[test]
fn a_corrupt_content_hash_aborts_with_nothing_written() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("corrupt-hash");
    let mut doc = dump_doc(&dump);
    let rides = doc["rides"].as_array_mut().unwrap();
    let rich = rides
        .iter_mut()
        .find(|ride| ride["header"]["ride_id"] == "ride-rich")
        .expect("the rich ride is in the document");
    rich["finalisation"]["content_hash"] = json!("fnv1a64:0000000000000000");
    let corrupt = serde_json::to_string(&doc).unwrap();

    let root = TempDir::new("corrupt-hash-target");
    let target = root.dir().join("fresh");
    let mut restore = FullStoreRestore::new(&target);
    let error = restore
        .restore(&corrupt)
        .expect_err("the corrupt document aborts");
    match error {
        sb_ports::PortError::Store(message) => {
            assert!(
                message.contains("content hash") && message.contains("ride-rich"),
                "the refusal names the ride and the hash: {message}"
            );
        }
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }
    assert!(
        !target.exists(),
        "a failed restore leaves no database and no template file"
    );

    // The same port can restore the valid document afterwards: the failed
    // attempt left the fresh target truly fresh.
    let report = restore.restore(&dump).expect("the valid document restores");
    assert_eq!(report.rides, 2);

    // A corrupt *record* (a sample changed under an unchanged hash) is caught
    // too, and this time the target pre-existed as an empty directory.
    let mut doc = dump_doc(&dump);
    let rides = doc["rides"].as_array_mut().unwrap();
    let rich = rides
        .iter_mut()
        .find(|ride| ride["header"]["ride_id"] == "ride-rich")
        .unwrap();
    rich["samples"][0]["power_w"] = json!(999);
    let corrupt = serde_json::to_string(&doc).unwrap();
    let empty = root.dir().join("empty-after");
    std::fs::create_dir_all(&empty).unwrap();
    let mut restore = FullStoreRestore::new(&empty);
    let error = restore
        .restore(&corrupt)
        .expect_err("a changed sample is caught");
    assert!(matches!(error, sb_ports::PortError::Store(_)));
    assert_eq!(
        std::fs::read_dir(&empty).unwrap().count(),
        0,
        "the pre-existing empty target is empty again"
    );
}

/// BE-72, DATA-10/D-V4-13: a format-1 document (no sync sections) restores
/// every format-1 section and leaves the eight sync tables empty.
#[test]
fn a_v1_document_restores_with_empty_sync_sections() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("v1");
    let mut v1_doc = dump_doc(&dump);
    let object = v1_doc.as_object_mut().unwrap();
    for section in SYNC_SECTIONS {
        object
            .remove(section)
            .expect("the v2 sync section is removed");
    }
    // A document written before BE-83 carries no import section either.
    object
        .remove("import_audit")
        .expect("the import audit section is removed");
    object
        .remove("import_state")
        .expect("the import watermark section is removed");
    // Nor does a document written before BE-84 carry the athlete-value
    // sections.
    for section in ["sync_athlete_values", "sync_athlete_value_proposals"] {
        object
            .remove(section)
            .expect("the athlete-value section is removed");
    }
    object.insert("format_version".to_string(), json!(1));
    let v1 = serde_json::to_string(&v1_doc).unwrap();

    let root = TempDir::new("v1-target");
    let target = root.dir().join("data");
    let mut restore = FullStoreRestore::new(&target);
    let report = restore.restore(&v1).expect("the v1 document restores");
    assert_eq!(
        report,
        RestoreReport {
            format_version: 1,
            rides: 2,
            templates: 6,
            settings: true,
            skipped_operational: 0,
        }
    );

    let restored = SqliteStore::open_in_data_dir(&target).unwrap();
    let folder = TemplateFolder::open_in_data_dir(&target, &restored).unwrap();
    let restored_dump = FullStoreExport::new(&restored, &folder)
        .export_store()
        .expect("the restored store dumps");
    let restored_doc = dump_doc(&restored_dump);
    for section in SYNC_SECTIONS {
        assert_eq!(
            restored_doc[section],
            json!([]),
            "a v1 document restores {section} empty"
        );
    }
    for section in ["import_audit", "import_state"] {
        assert_eq!(
            restored_doc[section],
            json!([]),
            "a v1 document restores {section} empty"
        );
    }
    for section in ["sync_athlete_values", "sync_athlete_value_proposals"] {
        assert_eq!(
            restored_doc[section],
            json!([]),
            "a v1 document restores {section} empty"
        );
    }
    // Every format-1 section is identical to the document that was restored;
    // the writer still emits format_version 2.
    let mut actual = restored_doc.clone();
    let actual_object = actual.as_object_mut().unwrap();
    for section in SYNC_SECTIONS {
        actual_object.remove(section);
    }
    actual_object.remove("import_audit");
    actual_object.remove("import_state");
    actual_object.remove("sync_athlete_values");
    actual_object.remove("sync_athlete_value_proposals");
    actual_object.insert("format_version".to_string(), json!(1));
    assert_eq!(actual, v1_doc);

    // The rich ride's record and summary survive the v1 restore as well.
    let rich = restored
        .read_record(&ride_id("ride-rich"))
        .unwrap()
        .unwrap();
    assert_eq!(rich.samples.len(), 4);
    assert!(rich.plan.is_some());
    assert_eq!(summarize_ride(&rich, None, true).duration_ms, 60_000);
}

/// BE-72, DATA-10: malformed documents and unsupported versions are refused
/// loudly before anything is written.
#[test]
fn malformed_documents_are_refused_with_nothing_written() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("malformed");
    let root = TempDir::new("malformed-target");

    let mut missing_rides = dump_doc(&dump);
    missing_rides.as_object_mut().unwrap().remove("rides");
    let mut ok_settings_id = dump_doc(&dump);
    ok_settings_id["settings"]["id"] = json!(2);
    let mut bad_seed_id = dump_doc(&dump);
    bad_seed_id["library_seed"]["id"] = json!(2);
    let mut bad_last_ridden_id = dump_doc(&dump);
    bad_last_ridden_id["last_ridden"]["id"] = json!(2);
    let mut bad_ride_id = dump_doc(&dump);
    bad_ride_id["rides"][0]["header"]["ride_id"] = json!("");
    let mut duplicate_ride = dump_doc(&dump);
    let first_ride = duplicate_ride["rides"][0].clone();
    duplicate_ride["rides"]
        .as_array_mut()
        .unwrap()
        .push(first_ride);
    let mut nested_ride_mismatch = dump_doc(&dump);
    nested_ride_mismatch["rides"][0]["samples"][0]["ride_id"] = json!("other-ride");
    let mut escaping_template = dump_doc(&dump);
    escaping_template["templates"][0]["file_name"] = json!("../escape.json");
    let mut duplicate_template = dump_doc(&dump);
    let first_template = duplicate_template["templates"][0].clone();
    duplicate_template["templates"]
        .as_array_mut()
        .unwrap()
        .push(first_template);
    let mut non_json_template = dump_doc(&dump);
    non_json_template["templates"][0]["file_name"] = json!("notes.txt");
    let mut unknown_version = dump_doc(&dump);
    unknown_version["format_version"] = json!(0);
    let mut unknown_field = dump_doc(&dump);
    unknown_field["schema_history"] = json!([]);
    let mut missing_sync = dump_doc(&dump);
    missing_sync.as_object_mut().unwrap().remove("sync_queue");

    let cases: Vec<(&str, String)> = vec![
        ("not json", "this is not JSON".to_string()),
        ("no format version", "{}".to_string()),
        (
            "unsupported version 0",
            serde_json::to_string(&unknown_version).unwrap(),
        ),
        (
            "missing rides",
            serde_json::to_string(&missing_rides).unwrap(),
        ),
        (
            "bad settings id",
            serde_json::to_string(&ok_settings_id).unwrap(),
        ),
        (
            "bad library seed id",
            serde_json::to_string(&bad_seed_id).unwrap(),
        ),
        (
            "bad last-ridden id",
            serde_json::to_string(&bad_last_ridden_id).unwrap(),
        ),
        (
            "empty ride id",
            serde_json::to_string(&bad_ride_id).unwrap(),
        ),
        (
            "duplicate ride id",
            serde_json::to_string(&duplicate_ride).unwrap(),
        ),
        (
            "nested ride id mismatch",
            serde_json::to_string(&nested_ride_mismatch).unwrap(),
        ),
        (
            "escaping template name",
            serde_json::to_string(&escaping_template).unwrap(),
        ),
        (
            "duplicate template name",
            serde_json::to_string(&duplicate_template).unwrap(),
        ),
        (
            "non-json template name",
            serde_json::to_string(&non_json_template).unwrap(),
        ),
        (
            "unknown section",
            serde_json::to_string(&unknown_field).unwrap(),
        ),
        (
            "missing sync section in v2",
            serde_json::to_string(&missing_sync).unwrap(),
        ),
    ];
    for (index, (name, document)) in cases.iter().enumerate() {
        let target = root.dir().join(format!("case-{index}"));
        let mut restore = FullStoreRestore::new(&target);
        match restore.restore(document) {
            Ok(_) => panic!("{name}: expected a refusal"),
            Err(sb_ports::PortError::Store(message)) => {
                assert!(!message.is_empty(), "{name}: the refusal says why");
            }
            Err(other) => panic!("{name}: expected a loud Store refusal, got {other:?}"),
        }
        assert!(!target.exists(), "{name}: nothing was written");
    }
}

/// BE-72, DATA-10: a target path that is a file (not a directory) is refused
/// and left untouched.
#[test]
fn a_target_that_is_not_a_directory_is_refused() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("file-target");
    let root = TempDir::new("file-target-root");
    let target = root.dir().join("not-a-directory");
    std::fs::write(&target, b"keep me").unwrap();
    let mut restore = FullStoreRestore::new(&target);
    match restore.restore(&dump) {
        Err(sb_ports::PortError::Store(message)) => assert!(
            message.contains("not a data directory"),
            "the refusal says why: {message}"
        ),
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }
    assert_eq!(std::fs::read(&target).unwrap(), b"keep me");

    // A target below a plain file cannot even be inspected: refused loudly
    // and the file stays untouched.
    let parent_file = root.dir().join("plain-file");
    std::fs::write(&parent_file, b"x").unwrap();
    let nested = parent_file.join("data");
    let mut restore = FullStoreRestore::new(&nested);
    match restore.restore(&dump) {
        Err(sb_ports::PortError::Store(message)) => assert!(!message.is_empty()),
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }
    assert_eq!(std::fs::read(&parent_file).unwrap(), b"x");
}

/// BE-72, DATA-10: a document whose finalisation summary does not recompute
/// from the restored record (a changed `work_kj` under an unchanged content
/// hash) aborts the spot-checked restore with nothing written.
#[test]
fn a_corrupt_finalisation_summary_aborts_the_restore() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("corrupt-summary");
    let mut doc = dump_doc(&dump);
    let rides = doc["rides"].as_array_mut().unwrap();
    let rich = rides
        .iter_mut()
        .find(|ride| ride["header"]["ride_id"] == "ride-rich")
        .expect("the rich ride is in the document");
    rich["finalisation"]["work_kj"] = json!(999_999);
    let corrupted = serde_json::to_string(&doc).unwrap();

    let root = TempDir::new("corrupt-summary-target");
    let target = root.dir().join("fresh");
    let mut restore = FullStoreRestore::new(&target);
    match restore.restore(&corrupted) {
        Err(sb_ports::PortError::Store(message)) => {
            assert!(
                message.contains("finalisation summary") && message.contains("ride-rich"),
                "the refusal names the ride and the summary: {message}"
            );
        }
        other => panic!("expected a loud Store refusal, got {other:?}"),
    }
    assert!(!target.exists(), "the failed restore leaves nothing behind");
}

/// BE-72, DATA-10: a document with no finalised ride restores and the spot
/// check reads the first ride back whole instead.
#[test]
fn an_unfinalised_store_restores_and_is_spot_checked() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("unfinalised");
    let mut doc = dump_doc(&dump);
    for ride in doc["rides"].as_array_mut().unwrap() {
        ride["finalisation"] = Value::Null;
    }
    let unfinalised = serde_json::to_string(&doc).unwrap();

    let root = TempDir::new("unfinalised-target");
    let target = root.dir().join("data");
    let mut restore = FullStoreRestore::new(&target);
    let report = restore
        .restore(&unfinalised)
        .expect("a store without finalisation rows restores");
    assert_eq!(report.rides, 2);

    let restored = SqliteStore::open_in_data_dir(&target).unwrap();
    assert!(
        restored
            .finalisation(&ride_id("ride-rich"))
            .unwrap()
            .is_none()
    );
    assert!(
        restored
            .finalisation(&ride_id("ride-dup"))
            .unwrap()
            .is_none()
    );
    let rich = restored
        .read_record(&ride_id("ride-rich"))
        .unwrap()
        .unwrap();
    assert_eq!(rich.samples.len(), 4);
    assert!(rich.plan.is_some());
    let folder = TemplateFolder::open_in_data_dir(&target, &restored).unwrap();
    let restored_doc = dump_doc(
        &FullStoreExport::new(&restored, &folder)
            .export_store()
            .unwrap(),
    );
    for (actual, expected) in restored_doc["rides"]
        .as_array()
        .unwrap()
        .iter()
        .zip(doc["rides"].as_array().unwrap())
    {
        assert_eq!(actual["finalisation"], json!(null));
        assert_eq!(actual["header"], expected["header"]);
        assert_eq!(actual["samples"], expected["samples"]);
    }
}

/// Format 3 (plan §4.7): the `cluster_replication` section is validated before
/// anything is written, restores its rows, and a broken rule is refused
/// loudly.
#[test]
fn a_format_3_document_validates_the_replication_section_and_restores_its_rows() {
    let (_dir, _store, _folder, _secrets, dump) = seed_dump("replication-section");
    let doc = dump_doc(&dump);
    assert_eq!(
        doc["cluster_replication"],
        json!({"meta": [], "tombstones": []}),
        "a store without replication rows carries empty arrays"
    );

    // A valid section restores its rows — one chain across both arrays.
    let rows = json!({
        "meta": [
            {"entity_kind": "setting", "entity_id": "ftp_w", "hlc_phys_ms": 1000,
             "hlc_logical": 0, "origin_device_id": "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
             "local_seq": 1}
        ],
        "tombstones": [
            {"entity_kind": "ride", "entity_id": "ride-gone", "hlc_phys_ms": 2000,
             "hlc_logical": 0, "origin_device_id": "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
             "local_seq": 2, "deleted_at_ms": 2100, "reason": "athlete"}
        ]
    });
    let mut with_rows = doc.clone();
    with_rows["cluster_replication"] = rows.clone();
    let root = TempDir::new("replication-section-target");
    let target = root.dir().join("fresh");
    let mut restore = FullStoreRestore::new(&target);
    restore
        .restore(&serde_json::to_string(&with_rows).unwrap())
        .expect("the section restores");
    let reopened = SqliteStore::open_in_data_dir(&target).unwrap();
    let folder = TemplateFolder::open_in_data_dir(&target, &reopened).unwrap();
    let redumped = dump_doc(
        &FullStoreExport::new(&reopened, &folder)
            .export_store()
            .unwrap(),
    );
    assert_eq!(
        redumped["cluster_replication"], rows,
        "the restored rows dump back unchanged"
    );

    // A format-3 document written before the section existed (no object at
    // all) restores with both tables empty.
    let mut without_section = doc.clone();
    without_section
        .as_object_mut()
        .unwrap()
        .remove("cluster_replication");
    let bare_target = root.dir().join("without-section");
    let mut restore = FullStoreRestore::new(&bare_target);
    restore
        .restore(&serde_json::to_string(&without_section).unwrap())
        .expect("a document without the section restores");
    let bare = SqliteStore::open_in_data_dir(&bare_target).unwrap();
    let bare_folder = TemplateFolder::open_in_data_dir(&bare_target, &bare).unwrap();
    let bare_doc = dump_doc(
        &FullStoreExport::new(&bare, &bare_folder)
            .export_store()
            .unwrap(),
    );
    assert_eq!(
        bare_doc["cluster_replication"],
        json!({"meta": [], "tombstones": []})
    );

    let meta_row = |kind: &str, id: &str, phys: i64, logical: i64, seq: i64| {
        json!({"entity_kind": kind, "entity_id": id, "hlc_phys_ms": phys, "hlc_logical": logical,
               "origin_device_id": "d", "local_seq": seq})
    };
    let tombstone_row = |kind: &str, id: &str, seq: i64, reason: &str, deleted: i64| {
        json!({"entity_kind": kind, "entity_id": id, "hlc_phys_ms": 1, "hlc_logical": 0,
               "origin_device_id": "d", "local_seq": seq, "deleted_at_ms": deleted,
               "reason": reason})
    };
    let cases: Vec<(Value, &str)> = vec![
        (
            json!({"meta": [meta_row("nope", "x", 1, 0, 1)], "tombstones": []}),
            "unknown entity_kind",
        ),
        (
            json!({"meta": [meta_row("setting", "   ", 1, 0, 1)], "tombstones": []}),
            "empty entity_id",
        ),
        (
            json!({"meta": [meta_row("setting", "ftp_w", 1, -1, 1)], "tombstones": []}),
            "negative HLC or a local_seq below 1",
        ),
        (
            json!({"meta": [meta_row("setting", "ftp_w", 1, 0, 0)], "tombstones": []}),
            "negative HLC or a local_seq below 1",
        ),
        (
            json!({"meta": [meta_row("setting", "ftp_w", 1, 0, 1), meta_row("setting", "max_hr_bpm", 1, 0, 1)], "tombstones": []}),
            "carries local_seq 1 twice",
        ),
        (
            json!({"meta": [], "tombstones": [tombstone_row("nope", "x", 1, "athlete", 1)]}),
            "tombstones carries the unknown entity_kind",
        ),
        (
            json!({"meta": [], "tombstones": [tombstone_row("ride", "  ", 1, "athlete", 1)]}),
            "tombstones carries an empty entity_id",
        ),
        (
            json!({"meta": [], "tombstones": [tombstone_row("ride", "r-1", 1, "athlete", -1)]}),
            "negative field or a local_seq below 1",
        ),
        (
            json!({"meta": [], "tombstones": [tombstone_row("ride", "r-1", 1, "why", 1)]}),
            "unknown reason",
        ),
        (
            json!({"meta": [meta_row("setting", "ftp_w", 1, 0, 1)], "tombstones": [tombstone_row("ride", "r-1", 1, "athlete", 1)]}),
            "carries local_seq 1 twice",
        ),
    ];
    for (index, (section, needle)) in cases.into_iter().enumerate() {
        let mut broken = doc.clone();
        broken["cluster_replication"] = section;
        let target = root.dir().join(format!("broken-{index}"));
        let mut restore = FullStoreRestore::new(&target);
        let error = restore
            .restore(&serde_json::to_string(&broken).unwrap())
            .expect_err("the broken section is refused");
        let message = error.to_string();
        assert!(message.contains(needle), "case {index}: {message}");
        assert!(!target.exists(), "case {index}: nothing was written");
    }
}

/// CLU-20/CLU-21 (plan §10.8; `docs/architecture/full-store-export.md` §9.2):
/// the format-3 document carries **no** `cluster_link_state` section and no
/// key, and a restored copy starts **unowned** — it inherits no ownership of
/// the device it was copied from. The copied credential record is what the
/// start-up reconcile releases on the new device: its link record does not
/// name the new device, so the keystore key goes first, then the credential
/// row, then the queue rows.
#[test]
fn a_format_three_dump_carries_no_cluster_link_state_and_the_restore_starts_unowned() {
    use sb_ports::{
        ClusterPlatform, ClusterReplicationStorePort, ClusterTrustStorePort, ThisDevice,
    };

    let (_source_dir, mut source_store, source_folder, secrets) = seeded_fixture("link-unowned");
    // The source device owns the Intervals.icu link (its saved credential and
    // its replication identity are both here) — the row that must never reach
    // the document.
    let source_device = "9c1f0b2c3d4e5f60718293a4b5c6d8f3";
    source_store
        .save_self_identity(&ThisDevice {
            id: source_device.to_string(),
            short_id: "d8f3".to_string(),
            name: "Laptop".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: sb_ports::ClusterTransportKind::Unknown,
        })
        .unwrap();
    source_store.set_replication_clock(std::sync::Arc::new(|| 1_800_000_000_000));
    source_store
        .save_credential_record(
            DESTINATION,
            CREDENTIAL_REFERENCE,
            "real",
            1_800_000_000_000 - 3_000,
        )
        .expect("save the credential record with this device's link record");
    let source_link = source_store
        .link_record("intervals")
        .expect("the link record reads")
        .expect("the source device owns the link");
    assert_eq!(source_link.owner_device_id.as_deref(), Some(source_device));

    // The format-3 document: no link-state section, no key, and the
    // cluster replication records still travel (§7.14 of the document).
    let dump = FullStoreExport::new(&source_store, &source_folder)
        .export_store()
        .expect("the dump succeeds");
    let doc = dump_doc(&dump);
    assert_eq!(doc["format_version"], json!(3));
    assert!(
        !dump.contains("cluster_link_state"),
        "no link-state section"
    );
    assert!(
        !dump.contains("ownerDeviceId"),
        "the link payload (who owns the destination) stays local"
    );
    assert!(
        !dump.contains(DUMMY_KEY),
        "the key is never in the document"
    );

    // Restore into a fresh data directory: the machine the backup is restored
    // to is a *new* device (no trust list, a fresh identity), and the
    // keystore of this machine still holds the copied key.
    let target_root = TempDir::new("link-unowned-target");
    let target = target_root.dir().join("fresh");
    FullStoreRestore::new(&target)
        .restore(&dump)
        .expect("the restore succeeds");
    let mut restored = SqliteStore::open_in_data_dir(&target).unwrap();
    let restored_device = "5f60718293a4b5c6d8f39c1f0b2c3d4e";
    assert_eq!(
        restored.link_record("intervals").expect("reads"),
        None,
        "a restored copy starts unowned: no link record"
    );
    restored
        .save_self_identity(&ThisDevice {
            id: restored_device.to_string(),
            short_id: "3d4e".to_string(),
            name: "Laptop".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: sb_ports::ClusterTransportKind::Unknown,
        })
        .unwrap();
    assert!(
        restored.credential_record(DESTINATION).unwrap().is_some(),
        "the credential record is copied (the key itself is not)"
    );
    assert_eq!(
        restored
            .links_to_release(restored_device)
            .expect("the reconcile query answers"),
        vec!["intervals".to_string()],
        "the record does not name the restored device: the reconcile releases it"
    );
    restored
        .release_link_destination("intervals")
        .expect("the release clears the row");
    assert!(
        restored.credential_record(DESTINATION).unwrap().is_none(),
        "the restored copy holds no credential after the release"
    );
    assert!(
        restored.queue_rows(DESTINATION).unwrap().is_empty(),
        "the queue rows of the released destination are gone"
    );
    assert!(
        restored
            .read_record(&ride_id("ride-rich"))
            .unwrap()
            .is_some(),
        "every restored ride stays"
    );
    // The keystore of this machine is the app's half to clear: the release
    // itself never touches a SecretPort, and the reconcile deletes the key
    // first (proved in `sb-app`).
    assert_eq!(
        secrets
            .read(CREDENTIAL_REFERENCE)
            .unwrap()
            .expect("the copied key is still in this machine's keystore")
            .expose(),
        DUMMY_KEY
    );
}
