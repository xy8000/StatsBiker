//! Proves the read-only full-store dump (BE-43, DATA-12, Q34 = a): one
//! deterministic JSON document with a `format_version` covering every stored
//! table and the raw template files, the documented format of
//! `docs/architecture/full-store-export.md`.
//!
//! The tests seed one record of every kind, assert the document contains every
//! table and every column of the schema and the format doc, parses it back
//! through a JSON parser, check the deterministic byte-identical output for
//! the same store and the valid document of an empty store.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, FullStoreExport, SqliteStore, TemplateFolder};
use sb_domain::{
    ConnectionLogEntry, ControlMode, DeviceId, DeviceRole, DeviceState, EndedBy, GapCause,
    GearLevel, GearWattModel, InterventionKind, Metric, Millis, RideDevice, RideGap, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource,
    SyncConflictField, SyncConflictReason, Watt, WorkoutTemplate, build_plan, starter_templates,
};
use sb_ports::{
    AthleteValueDirection, AthleteValueProposal, AthleteValueSource, DeletionReason,
    DuplicatesPort, FULL_STORE_FORMAT_VERSION, ImportAuditPort, PlannedEntry, PlannedEntryPort,
    RememberedDevice, RememberedDevicesPort, RetentionPolicy, RetentionPort, RideLogPort, Secret,
    SecretPort, SettingsPatch, SettingsPort, StoreExportPort, SyncActor, SyncAthleteValuesPort,
    SyncAuditEntry, SyncCredentialsPort, SyncDestination, SyncFieldMappingPort, SyncQueuePort,
    SyncRemoteCheckPort, SyncSwitchKind, SyncSwitchesPort, TrainerGearWattsPort,
};
use sb_testkit::InMemorySecrets;
use serde_json::{Value, json};

const DAY_MS: u64 = 86_400_000;
const DESTINATION: SyncDestination = SyncDestination::Intervals;
const CREDENTIAL_REFERENCE: &str = "statsbiker.sync.intervals";
/// A dummy key: not a secret, stored only in `InMemorySecrets` and asserted
/// absent from the dump.
const DUMMY_KEY: &str = "test-key-not-real";
/// The nine sync sections format 2 adds / this build emits (BE-71, BE-81,
/// D-V4-13): the eight of BE-71 and the per-destination field mapping.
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

/// The two athlete-value sections format 2 carries since BE-84 (SYNC-15):
/// they stand beside the sync sections in every document and are optional for
/// a document written before the athlete-value sync existed.
const ATHLETE_VALUE_SECTIONS: [&str; 2] = ["sync_athlete_values", "sync_athlete_value_proposals"];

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
            "sb-store-export-{tag}-{}-{}",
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

fn db_path(dir: &TempDir) -> PathBuf {
    dir.0.join(DATABASE_FILE_NAME)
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
/// plan with its blocks, the finalisation index row and — with max HR 185 —
/// the five HR-zone time rows.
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
/// five starters, and — format 2 — one row of every sync table: a switch, a
/// queued ride with its state row, a conflict row with its field evidence, an
/// audit row, a credential record whose key is held in `InMemorySecrets` and a
/// remote-check stamp.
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

    // Format 2 (BE-71, D-V4-13): one row of every sync table.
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
        .set_field_enabled(DESTINATION, sb_ports::FieldMappingField::Description, true)
        .expect("opt the description field in");
    store
        .set_field_enabled(DESTINATION, sb_ports::FieldMappingField::Name, false)
        .expect("opt the name field out");
    store
        .append_import_audit(&sb_ports::ImportAuditEntry {
            at_ms: now_ms - 1_000,
            destination: SyncDestination::Garmin,
            activity_id: "1234567890".to_string(),
            started_at_epoch_ms: Some(now_ms - 604_800_000),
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
            now_ms - 604_800_000,
            now_ms - 1_000,
        )
        .expect("record the import watermark");
    store
        .set_athlete_value_direction(DESTINATION, AthleteValueDirection::TwoWay)
        .expect("turn the athlete-value direction on");
    store
        .save_athlete_value_record(
            DESTINATION,
            watts(250),
            AthleteValueSource::Local,
            now_ms - 3_500,
        )
        .expect("confirm a local FTP");
    store
        .record_athlete_value_pushed(DESTINATION, watts(250), now_ms - 3_250)
        .expect("record the two-way push");
    store
        .save_athlete_value_proposal(&AthleteValueProposal {
            destination: DESTINATION,
            value: watts(270),
            source: AthleteValueSource::Intervals,
            fetched_at_ms: now_ms - 3_000,
            current_local: watts(250),
            remote_updated_at_ms: Some(now_ms - 3_100),
            declined: false,
        })
        .expect("store an athlete-value proposal");

    (dir, store, folder, secrets)
}

/// The schema's own table list, without SQLite's internal tables.
fn schema_tables(path: &Path) -> BTreeSet<String> {
    let raw = Connection::open(path).unwrap();
    let mut stmt = raw
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .unwrap();
    let names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|name| name.unwrap())
        .collect();
    names.into_iter().collect()
}

