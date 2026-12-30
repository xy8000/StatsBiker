//! BE-23 — the template folder against a real directory (WKT-01, WKT-02,
//! WKT-13, WKT-24; Q21 = a, Q22 = a).
//!
//! These tests run the adapter on a temporary `<data-dir>/workouts/` beside a
//! real SQLite store: the five seeds are written once and load as ordinary
//! templates equal to the built-in set, every §8.2 failure kind is counted and
//! never hides the rest of the library, a file is a template without an import
//! step, and deleting a file removes it without touching a stored ride.

use std::path::{Path, PathBuf};

use sb_adapter_store::{STARTER_SEEDS, SqliteStore, TemplateFolder, WORKOUTS_DIR_NAME};
use sb_domain::{
    ControlMode, DeviceId, Metric, Millis, PlanChecksum, RideHeader, RideId, Sample, SourceId,
    StartModeSource, Watt, starter_templates,
};
use sb_ports::{LibrarySourcePort, RideLogPort};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-templates-{tag}-{}-{}",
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

    fn workouts(&self) -> PathBuf {
        self.0.join(WORKOUTS_DIR_NAME)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(dir: &Path, file_name: &str, contents: &str) {
    std::fs::write(dir.join(file_name), contents).expect("the test writes into its temp folder");
}

/// A valid user template that is not one of the starters.
const OWN_TEMPLATE: &str = r#"{
    "version": 1,
    "name": "My Threshold 4 x 8",
    "description": "Four eight-minute threshold blocks.",
    "sport": "bike",
    "segments": [
        { "type": "warmup", "label": "Warm-up", "duration_s": 600,
          "target": { "kind": "ramp", "from": "50%", "to": "70%" }, "cadence_rpm": 90 },
        { "label": "Threshold", "repeat": 4,
          "block": [ { "type": "work", "label": "Work", "duration_s": 480,
                       "target": { "kind": "power", "value": 100 } } ],
          "between": { "type": "recovery", "label": "Recovery", "duration_s": 240,
                       "target": { "kind": "power", "value": "55%" } } },
        { "type": "cooldown", "label": "Cool-down", "duration_s": 360,
          "target": { "kind": "power", "value": "50%" } }
    ]
}"#;

#[test]
fn a_fresh_data_dir_writes_the_five_starters_as_ordinary_native_files() {
    let dir = TempDir::new("seed");
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    assert_eq!(folder.dir(), dir.workouts().as_path());
    let load = folder.load().unwrap();
    assert_eq!(
        load.loaded(),
        5,
        "WKT-24: every slot covered, the 60 with two"
    );
    assert_eq!(load.failed, 0);
    assert_eq!(load.attempted(), 5);

    // The seeded files load as ordinary templates equal to the built-in set
    // (WKT-24): same ids, same names, same blocks, slot order 30/60/60/90/120.
    assert_eq!(
        load.templates,
        starter_templates(),
        "the folder library is the built-in starter set, field for field"
    );
    let slots: Vec<u16> = load
        .templates
        .iter()
        .map(|template| template.slot_minutes.unwrap())
        .collect();
    assert_eq!(slots, vec![30, 60, 60, 90, 120]);

    // Each template is a file named after its id: the stem is the identity.
    for (file_name, _contents) in STARTER_SEEDS {
        assert!(
            dir.workouts().join(file_name).is_file(),
            "{file_name} sits in <data-dir>/workouts/"
        );
    }
    for template in &load.templates {
        assert!(
            dir.workouts()
                .join(format!("{}.json", template.id))
                .is_file(),
            "{} has its own native file",
            template.id
        );
    }

    // #335: the five seeded identities are recorded in the ledger and the
    // legacy marker row is still written (format-1 `library_seed`).
    assert_eq!(ledger(&dir).len(), 5);
    let raw =
        rusqlite::Connection::open(dir.dir().join(sb_adapter_store::DATABASE_FILE_NAME)).unwrap();
    let marker: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM library_seed WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(marker, 1, "library_seed.id = 1 records the seeding");
}

