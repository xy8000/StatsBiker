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
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    WorkoutTemplate, build_plan, starter_templates,
};
use sb_ports::{
    DeletionReason, DuplicatesPort, FULL_STORE_FORMAT_VERSION, PlannedEntry, PlannedEntryPort,
    RememberedDevice, RememberedDevicesPort, RetentionPolicy, RetentionPort, RideLogPort,
    SettingsPatch, SettingsPort, StoreExportPort, TrainerGearWattsPort,
};
use serde_json::{Value, json};

const DAY_MS: u64 = 86_400_000;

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
/// ride deleted through the confirmed path, and an own template file beside
/// the five starters.
fn seeded_fixture(tag: &str) -> (TempDir, SqliteStore, TemplateFolder) {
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
    seed_rich(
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

    (dir, store, folder)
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
        other => panic!("table {other} has no documented section"),
    }
}

/// BE-43, DATA-12: one record of every kind is seeded; the document contains
/// every table and every column of the schema and of the format doc and parses
/// back through a JSON parser.
#[test]
fn the_dump_contains_every_table_and_every_column_and_parses_back() {
    let (dir, store, folder) = seeded_fixture("every-table");
    let dump = FullStoreExport::new(&store, &folder)
        .export_store()
        .expect("the dump succeeds");

    // The document is valid JSON and carries the format version.
    let doc: Value = serde_json::from_str(&dump).expect("the dump parses back as JSON");
    assert_eq!(doc["format_version"], json!(FULL_STORE_FORMAT_VERSION));
    assert_eq!(doc["format_version"], json!(1));

    // Every stored table of the schema appears in exactly one documented
    // section and every column of that table is a field of the dumped object.
    // The sync tables are the exception until BE-71 raises the document to
    // format_version 2 with the sync sections (D-V4-13): v1 covers migrations
    // 1–19 and the v0.4 sync migrations (20: `sync_switches`, BE-53; 21:
    // `sync_queue`, `ride_sync_state`, `sync_audit_log`, BE-58; 22:
    // `sync_credentials`, BE-61; 23: `ride_sync_conflicts`,
    // `ride_sync_conflict_fields`, BE-65; 25: `sync_remote_checks`, BE-65
    // follow-up) are deliberately excluded until that bump.
    let tables: BTreeSet<String> = schema_tables(&db_path(&dir))
        .into_iter()
        .filter(|table| {
            !matches!(
                table.as_str(),
                "sync_switches"
                    | "sync_queue"
                    | "ride_sync_state"
                    | "sync_audit_log"
                    | "sync_credentials"
                    | "ride_sync_conflicts"
                    | "ride_sync_conflict_fields"
                    | "sync_remote_checks"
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
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(
        tables, expected,
        "the fixture covers every table of the migration-18 schema"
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
}

/// BE-43, DATA-12: deterministic output — two dumps of the same store and a
/// dump after reopening the store and the folder yield the same bytes.
/// Reading the dump changes nothing.
#[test]
fn the_dump_is_byte_identical_for_the_same_store() {
    let (dir, store, folder) = seeded_fixture("deterministic");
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

    // Strip the seeded library and the folder: the empty state of §9 of the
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
        "format_version": 1,
        "last_ridden": null,
        "library_seed": null,
        "library_seed_starters": [],
        "planned_entries": [],
        "remembered_devices": [],
        "ride_deletions": [],
        "ride_merges": [],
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
        "trainer_gear_watts": [],
        "templates": []
    });
    assert_eq!(
        empty_doc, expected,
        "the empty store matches the doc example"
    );
}