fn schema_columns(path: &Path, table: &str) -> BTreeSet<String> {
    let raw = Connection::open(path).unwrap();
    let mut stmt = raw.prepare(&format!("PRAGMA table_info({table})")).unwrap();
    let names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .map(|name| name.unwrap())
        .collect();
    names.into_iter().collect()
}

/// The representative dumped object of `table` for the rich ride (or the
/// documented top-level section). Every table of the schema maps onto exactly
/// one path of the documented format (`docs/architecture/full-store-export.md`
/// §3).
fn dumped_object<'a>(doc: &'a Value, table: &str) -> &'a Value {
    let rich = doc["rides"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ride| ride["header"]["ride_id"] == "ride-rich")
        .expect("the rich ride is dumped");
    match table {
        "settings" => &doc["settings"],
        "source_priority" => &doc["source_priority"][0],
        "remembered_devices" => &doc["remembered_devices"][0],
        "trainer_gear_watts" => &doc["trainer_gear_watts"][0],
        "library_seed" => &doc["library_seed"],
        "library_seed_starters" => &doc["library_seed_starters"][0],
        "planned_entries" => &doc["planned_entries"][0],
        "last_ridden" => &doc["last_ridden"],
        "ride_headers" => &rich["header"],
        "ride_devices" => &rich["devices"][0],
        "ride_device_roles" => &rich["device_roles"][0],
        "ride_interventions" => &rich["interventions"][0],
        "ride_samples" => &rich["samples"][0],
        "ride_gaps" => &rich["gaps"][0],
        "ride_connection_log" => &rich["connection_log"][0],
        "ride_plans" => &rich["plan"],
        "ride_plan_blocks" => &rich["plan"]["blocks"][0],
        "ride_finalisations" => &rich["finalisation"],
        "ride_hr_zone_times" => &rich["hr_zone_times"][0],
        "ride_merges" => &doc["ride_merges"][0],
        "ride_deletions" => &doc["ride_deletions"][0],
        "sync_switches" => &doc["sync_switches"][0],
        "sync_field_mapping" => &doc["sync_field_mapping"][0],
        "sync_queue" => &doc["sync_queue"][0],
        "ride_sync_state" => &doc["ride_sync_state"][0],
        "ride_sync_conflicts" => &doc["ride_sync_conflicts"][0],
        "ride_sync_conflict_fields" => &doc["ride_sync_conflict_fields"][0],
        "sync_audit_log" => &doc["sync_audit_log"][0],
        "sync_credentials" => &doc["sync_credentials"][0],
        "sync_remote_checks" => &doc["sync_remote_checks"][0],
        "import_audit" => &doc["import_audit"][0],
        "import_state" => &doc["import_state"][0],
        "sync_athlete_values" => &doc["sync_athlete_values"][0],
        "sync_athlete_value_proposals" => &doc["sync_athlete_value_proposals"][0],
        other => panic!("table {other} has no documented section"),
    }
}