#[test]
fn the_second_open_does_not_seed_again_and_a_deleted_starter_stays_deleted() {
    let dir = TempDir::new("deleted-seed");
    {
        let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
        TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    }

    let removed = dir.workouts().join("starter-sweet-spot-3x20.json");
    std::fs::remove_file(&removed).unwrap();

    // Reopening on the same store (the seed marker row is there) never
    // recreates the file (WKT-01, Q22 = a).
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    assert!(
        !removed.exists(),
        "a deleted starter is not restored on the next open"
    );
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 4);
    assert_eq!(load.failed, 0);
    assert!(
        load.templates
            .iter()
            .all(|template| template.id.as_str() != "starter-sweet-spot-3x20")
    );
    assert_eq!(
        load.templates
            .iter()
            .map(|template| template.slot_minutes.unwrap())
            .collect::<Vec<_>>(),
        vec![30, 60, 60, 120],
    );

    // A *fresh* store seeds again: the marker lives in the store, not in the
    // folder (Q22 = a: "a fresh store").
    let fresh = TempDir::new("fresh-store");
    let store = SqliteStore::open_in_data_dir(fresh.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(fresh.dir(), &store).unwrap();
    assert_eq!(folder.load().unwrap().loaded(), 5);
}

#[test]
fn every_failure_kind_is_counted_and_the_rest_of_the_library_still_loads() {
    let dir = TempDir::new("failures");
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    // One file per §8.2 failure kind plus the version rule (WKT-02, WKT-13).
    let invalid: [(&str, &str); 12] = [
        (
            "bad-no-version.json",
            r#"{ "name": "No version", "sport": "bike",
                 "segments": [ { "type": "steady", "duration_s": 60,
                                 "target": { "kind": "power", "value": "70%" } } ] }"#,
        ),
        (
            "bad-unknown-version.json",
            r#"{ "version": 2, "name": "From the future", "sport": "bike",
                 "segments": [ { "type": "steady", "duration_s": 60,
                                 "target": { "kind": "power", "value": "70%" } } ] }"#,
        ),
        (
            "bad-unknown-field.json",
            r#"{ "version": 1, "name": "Extra field", "sport": "bike", "load": 62,
                 "segments": [ { "type": "steady", "duration_s": 60,
                                 "target": { "kind": "power", "value": "70%" } } ] }"#,
        ),
        (
            "bad-sport.json",
            r#"{ "version": 1, "name": "A run", "sport": "run",
                 "segments": [ { "type": "steady", "duration_s": 60,
                                 "target": { "kind": "power", "value": "70%" } } ] }"#,
        ),
        (
            "bad-name.json",
            r#"{ "version": 1, "name": "  ", "sport": "bike",
                 "segments": [ { "type": "steady", "duration_s": 60,
                                 "target": { "kind": "power", "value": "70%" } } ] }"#,
        ),
        (
            "bad-no-segments.json",
            r#"{ "version": 1, "name": "Empty", "sport": "bike", "segments": [] }"#,
        ),
        (
            "bad-two-repeat-groups.json",
            r#"{ "version": 1, "name": "Two groups", "sport": "bike",
                 "segments": [
                   { "label": "One", "repeat": 2,
                     "block": [ { "type": "work", "duration_s": 60,
                                  "target": { "kind": "power", "value": "90%" } } ] },
                   { "label": "Two", "repeat": 2,
                     "block": [ { "type": "work", "duration_s": 60,
                                  "target": { "kind": "power", "value": "90%" } } ] }
                 ] }"#,
        ),
        (
            "bad-duration.json",
            r#"{ "version": 1, "name": "Zero duration", "sport": "bike",
                 "segments": [ { "type": "steady", "duration_s": 0,
                                 "target": { "kind": "power", "value": "70%" } } ] }"#,
        ),
        (
            "bad-target.json",
            r#"{ "version": 1, "name": "Out of range", "sport": "bike",
                 "segments": [ { "type": "work", "duration_s": 60,
                                 "target": { "kind": "power", "value": "300%" } } ] }"#,
        ),
        (
            "bad-cadence.json",
            r#"{ "version": 1, "name": "Cadence 400", "sport": "bike",
                 "segments": [ { "type": "work", "duration_s": 60, "cadence_rpm": 250,
                                 "target": { "kind": "power", "value": "90%" } } ] }"#,
        ),
        (
            "bad-repeat-count.json",
            r#"{ "version": 1, "name": "Zero repeats", "sport": "bike",
                 "segments": [ { "label": "Set", "repeat": 0,
                                 "block": [ { "type": "work", "duration_s": 60,
                                              "target": { "kind": "power", "value": "90%" } } ] } ] }"#,
        ),
        ("bad-syntax.json", "{ not json at all"),
    ];
    for (file_name, contents) in invalid {
        write(&dir.workouts(), file_name, contents);
    }
    // A valid user template and a file that is not a template file at all.
    write(&dir.workouts(), "my-threshold-4x8.json", OWN_TEMPLATE);
    write(&dir.workouts(), "notes.txt", "not a template");

    let load = folder.load().unwrap();
    assert_eq!(
        load.failed,
        invalid.len() as u32,
        "WKT-13: every bad file is counted"
    );
    assert_eq!(
        load.loaded(),
        6,
        "the five seeds and the one valid own file"
    );
    assert_eq!(
        load.attempted(),
        load.loaded() + invalid.len() as u32,
        "loaded + failed is the number of template files attempted"
    );

    // The valid own template is in the library, under its file stem, and the
    // invalid files are not — and nothing hides the rest of the library.
    let own = load
        .templates
        .iter()
        .find(|template| template.id.as_str() == "my-threshold-4x8")
        .expect("a valid file appears without an import step (WKT-01)");
    assert_eq!(own.name, "My Threshold 4 x 8");
    assert!(!own.starter);
    assert_eq!(own.slot_minutes, None);
    // 600 + 4 * 480 + 3 * 240 (between is only between repetitions) + 360 = 3 600 s.
    assert_eq!(own.default_plan().unwrap().total_duration_s, 3_600);
    for (file_name, _) in invalid {
        let stem = file_name.trim_end_matches(".json");
        assert!(
            load.templates
                .iter()
                .all(|template| template.id.as_str() != stem),
            "{file_name} must not load"
        );
    }
    // The starters first by slot, then the athlete's own file.
    let ids: Vec<&str> = load.templates.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "starter-vo2max-30-15",
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride",
            "my-threshold-4x8",
        ]
    );
}