/// BE-43, DATA-12 (format 1) and BE-71, DATA-12/DATA-10 (format 2): one
/// record of every kind is seeded; the document contains every table and
/// every column of the schema and of the format doc, parses back through a
/// JSON parser, carries format_version 2 with all eight sync sections, and
/// carries no key material.
#[test]
fn the_dump_contains_every_table_and_every_column_and_parses_back() {
    let (dir, store, folder, secrets) = seeded_fixture("every-table");
    assert_eq!(
        secrets
            .read(CREDENTIAL_REFERENCE)
            .unwrap()
            .unwrap()
            .expose(),
        DUMMY_KEY,
        "the key is held in the test keystore, not in the store"
    );
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");

    // The document is valid JSON and carries the format version 2.
    let doc: Value = serde_json::from_str(&dump).expect("the dump parses back as JSON");
    assert_eq!(doc["format_version"], json!(FULL_STORE_FORMAT_VERSION));
    assert_eq!(doc["format_version"], json!(3));

    // Every stored table of the schema appears in exactly one documented
    // section and every column of that table is a field of the dumped object.
    // Format 2 (BE-71, D-V4-13) carries the sync tables (migrations 20–25)
    // alongside the migrations 1–19 tables of format 1; only the rows named
    // by the exclusion rule (§9.2 of the format doc) stay out —
    // `schema_history` (migration 28, BE-69), `setup_state` (migration 29,
    // BE-79: the per-installation first-run flag), the device-local
    // cluster trust `cluster_self` / `cluster_peers` (migration 35: identity
    // and pins of this installation, never athlete records) and the device's
    // link ownership `cluster_link_state` (migration 38, plan §10.8: the
    // owner device id and the copied credential are never in a dump).
    let tables: BTreeSet<String> = schema_tables(&db_path(&dir))
        .into_iter()
        .filter(|table| {
            !matches!(
                table.as_str(),
                "schema_history"
                    | "setup_state"
                    | "cluster_self"
                    | "cluster_peers"
                    | "cluster_link_state"
                    | "cluster_replication_meta"
                    | "cluster_replication_tombstones"
                    | "cluster_replication_cursors"
                    | "cluster_session_meta"
                    | "cluster_session_members"
                    | "cluster_session_permits"
            )
        })
        .collect();
    let expected: BTreeSet<String> = [
        "settings",
        "source_priority",
        "remembered_devices",
        "trainer_gear_watts",
        "library_seed",
        "library_seed_starters",
        "planned_entries",
        "last_ridden",
        "ride_headers",
        "ride_devices",
        "ride_device_roles",
        "ride_interventions",
        "ride_samples",
        "ride_gaps",
        "ride_connection_log",
        "ride_plans",
        "ride_plan_blocks",
        "ride_finalisations",
        "ride_hr_zone_times",
        "ride_merges",
        "ride_deletions",
        "sync_switches",
        "sync_field_mapping",
        "sync_queue",
        "ride_sync_state",
        "ride_sync_conflicts",
        "ride_sync_conflict_fields",
        "sync_audit_log",
        "sync_credentials",
        "sync_remote_checks",
        "import_audit",
        "import_state",
        "sync_athlete_values",
        "sync_athlete_value_proposals",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(
        tables, expected,
        "the fixture covers every table of the migration-35 schema"
    );
    // Format 3 (replication plan §4.7): the two replication tables travel in
    // the nested `cluster_replication` section (meta and tombstones); the
    // cursor and the replaced-value rows are device-local and stay out of the
    // document (§9.2).
    let replication = doc["cluster_replication"]
        .as_object()
        .expect("the cluster_replication section is an object");
    assert_eq!(
        replication.keys().cloned().collect::<BTreeSet<String>>(),
        ["meta".to_string(), "tombstones".to_string()]
            .into_iter()
            .collect::<BTreeSet<String>>(),
        "the section carries meta and tombstones only"
    );
    assert!(replication["meta"].is_array());
    assert!(replication["tombstones"].is_array());
    assert!(
        doc.get("cluster_replication_cursors").is_none(),
        "the cursor rows never enter the document"
    );
    let mut column_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for table in &tables {
        let object = dumped_object(&doc, table)
            .as_object()
            .unwrap_or_else(|| panic!("{table}: the dumped value is an object"));
        let dumped_keys: BTreeSet<String> = object.keys().cloned().collect();
        let columns = schema_columns(&db_path(&dir), table);
        if table == "ride_plans" {
            // `plan` carries the ride_plan_blocks rows as its `blocks` array;
            // every other key is the ride_plans row's own column.
            let block_keys: BTreeSet<String> = object["blocks"][0]
                .as_object()
                .expect("the plan's blocks are objects")
                .keys()
                .cloned()
                .collect();
            assert_eq!(
                block_keys,
                schema_columns(&db_path(&dir), "ride_plan_blocks"),
                "ride_plan_blocks: every column of the table is a block field"
            );
            let plan_keys: BTreeSet<String> = dumped_keys
                .iter()
                .filter(|key| key.as_str() != "blocks")
                .cloned()
                .collect();
            assert_eq!(
                plan_keys, columns,
                "ride_plans: the plan carries every column of the table and nothing else"
            );
        } else {
            assert_eq!(
                dumped_keys, columns,
                "{table}: the dump carries every column of the table and nothing else"
            );
        }
        column_map.insert(table.clone(), dumped_keys);
    }

    // Spot checks of the seeded values: settings with max HR and retention,
    // the rich ride's plan checksum and max-HR source, the finalisation, the
    // merge row, the tombstone and the raw template text.
    let settings = &doc["settings"];
    assert_eq!(settings["ftp_w"], json!(250));
    assert_eq!(settings["max_hr_bpm"], json!(185));
    assert_eq!(settings["max_hr_source"], json!("measured"));
    assert_eq!(settings["retention_policy"], json!("months12"));
    assert_eq!(settings["athlete_name"], json!("Ada Lovelace"));
    assert_eq!(settings["ftp_is_default"], json!(false));
    assert_eq!(settings["audio_notice"], json!(true));

    assert_eq!(doc["source_priority"][0]["metric"], json!("power"));
    assert_eq!(doc["source_priority"][0]["device_id"], json!("kickr"));
    assert_eq!(doc["source_priority"][0]["rank"], json!(0));
    assert_eq!(doc["source_priority"][1]["rank"], json!(1));
    assert_eq!(doc["remembered_devices"][0]["device_id"], json!("kickr"));
    assert_eq!(doc["remembered_devices"][0]["role"], json!("control"));
    assert_eq!(doc["trainer_gear_watts"][0]["device_id"], json!("kickr"));
    assert_eq!(doc["trainer_gear_watts"][0]["gear"], json!(2));
    assert_eq!(doc["trainer_gear_watts"][0]["watts"], json!(150));
    assert_eq!(doc["library_seed"], json!({ "id": 1 }));
    let seeded_starters: Vec<&str> = doc["library_seed_starters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["starter_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        seeded_starters,
        vec![
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride",
            "starter-vo2max-30-15",
        ],
        "the starter-seed ledger is ordered by starter_id"
    );
    assert_eq!(doc["last_ridden"]["workout_id"], json!("own-threshold"));
    let planned_dates: Vec<&str> = doc["planned_entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["planned_on"].as_str().unwrap())
        .collect();
    assert_eq!(
        planned_dates,
        vec!["2026-12-19", "2026-12-20"],
        "planned entries are ordered by date"
    );

    let rich = doc["rides"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ride| ride["header"]["ride_id"] == "ride-rich")
        .unwrap();
    assert_eq!(
        rich["header"]["plan_checksum"],
        json!(rich["plan"]["plan_checksum"]),
        "the header names the executed plan's checksum"
    );
    assert!(
        rich["header"]["plan_checksum"]
            .as_str()
            .unwrap()
            .starts_with("fnv1a64:")
    );
    assert_eq!(rich["header"]["max_hr_source"], json!("measured"));
    assert_eq!(rich["header"]["max_hr_bpm"], json!(185));
    assert_eq!(rich["header"]["free_ride"], json!(false));
    assert_eq!(rich["devices"].as_array().unwrap().len(), 2);
    assert!(!rich["device_roles"].as_array().unwrap().is_empty());
    assert_eq!(rich["interventions"].as_array().unwrap().len(), 2);
    assert_eq!(rich["samples"].as_array().unwrap().len(), 4);
    assert_eq!(rich["gaps"].as_array().unwrap().len(), 1);
    assert_eq!(rich["connection_log"].as_array().unwrap().len(), 1);
    assert!(rich["plan"]["blocks"].as_array().unwrap().len() >= 2);
    assert!(
        rich["finalisation"]["content_hash"]
            .as_str()
            .unwrap()
            .starts_with("fnv1a64:")
    );
    assert_eq!(
        rich["hr_zone_times"].as_array().unwrap().len(),
        5,
        "max HR 185 seeds the five HR-zone time rows"
    );
    let zone_indices: Vec<i64> = rich["hr_zone_times"]
        .as_array()
        .unwrap()
        .iter()
        .map(|zone| zone["zone_index"].as_i64().unwrap())
        .collect();
    assert_eq!(zone_indices, vec![1, 2, 3, 4, 5]);

    // The merged ride stays a complete record; the merge row names both.
    assert!(
        doc["rides"]
            .as_array()
            .unwrap()
            .iter()
            .any(|ride| ride["header"]["ride_id"] == "ride-dup")
    );
    assert_eq!(doc["ride_merges"].as_array().unwrap().len(), 1);
    assert_eq!(doc["ride_merges"][0]["ride_id"], json!("ride-dup"));
    assert_eq!(doc["ride_merges"][0]["merged_into"], json!("ride-rich"));
    assert_eq!(
        doc["ride_merges"][0]["merged_at_ms"],
        json!(1_800_000_000_000u64 - 1_000)
    );

    // The deleted ride's rows are gone; its tombstone is in the dump.
    assert!(
        !doc["rides"]
            .as_array()
            .unwrap()
            .iter()
            .any(|ride| ride["header"]["ride_id"] == "ride-deleted")
    );
    assert_eq!(doc["ride_deletions"].as_array().unwrap().len(), 1);
    assert_eq!(doc["ride_deletions"][0]["ride_id"], json!("ride-deleted"));
    assert_eq!(doc["ride_deletions"][0]["reason"], json!("retention"));
    assert!(
        doc["ride_deletions"][0]["content_hash"]
            .as_str()
            .unwrap()
            .starts_with("fnv1a64:")
    );

    // Format 2 (BE-71): the sync sections carry the seeded rows in their
    // documented order and types, and no key material anywhere in the text.
    assert_eq!(doc["sync_switches"].as_array().unwrap().len(), 1);
    assert_eq!(doc["sync_switches"][0]["destination"], json!("intervals"));
    assert_eq!(doc["sync_switches"][0]["metadata"], json!(false));
    assert_eq!(doc["sync_switches"][0]["planned_workouts"], json!(false));
    assert_eq!(doc["sync_switches"][0]["template_library"], json!(false));
    assert_eq!(
        doc["sync_switches"][0]["ride_upload"],
        json!(true),
        "the 0/1 flags are JSON booleans; ride_upload was switched on"
    );

    assert_eq!(doc["sync_field_mapping"].as_array().unwrap().len(), 1);
    assert_eq!(
        doc["sync_field_mapping"][0]["destination"],
        json!("intervals")
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["name_source"],
        json!("Ride title")
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["name_enabled"],
        json!(false),
        "the name field was opted out"
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["description_source"],
        json!("Ride notes")
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["description_enabled"],
        json!(true),
        "the description field was opted in"
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["privacy_source"],
        json!("Private")
    );
    assert_eq!(doc["sync_field_mapping"][0]["privacy_enabled"], json!(true));
    assert_eq!(
        doc["sync_field_mapping"][0]["sport_type_source"],
        json!("Ride")
    );
    assert_eq!(
        doc["sync_field_mapping"][0]["sport_type_enabled"],
        json!(true)
    );

    assert_eq!(doc["sync_queue"].as_array().unwrap().len(), 1);
    assert_eq!(doc["sync_queue"][0]["ride_id"], json!("ride-rich"));
    assert_eq!(doc["sync_queue"][0]["destination"], json!("intervals"));
    assert_eq!(doc["sync_queue"][0]["state"], json!("queued"));
    assert_eq!(doc["sync_queue"][0]["attempts"], json!(0));
    assert_eq!(doc["sync_queue"][0]["next_attempt_at_ms"], json!(null));
    assert_eq!(
        doc["sync_queue"][0]["content_hash"], rich["finalisation"]["content_hash"],
        "the queue row carries the content hash of the ride it queues"
    );

    let states = doc["ride_sync_state"].as_array().unwrap();
    assert_eq!(states.len(), 2, "the queued ride and the conflicted one");
    assert_eq!(states[0]["ride_id"], json!("ride-dup"));
    assert_eq!(states[0]["state"], json!("conflict"));
    assert_eq!(states[0]["remote_missing"], json!(false));
    assert_eq!(states[0]["remote_id"], json!(null));
    assert_eq!(states[0]["http_status"], json!(null));
    assert_eq!(states[0]["error_text"], json!(null));
    assert_eq!(states[1]["ride_id"], json!("ride-rich"));
    assert_eq!(states[1]["state"], json!("queued"));

    assert_eq!(doc["ride_sync_conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(doc["ride_sync_conflicts"][0]["ride_id"], json!("ride-dup"));
    assert_eq!(
        doc["ride_sync_conflicts"][0]["reason"],
        json!("remoteEdited")
    );
    assert_eq!(doc["ride_sync_conflicts"][0]["resolved_at_ms"], json!(null));
    assert_eq!(doc["ride_sync_conflicts"][0]["resolution"], json!(null));

    assert_eq!(
        doc["ride_sync_conflict_fields"].as_array().unwrap().len(),
        1
    );
    assert_eq!(doc["ride_sync_conflict_fields"][0]["field"], json!("name"));
    assert_eq!(
        doc["ride_sync_conflict_fields"][0]["local_value"],
        json!("Sweet Spot 60")
    );
    assert_eq!(
        doc["ride_sync_conflict_fields"][0]["remote_value"],
        json!("Sweet Spot")
    );

    assert_eq!(doc["sync_audit_log"].as_array().unwrap().len(), 1);
    assert_eq!(doc["sync_audit_log"][0]["id"], json!(1));
    assert_eq!(doc["sync_audit_log"][0]["ride_id"], json!("ride-rich"));
    assert_eq!(doc["sync_audit_log"][0]["category"], json!("rideUpload"));
    assert_eq!(doc["sync_audit_log"][0]["event"], json!("upload"));
    assert_eq!(doc["sync_audit_log"][0]["outcome"], json!("uploaded"));
    assert_eq!(doc["sync_audit_log"][0]["http_status"], json!(200));
    assert_eq!(doc["sync_audit_log"][0]["error_text"], json!(null));
    assert_eq!(doc["sync_audit_log"][0]["actor"], json!("automatic"));

    assert_eq!(doc["sync_credentials"].as_array().unwrap().len(), 1);
    assert_eq!(
        doc["sync_credentials"][0]["destination"],
        json!("intervals")
    );
    assert_eq!(
        doc["sync_credentials"][0]["secret_ref"],
        json!(CREDENTIAL_REFERENCE)
    );
    assert_eq!(doc["sync_credentials"][0]["last_four"], json!("real"));
    assert_eq!(doc["sync_credentials"][0]["state"], json!("saved"));

    assert_eq!(doc["sync_remote_checks"].as_array().unwrap().len(), 1);
    assert_eq!(
        doc["sync_remote_checks"][0]["destination"],
        json!("intervals")
    );
    assert_eq!(
        doc["sync_remote_checks"][0]["last_checked_at_ms"],
        json!(1_800_000_000_000i64 - 2_000)
    );

    // No key material in the document: the key was saved into
    // `InMemorySecrets` beside the credential record and never reaches the
    // store or the dump.
    assert!(
        !dump.contains(DUMMY_KEY),
        "the full-store document carries no key material"
    );
    assert!(
        !doc["sync_credentials"].to_string().contains(DUMMY_KEY),
        "the credential section names the reference and the last four only"
    );
    let credential_keys: BTreeSet<&str> = doc["sync_credentials"][0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert!(credential_keys.contains("secret_ref"));
    assert!(credential_keys.contains("last_four"));
    assert_eq!(
        credential_keys.len(),
        5,
        "only the record's own five columns: no key column exists to dump"
    );

    // Templates: the six files (five starters + the own file), raw text,
    // sorted by file name.
    let templates = doc["templates"].as_array().unwrap();
    assert_eq!(templates.len(), 6);
    let names: Vec<&str> = templates
        .iter()
        .map(|template| template["file_name"].as_str().unwrap())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "templates are ordered by file name");
    let own = templates
        .iter()
        .find(|template| template["file_name"] == "own-threshold.json")
        .expect("the own template file is dumped");
    assert_eq!(
        own["content"],
        json!(OWN_TEMPLATE),
        "the template file is carried byte-for-byte as raw text"
    );
    assert_eq!(
        column_map.get("settings").unwrap().len(),
        12,
        "the settings section names all twelve columns"
    );
    // BE-79: the first-run flag is operational and stays out of the document
    // (no section and no field invented for it — format 2 is unchanged).
    assert!(
        !dump.contains("first_run_done") && !dump.contains("setup_state"),
        "the per-installation first-run flag is excluded by rule (§9.2)"
    );
    for key in doc.as_object().unwrap().keys() {
        assert_ne!(key, "setup_state", "no setup_state section in format 2");
        assert_ne!(key, "cluster_self", "no cluster_self section in format 2");
        assert_ne!(key, "cluster_peers", "no cluster_peers section in format 2");
    }
}

/// Cluster-Sync-MVP (plan §5.4): the device-local cluster identity and trust
/// are excluded by rule (§9.2). A store carrying cluster rows still dumps as
/// format 2 with no cluster section and byte-for-byte the same document as
/// the same store without them — a restore never clones a device identity and
/// never imports pins.
#[test]
fn cluster_rows_are_device_local_and_never_enter_the_dump() {
    let (_dir, mut store, folder, _secrets) = seeded_fixture("cluster-exclusion");
    let before = FullStoreExport::new(&store, &folder)
        .export_store()
        .unwrap();

    use sb_ports::{
        ClusterPlatform, ClusterTrustStorePort, RefusalReason, RefusedPeer, ThisDevice, TrustedPeer,
    };
    store
        .save_self_identity(&ThisDevice {
            id: "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c".to_string(),
            short_id: "8f3c".to_string(),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            transport: sb_ports::ClusterTransportKind::Unknown,
        })
        .unwrap();
    store
        .save_certificate(
            "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n",
            &"ab".repeat(32),
        )
        .unwrap();
    store
        .upsert_paired(&TrustedPeer {
            device_id: "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41".to_string(),
            name: "Pixel 8".to_string(),
            platform: ClusterPlatform::Phone,
            cert_fingerprint: "cd".repeat(32),
            cert_pem: "-----BEGIN CERTIFICATE-----\nBBBB\n-----END CERTIFICATE-----\n".to_string(),
            paired_at_ms: 1_798_342_697_000,
        })
        .unwrap();
    store
        .upsert_refused(&RefusedPeer {
            device_id: "b2c3d4e5f60718293a4b5c6d7e8f9a0b".to_string(),
            name: "ThinkPad".to_string(),
            platform: ClusterPlatform::Laptop,
            asked_at_ms: 1_798_340_000_000,
            reason: RefusalReason::NotInTrustList,
        })
        .unwrap();

    let after = FullStoreExport::new(&store, &folder)
        .export_store()
        .unwrap();
    assert_eq!(
        before, after,
        "cluster rows change nothing in the document — they are excluded by rule"
    );
    let doc: Value = serde_json::from_str(&after).unwrap();
    assert_eq!(doc["format_version"], json!(3));
    for key in doc.as_object().unwrap().keys() {
        assert!(
            !key.starts_with("cluster_") || key == "cluster_replication",
            "no cluster section besides the replication one: {key}"
        );
    }
    // The replication section carries no row: the peers, the cursor and the
    // replaced-value rows are device-local (the last two never enter the
    // document at all, §9.2).
    assert_eq!(
        doc["cluster_replication"],
        json!({"meta": [], "tombstones": []}),
        "trust rows create no replication meta row"
    );
    for needle in [
        "cluster_self",
        "cluster_peers",
        "9c1f2a3b4c5d6e7f8091a2b3c4d5e8f3c",
        "a41f2a3b4c5d6e7f8091a2b3c4d5e9a41",
        "LP-XPS 15",
        "Pixel 8",
    ] {
        assert!(
            !after.contains(needle),
            "the dump never carries the cluster identity or trust: {needle}"
        );
    }
}

/// BE-43, DATA-12: deterministic output — two dumps of the same store and a
/// dump after reopening the store and the folder yield the same bytes.
/// Reading the dump changes nothing.
#[test]
fn the_dump_is_byte_identical_for_the_same_store() {
    let (dir, store, folder, _secrets) = seeded_fixture("deterministic");
    let first = {
        let export = FullStoreExport::new(&store, &folder);
        let first = export.export_store().unwrap();
        let second = export.export_store().unwrap();
        assert_eq!(first, second, "two dumps are byte-identical");
        assert!(first.ends_with('\n'));

        // Reading the dump wrote nothing: the store still knows its rides.
        assert!(store.read_record(&ride_id("ride-rich")).unwrap().is_some());
        assert!(
            store
                .read_record(&ride_id("ride-deleted"))
                .unwrap()
                .is_none()
        );
        first
    };

    // Reopening the database and the folder yields the same bytes.
    drop(folder);
    drop(store);
    let reopened = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let reopened_folder = TemplateFolder::open_in_data_dir(dir.dir(), &reopened).unwrap();
    let after_reopen = FullStoreExport::new(&reopened, &reopened_folder)
        .export_store()
        .unwrap();
    assert_eq!(first, after_reopen, "the same store yields the same bytes");
}

/// BE-43, DATA-12: an empty store produces a valid document with every
/// section present — fresh-store settings, empty arrays, `null` one-row
/// values — and a missing template folder dumps as an empty list.
#[test]
fn an_empty_store_produces_a_valid_document() {
    let dir = TempDir::new("empty");
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    // The fresh store seeded the five starter files and the seed marker.
    let seeded = FullStoreExport::new(&store, &folder)
        .export_store()
        .unwrap();
    let doc: Value = serde_json::from_str(&seeded).unwrap();
    assert_eq!(doc["library_seed"], json!({ "id": 1 }));
    assert_eq!(
        doc["library_seed_starters"].as_array().unwrap().len(),
        5,
        "the fresh store records all five starter identities"
    );
    assert_eq!(doc["templates"].as_array().unwrap().len(), 5);
    assert_eq!(doc["rides"], json!([]));
    assert_eq!(doc["ride_merges"], json!([]));
    assert_eq!(doc["ride_deletions"], json!([]));
    assert_eq!(doc["planned_entries"], json!([]));
    assert_eq!(doc["source_priority"], json!([]));
    assert_eq!(doc["remembered_devices"], json!([]));
    assert_eq!(doc["trainer_gear_watts"], json!([]));
    assert_eq!(doc["last_ridden"], json!(null));
    assert_eq!(doc["format_version"], json!(3));
    for section in SYNC_SECTIONS {
        assert_eq!(
            doc[section],
            json!([]),
            "a store with no sync row dumps {section} as an empty array"
        );
    }
    for section in ATHLETE_VALUE_SECTIONS {
        assert_eq!(
            doc[section],
            json!([]),
            "a store with no athlete-value row dumps {section} as an empty array"
        );
    }

    // Strip the seeded library and the folder: the empty state of §10 of the
    // format doc.
    std::fs::remove_dir_all(dir.dir().join("workouts")).unwrap();
    let raw = Connection::open(db_path(&dir)).unwrap();
    raw.execute("DELETE FROM library_seed", []).unwrap();
    raw.execute("DELETE FROM library_seed_starters", [])
        .unwrap();
    drop(raw);
    let empty = FullStoreExport::new(&store, &folder)
        .export_store()
        .unwrap();
    let empty_doc: Value = serde_json::from_str(&empty).unwrap();
    let expected = json!({
        "format_version": 3,
        "cluster_replication": {"meta": [], "tombstones": []},
        "last_ridden": null,
        "library_seed": null,
        "library_seed_starters": [],
        "planned_entries": [],
        "remembered_devices": [],
        "ride_deletions": [],
        "ride_merges": [],
        "ride_sync_conflict_fields": [],
        "ride_sync_conflicts": [],
        "ride_sync_state": [],
        "rides": [],
        "settings": {
            "athlete_name": "",
            "audio_countdown": true,
            "audio_notice": true,
            "audio_workout_end": true,
            "control_mode": "erg",
            "ftp_is_default": true,
            "ftp_w": 200,
            "id": 1,
            "max_hr_bpm": null,
            "max_hr_source": null,
            "retention_policy": "keepForever",
            "start_scale_n": 0
        },
        "source_priority": [],
        "sync_audit_log": [],
        "sync_credentials": [],
        "sync_field_mapping": [],
        "sync_queue": [],
        "sync_remote_checks": [],
        "sync_switches": [],
        "import_audit": [],
        "import_state": [],
        "sync_athlete_values": [],
        "sync_athlete_value_proposals": [],
        "templates": [],
        "trainer_gear_watts": []
    });
    assert_eq!(
        empty_doc, expected,
        "the empty store matches the doc example"
    );
}

// --- format 2: the sync sections and the format doc (BE-71) ---------------- #

/// The format doc's text as committed beside the crate.
fn format_doc() -> String {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/architecture/full-store-export.md");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read the format doc {}: {error}", path.display()))
}

/// The markdown section that starts at the first heading line containing
/// `heading`, up to the next heading of the same or a higher level.
fn doc_section(doc: &str, heading: &str) -> String {
    let lines: Vec<&str> = doc.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.starts_with('#') && line.contains(heading))
        .unwrap_or_else(|| panic!("the format doc has a heading naming {heading}"));
    let level = lines[start].chars().take_while(|ch| *ch == '#').count();
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, line)| {
            line.starts_with('#') && line.chars().take_while(|ch| *ch == '#').count() <= level
        })
        .map(|(index, _)| index)
        .unwrap_or(lines.len());
    lines[start..end].join("\n")
}