#[test]
fn a_valid_own_file_is_added_and_removed_without_touching_a_stored_ride() {
    let dir = TempDir::new("own-file");
    let mut store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    // A finished ride in the same data dir (the store the library lives
    // beside).
    let ride = RideId::new("ride-0001").unwrap();
    store
        .open_ride(
            &RideHeader::at_start(
                ride.clone(),
                1_766_000_000_000,
                Watt::new(250).unwrap(),
                0,
                ControlMode::Erg,
                StartModeSource::Carried,
            )
            .with_plan_checksum(PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap()),
        )
        .unwrap();
    store
        .append(
            &ride,
            &[Sample {
                seq: 1,
                at: Millis::from_millis(1_000),
                source: SourceId::new(DeviceId::new("kickr"), Metric::Power),
                power: Some(Watt::new(200).unwrap()),
                cadence_rpm: Some(90),
                heart_rate_bpm: None,
                speed_kmh: None,
            }],
        )
        .unwrap();
    store.finalise(&ride).unwrap();
    let before = store
        .read_record(&ride)
        .unwrap()
        .expect("the ride is stored");

    // Drop a file in: the template appears with no import step.
    write(&dir.workouts(), "my-threshold-4x8.json", OWN_TEMPLATE);
    let with_file = folder.load().unwrap();
    assert_eq!(with_file.loaded(), 6);
    assert!(
        with_file
            .templates
            .iter()
            .any(|t| t.id.as_str() == "my-threshold-4x8")
    );

    // Take the file out: the template is gone from the library and the ride
    // history is untouched (WKT-01).
    std::fs::remove_file(dir.workouts().join("my-threshold-4x8.json")).unwrap();
    let without_file = folder.load().unwrap();
    assert_eq!(without_file.loaded(), 5);
    assert!(
        without_file
            .templates
            .iter()
            .all(|t| t.id.as_str() != "my-threshold-4x8")
    );
    let after = store
        .read_record(&ride)
        .unwrap()
        .expect("the ride is still stored");
    assert_eq!(
        before, after,
        "removing a template file never touches ride history"
    );

    // The library itself never writes into the folder either: a read is a read.
    let mut names: Vec<String> = std::fs::read_dir(dir.workouts())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "starter-norwegian-4x4.json",
            "starter-over-under-3x12.json",
            "starter-sweet-spot-3x20.json",
            "starter-the-long-ride.json",
            "starter-vo2max-30-15.json",
        ]
    );
}