/// The first backticked name in the first cell of every row of the first
/// markdown table of `section` — the documented field list.
fn doc_table_fields(section: &str) -> BTreeSet<String> {
    let mut fields = BTreeSet::new();
    let mut in_table = false;
    for line in section.lines() {
        if !line.starts_with('|') {
            if in_table {
                break;
            }
            continue;
        }
        in_table = true;
        let Some(cell) = line.split('|').nth(1) else {
            continue;
        };
        let cell = cell.trim();
        if let Some(rest) = cell.strip_prefix('`')
            && let Some(name) = rest.split('`').next()
        {
            fields.insert(name.to_string());
        }
    }
    fields
}

/// BE-71, DATA-12: the format doc's field list matches the document — the
/// top-level table names exactly the document's keys, every sync section's
/// table names exactly its fields, and the doc records v1, v2, the refusal
/// rule, the exclusion rule and the restored-reference rule.
#[test]
fn the_format_doc_lists_every_section_and_field_of_the_document() {
    let (_dir, store, folder, _secrets) = seeded_fixture("doc-match");
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");
    let doc: Value = serde_json::from_str(&dump).unwrap();
    let text = format_doc();

    // §3's top-level table names exactly the keys the document carries.
    let document_keys: BTreeSet<String> = doc
        .as_object()
        .expect("the document is an object")
        .keys()
        .cloned()
        .collect();
    let documented_keys = doc_table_fields(&doc_section(&text, "## 3."));
    assert_eq!(
        documented_keys, document_keys,
        "the doc's top-level table matches the document's keys"
    );
    for section in SYNC_SECTIONS {
        assert!(
            document_keys.contains(section),
            "the document carries the {section} section"
        );
    }

    // Every sync section's field table names exactly the fields the document
    // emits for that section.
    for section in SYNC_SECTIONS.iter().chain(ATHLETE_VALUE_SECTIONS.iter()) {
        let block = doc_section(&text, &format!("`{section}`"));
        let documented = doc_table_fields(&block);
        let dumped: BTreeSet<String> = doc[*section][0]
            .as_object()
            .unwrap_or_else(|| panic!("{section}: the dumped row is an object"))
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            documented, dumped,
            "{section}: the doc's field table matches the dumped fields"
        );
    }

    // The version table records v1 and v2, the refusal rule names a newer
    // version, the exclusion rule names the operational rows and the OS
    // keystore, and the restored-reference rule is stated.
    let versioning = doc_section(&text, "## 9.");
    assert!(versioning.contains("| `1` |"), "{versioning}");
    assert!(versioning.contains("| `2` |"), "{versioning}");
    assert!(
        versioning.contains("refuses a version it does not know"),
        "the refusal rule is written"
    );
    assert!(
        versioning.contains("newer than the reader's own"),
        "the refusal rule names a newer version"
    );
    assert!(
        versioning.contains("schema_history"),
        "the exclusion rule names the operational rows"
    );
    assert!(
        versioning.contains("keystore"),
        "the exclusion rule names the OS keystore"
    );
    assert!(
        versioning.contains("cluster_self") && versioning.contains("cluster_peers"),
        "the exclusion rule names the device-local cluster identity and trust"
    );
    assert!(
        versioning.contains("neither clone a device identity nor import pins"),
        "the cluster exclusion states why identity and trust are device-local"
    );
    assert!(
        versioning.contains("restored credential reference without its key"),
        "the rule for a restored credential reference without its key is stated"
    );
    assert!(
        versioning.contains("missing key"),
        "the restored reference reads as a missing key"
    );
}