#[test]
fn a_folder_that_is_not_there_is_an_empty_library_not_an_error() {
    let dir = TempDir::new("missing-folder");
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    // Only the five seeds are there; remove the whole folder afterwards.
    let folder_path = folder.dir().to_path_buf();
    drop(store);
    std::fs::remove_dir_all(&folder_path).unwrap();
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 0);
    assert_eq!(load.failed, 0);
}

#[test]
fn subdirectories_inside_the_folder_are_not_template_files() {
    let dir = TempDir::new("subdir");
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    let nested = dir.workouts().join("archive");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("old.json"), OWN_TEMPLATE).unwrap();

    let load = folder.load().unwrap();
    assert_eq!(
        load.loaded(),
        5,
        "only the folder's own .json files are templates"
    );
    assert_eq!(load.failed, 0);
}

/// Migration 10 (BE-23): a database written before it keeps its ride record,
/// gains the one-row seed marker, and the first open after the upgrade seeds
/// the folder once — after which a deleted starter stays deleted.
#[test]
fn migration_10_adds_the_seed_marker_to_an_existing_store() {
    let dir = TempDir::new("mig10");
    let path = dir.dir().join(sb_adapter_store::DATABASE_FILE_NAME);
    let ride = RideId::new("ride-0001").unwrap();
    {
        let raw = rusqlite::Connection::open(&path).unwrap();
        raw.execute_batch(concat!(
            include_str!("../migrations/0001_settings.sql"),
            "\n",
            include_str!("../migrations/0002_ride_record.sql"),
            "\n",
            include_str!("../migrations/0003_intervention_step_count.sql"),
            "\n",
            include_str!("../migrations/0004_sample_speed.sql"),
            "\n",
            include_str!("../migrations/0005_source_priority_and_source_switch.sql"),
            "\n",
            include_str!("../migrations/0006_remembered_devices.sql"),
            "\n",
            include_str!("../migrations/0007_ride_gaps.sql"),
            "\n",
            include_str!("../migrations/0008_ride_connection_log.sql"),
            "\n",
            include_str!("../migrations/0009_ride_header_free_ride.sql"),
            "\n",
        ))
        .unwrap();
        raw.execute(
            "INSERT INTO ride_headers (ride_id, schema_version, started_at_ms, base_ftp_w, \
             start_scale_n, step_count, effective_ftp_w, zone_model, max_hr_bpm, start_mode, \
             start_mode_source) VALUES (?1, 1, 1766000000000, 250, 5, 0, 255, ?2, NULL, 'sim', \
             'override')",
            rusqlite::params![ride.as_str(), sb_domain::ZONE_MODEL],
        )
        .unwrap();
        raw.pragma_update(None, "user_version", 9).unwrap();
    }

    // Opening the store applies migration 10 and keeps the ride.
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let record = store
        .read_record(&ride)
        .unwrap()
        .expect("the ride survived the upgrade");

    // The first open writes the five starters once (the marker row was
    // absent in the migration-9 database) ...
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    assert_eq!(folder.load().unwrap().loaded(), 5);

    // ... and after that the seed never runs again.
    std::fs::remove_file(dir.workouts().join("starter-vo2max-30-15.json")).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    assert_eq!(folder.load().unwrap().loaded(), 4);
    assert_eq!(
        store.read_record(&ride).unwrap().unwrap(),
        record,
        "the library never touches the ride record"
    );
}

// --- #335: the starter-seed ledger across an upgrade (migration 27) --------