/// BE-71, DATA-12/DATA-10: format_version is 2, and a v1 document is not
/// silently relabelled — the number on a document is its identity; the writer
/// emits 2 and a v1 document stays 1 (its shape has no sync section).
#[test]
fn format_version_is_two_and_a_v1_document_is_not_relabelled() {
    assert_eq!(FULL_STORE_FORMAT_VERSION, 3);

    let (_dir, store, folder, _secrets) = seeded_fixture("version");
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");
    let doc: Value = serde_json::from_str(&dump).unwrap();
    assert_eq!(doc["format_version"], json!(3));

    // A v1 document is v1's shape: format_version 1 and no sync section. It
    // parses back under its own number, which is not the writer's 2 — nothing
    // reads it as 2 or relabels it.
    let mut v1 = doc.clone();
    let object = v1.as_object_mut().unwrap();
    for section in SYNC_SECTIONS {
        object.remove(section).expect("the v2 section is removed");
    }
    object.insert("format_version".to_string(), json!(1));
    let parsed: Value = serde_json::from_str(&serde_json::to_string(&v1).unwrap()).unwrap();
    assert_eq!(parsed["format_version"], json!(1));
    assert_ne!(parsed["format_version"], json!(FULL_STORE_FORMAT_VERSION));
    for section in SYNC_SECTIONS {
        assert!(
            parsed.get(section).is_none(),
            "a v1 document has no {section} section"
        );
    }

    // The writer's own document still carries 2 and every sync section: the
    // version number and the shape travel together.
    assert_eq!(doc["format_version"], json!(3));
    for section in SYNC_SECTIONS {
        assert!(doc.get(section).is_some());
    }
}

/// BE-71, DATA-12: a store at v1's shape — v1 records only, no sync row —
/// dumps as valid format 2 with all eight sync sections empty.
#[test]
fn a_store_at_v1_shape_dumps_valid_v2_with_empty_sync_sections() {
    let dir = TempDir::new("v1-shape");
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    seed_free(
        &mut store,
        &header("ride-only", 1_800_000_000_000u64, &["kickr"]),
        60_000,
    );
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");
    let doc: Value = serde_json::from_str(&dump).expect("valid JSON");
    assert_eq!(doc["format_version"], json!(3));
    assert_eq!(doc["rides"].as_array().unwrap().len(), 1);
    for section in SYNC_SECTIONS {
        assert_eq!(
            doc[section],
            json!([]),
            "the v1-shape store has no {section} row"
        );
    }
}