fn legacy_seeds() -> Vec<(&'static str, &'static str)> {
    STARTER_SEEDS
        .into_iter()
        .filter(|(file_name, _)| *file_name != "starter-norwegian-4x4.json")
        .collect()
}

/// The data directory a build before #285 (v0.1.0–v0.1.13) left behind:
/// schema version 26 (no `library_seed_starters` table yet), the legacy
/// `library_seed` marker row and whatever starter files are given.
fn legacy_store_at_26(dir: &TempDir, starter_files: &[(&str, &str)]) {
    drop(SqliteStore::open_in_data_dir(dir.dir()).unwrap());
    let raw =
        rusqlite::Connection::open(dir.dir().join(sb_adapter_store::DATABASE_FILE_NAME)).unwrap();
    raw.execute("DROP TABLE library_seed_starters", []).unwrap();
    raw.execute("DROP TABLE schema_history", []).unwrap();
    raw.execute("DROP TABLE setup_state", []).unwrap();
    raw.execute("DROP TABLE sync_field_mapping", []).unwrap();
    raw.execute("DROP TABLE cluster_replication_cursors", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_replication_tombstones", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_replication_meta", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_peers", []).unwrap();
    raw.execute("DROP TABLE cluster_self", []).unwrap();
    raw.execute("DROP TABLE cluster_session_permits", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_session_members", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_session_meta", []).unwrap();
    raw.execute("DROP TABLE cluster_link_state", []).unwrap();
    undo_import_provenance(&raw);
    raw.execute("INSERT OR IGNORE INTO library_seed (id) VALUES (1)", [])
        .unwrap();
    raw.pragma_update(None, "user_version", 26).unwrap();
    std::fs::create_dir_all(dir.workouts()).unwrap();
    for (file_name, contents) in starter_files {
        write(&dir.workouts(), file_name, contents);
    }
}

fn ledger(dir: &TempDir) -> Vec<String> {
    let raw =
        rusqlite::Connection::open(dir.dir().join(sb_adapter_store::DATABASE_FILE_NAME)).unwrap();
    let mut statement = raw
        .prepare("SELECT starter_id FROM library_seed_starters ORDER BY starter_id ASC")
        .unwrap();
    statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|row| row.unwrap())
        .collect()
}

fn seed_contents(file_name: &str) -> &'static str {
    STARTER_SEEDS
        .into_iter()
        .find(|(name, _)| *name == file_name)
        .map(|(_, contents)| contents)
        .expect("the seed is in STARTER_SEEDS")
}

fn folder_files(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read(entry.path()).unwrap(),
            )
        })
        .collect()
}

/// #335, WKT-24: a store seeded before #285 gets exactly the one starter it
/// never had; the four old files stay byte-identical and the 60-minute group
/// lists Norwegian 4 × 4 before Over-Under 3 × 12.
#[test]
fn an_existing_four_seed_store_gets_the_new_starter_on_upgrade() {
    let dir = TempDir::new("upgrade-335");
    legacy_store_at_26(&dir, &legacy_seeds());
    let before = folder_files(&dir.workouts());
    assert_eq!(before.len(), 4);
    assert!(!before.contains_key("starter-norwegian-4x4.json"));

    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    assert_eq!(
        std::fs::read_to_string(dir.workouts().join("starter-norwegian-4x4.json")).unwrap(),
        seed_contents("starter-norwegian-4x4.json"),
        "the starter added in v0.1.14 is written once on upgrade"
    );
    for (file_name, bytes) in &before {
        assert_eq!(
            std::fs::read(dir.workouts().join(file_name)).unwrap(),
            *bytes,
            "{file_name} was not modified by the upgrade"
        );
    }

    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 5, "the starter library is complete");
    assert_eq!(load.failed, 0);
    assert_eq!(
        load.templates,
        starter_templates(),
        "the upgraded library is the starter set field for field"
    );
    let ids: Vec<&str> = load
        .templates
        .iter()
        .map(|template| template.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec![
            "starter-vo2max-30-15",
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride",
        ]
    );
    let sixty: Vec<&str> = load
        .templates
        .iter()
        .filter(|template| template.slot_minutes == Some(60))
        .map(|template| template.name.as_str())
        .collect();
    assert_eq!(
        sixty,
        vec!["Norwegian 4 × 4", "Over-Under 3 × 12"],
        "the 60-minute group lists both starters in file-name order"
    );
    let norwegian = load
        .templates
        .iter()
        .find(|template| template.id.as_str() == "starter-norwegian-4x4")
        .unwrap();
    assert_eq!(norwegian.default_plan().unwrap().total_duration_s, 38 * 60);
    assert_eq!(
        ledger(&dir),
        vec![
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride",
            "starter-vo2max-30-15",
        ]
    );
}

/// #335: a starter the athlete deleted before the upgrade stays deleted — its
/// identity is in the ledger, so the upgrade does not write it back.
#[test]
fn a_deleted_old_starter_stays_deleted_across_the_upgrade() {
    let dir = TempDir::new("upgrade-deleted-335");
    let seeds: Vec<(&str, &str)> = legacy_seeds()
        .into_iter()
        .filter(|(file_name, _)| *file_name != "starter-sweet-spot-3x20.json")
        .collect();
    legacy_store_at_26(&dir, &seeds);

    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    assert!(dir.workouts().join("starter-norwegian-4x4.json").is_file());
    assert!(
        !dir.workouts().join("starter-sweet-spot-3x20.json").exists(),
        "a deleted old starter stays deleted across the upgrade"
    );
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 4);
    assert_eq!(load.failed, 0);
    assert!(
        load.templates
            .iter()
            .all(|template| template.id.as_str() != "starter-sweet-spot-3x20")
    );
    assert_eq!(
        ledger(&dir),
        vec![
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride",
            "starter-vo2max-30-15",
        ],
        "the deleted starter's identity is recorded, so it is never retried"
    );
}

/// #335: an edited starter is byte-identical after the upgrade.
#[test]
fn an_edited_starter_is_byte_identical_after_upgrade() {
    let dir = TempDir::new("upgrade-edited-335");
    legacy_store_at_26(&dir, &legacy_seeds());
    let edited = r#"{
        "version": 1,
        "name": "My Sweet Spot",
        "description": "An edited copy of the starter.",
        "sport": "bike",
        "starter": true,
        "slot_minutes": 90,
        "segments": [
            { "type": "steady", "label": "My own block", "duration_s": 600,
              "target": { "kind": "power", "value": "75%" } }
        ]
    }"#;
    write(&dir.workouts(), "starter-sweet-spot-3x20.json", edited);

    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();

    assert_eq!(
        std::fs::read_to_string(dir.workouts().join("starter-sweet-spot-3x20.json")).unwrap(),
        edited,
        "an edited starter is byte-identical after the upgrade"
    );
    assert_eq!(
        ledger(&dir).len(),
        5,
        "the edited starter's identity is still recorded"
    );
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 5);
    assert_eq!(load.failed, 0);
    let sweet_spot = load
        .templates
        .iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .unwrap();
    assert_eq!(sweet_spot.name, "My Sweet Spot");
}

/// #335: a file already sitting on the new seed's name is never overwritten —
/// whether it is the athlete's own template or an invalid file; the identity
/// is booked as seeded, so the seed is not attempted a second time.
#[test]
fn an_athlete_file_at_the_new_seed_name_is_never_overwritten() {
    let own = r#"{
        "version": 1,
        "name": "My own Norwegian",
        "sport": "bike",
        "segments": [
            { "type": "steady", "duration_s": 300,
              "target": { "kind": "power", "value": "80%" } }
        ]
    }"#;
    let dir = TempDir::new("upgrade-name-own-335");
    legacy_store_at_26(&dir, &legacy_seeds());
    write(&dir.workouts(), "starter-norwegian-4x4.json", own);

    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.workouts().join("starter-norwegian-4x4.json")).unwrap(),
        own,
        "the athlete's file on the seed's name is never overwritten"
    );
    assert_eq!(ledger(&dir).len(), 5);
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 5);
    assert_eq!(load.failed, 0);
    let norwegian = load
        .templates
        .iter()
        .find(|template| template.id.as_str() == "starter-norwegian-4x4")
        .unwrap();
    assert_eq!(norwegian.name, "My own Norwegian");
    assert!(!norwegian.starter);
    drop(folder);
    drop(store);

    // A second open leaves the folder exactly as it is.
    let files = folder_files(&dir.workouts());
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    assert_eq!(folder_files(&dir.workouts()), files);
    assert_eq!(folder.load().unwrap().loaded(), 5);
    assert_eq!(ledger(&dir).len(), 5);

    // An invalid file on the seed's name is not overwritten either, and the
    // identity is booked all the same.
    let invalid = "{ not a template";
    let broken = TempDir::new("upgrade-name-invalid-335");
    legacy_store_at_26(&broken, &legacy_seeds());
    write(&broken.workouts(), "starter-norwegian-4x4.json", invalid);
    let store = SqliteStore::open_in_data_dir(broken.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(broken.dir(), &store).unwrap();
    assert_eq!(
        std::fs::read_to_string(broken.workouts().join("starter-norwegian-4x4.json")).unwrap(),
        invalid
    );
    assert_eq!(ledger(&broken).len(), 5);
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 4);
    assert_eq!(load.failed, 1);
}

/// #335: a second open after the upgrade writes nothing and tries nothing.
#[test]
fn the_upgrade_is_idempotent() {
    let dir = TempDir::new("upgrade-twice-335");
    legacy_store_at_26(&dir, &legacy_seeds());
    {
        let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
        TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    }
    let after_upgrade = folder_files(&dir.workouts());
    assert_eq!(after_upgrade.len(), 5);

    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    assert_eq!(
        folder_files(&dir.workouts()),
        after_upgrade,
        "the second open leaves every file as it is"
    );
    assert_eq!(ledger(&dir).len(), 5);
    assert_eq!(folder.load().unwrap().loaded(), 5);
}

/// #335: migration 27 backfills the four pre-#285 identities only for a store
/// that carries the legacy `library_seed` marker.
#[test]
fn migration_27_backfills_only_when_the_legacy_marker_is_present() {
    // A fresh database has no legacy marker when migration 27 runs: the
    // ledger is empty until the first open seeds all five.
    let fresh = TempDir::new("mig27-fresh");
    drop(SqliteStore::open_in_data_dir(fresh.dir()).unwrap());
    assert!(ledger(&fresh).is_empty());
    let store = SqliteStore::open_in_data_dir(fresh.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(fresh.dir(), &store).unwrap();
    assert_eq!(folder.load().unwrap().loaded(), 5);
    assert_eq!(ledger(&fresh).len(), 5);

    // A store carrying the migration-10 marker gets the four identities from
    // the migration itself, before any open seeds, and keeps the marker.
    let legacy = TempDir::new("mig27-legacy");
    legacy_store_at_26(&legacy, &[]);
    let store = SqliteStore::open_in_data_dir(legacy.dir()).unwrap();
    assert_eq!(
        ledger(&legacy),
        vec![
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride",
            "starter-vo2max-30-15",
        ]
    );
    let raw = rusqlite::Connection::open(legacy.dir().join(sb_adapter_store::DATABASE_FILE_NAME))
        .unwrap();
    let marker: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM library_seed WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(marker, 1, "the legacy marker row survives migration 27");
    drop(store);
}

/// Migration 32 added the three import-provenance columns to `ride_headers`
/// and the trigger that keeps them whole (BE-82). A rewind that re-runs the
/// pending migrations undoes them first: `ADD COLUMN` has no `IF NOT EXISTS`
/// and the column drop needs the trigger gone.
fn undo_import_provenance(raw: &rusqlite::Connection) {
    raw.execute_batch(
        "DROP TRIGGER ride_headers_import_provenance_insert;
         ALTER TABLE ride_headers DROP COLUMN import_source;
         ALTER TABLE ride_headers DROP COLUMN import_activity_id;
         ALTER TABLE ride_headers DROP COLUMN import_format;
         DROP TABLE import_audit;
         DROP TABLE import_state; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values;",
    )
    .unwrap();
}
