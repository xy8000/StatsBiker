//! BE-74 — restoring the starter workouts against a real temp folder
//! (WKT-25, D-V4-14): matched by starter identity (`starter: true` + seed
//! stem), never by display name; a missing seed is re-added, an edited copy
//! stays byte-identical, a name taken by another identity is never
//! overwritten, nothing is deleted, running twice adds nothing, and the
//! shared `LibrarySourcePort` contract passes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use sb_adapter_store::{STARTER_SEEDS, SqliteStore, TemplateFolder, WORKOUTS_DIR_NAME};
use sb_domain::starter_templates;
use sb_ports::LibrarySourcePort;
use sb_testkit::library_source_port_contract;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sb-store-restore-starters-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn dir(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(tag: &str) -> (TempDir, TemplateFolder) {
    let dir = TempDir::new(tag);
    let store = SqliteStore::open_in_data_dir(dir.dir()).unwrap();
    let folder = TemplateFolder::open_in_data_dir(dir.dir(), &store).unwrap();
    (dir, folder)
}

fn seed_ids() -> Vec<String> {
    STARTER_SEEDS
        .iter()
        .map(|(file_name, _)| file_name.trim_end_matches(".json").to_owned())
        .collect()
}

fn remove_all_seeded(folder: &TemplateFolder) {
    for (file_name, _) in STARTER_SEEDS {
        fs::remove_file(folder.dir().join(file_name)).unwrap();
    }
}

fn folder_files(folder: &TemplateFolder) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(folder.dir())
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, fs::read(entry.path()).unwrap())
        })
        .collect()
}

fn assert_unique_loaded_ids(folder: &TemplateFolder) {
    let load = folder.load().unwrap();
    let ids: Vec<&str> = load
        .templates
        .iter()
        .map(|template| template.id.as_str())
        .collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        ids.len(),
        unique.len(),
        "no duplicate template id appears in the loaded library"
    );
}

#[test]
fn a_fresh_folder_adds_all_five_starters() {
    let (_dir, folder) = open("fresh");
    remove_all_seeded(&folder);
    assert_eq!(folder.load().unwrap().loaded(), 0);

    let restore = folder.restore_starter_workouts().unwrap();
    assert_eq!(restore.added, seed_ids());
    assert!(restore.kept.is_empty());
    assert_eq!(restore.added_count(), 5);
    assert_eq!(restore.kept_count(), 0);

    for (file_name, contents) in STARTER_SEEDS {
        assert_eq!(
            fs::read_to_string(folder.dir().join(file_name)).unwrap(),
            contents,
            "{file_name} is written from its embedded seed"
        );
    }
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 5);
    assert_eq!(load.failed, 0);
    assert_eq!(
        load.templates,
        starter_templates(),
        "the restored library is the starter set field for field"
    );
    assert_unique_loaded_ids(&folder);
}

#[test]
fn a_folder_with_two_deleted_starters_adds_exactly_those_two() {
    let (_dir, folder) = open("two-deleted");
    for file_name in ["starter-vo2max-30-15.json", "starter-sweet-spot-3x20.json"] {
        fs::remove_file(folder.dir().join(file_name)).unwrap();
    }
    let before = folder_files(&folder);

    let restore = folder.restore_starter_workouts().unwrap();
    assert_eq!(
        restore.added,
        vec!["starter-vo2max-30-15", "starter-sweet-spot-3x20"]
    );
    assert_eq!(
        restore.kept,
        vec![
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-the-long-ride"
        ]
    );
    assert_eq!(restore.added_count(), 2);
    assert_eq!(restore.kept_count(), 3);

    for (file_name, contents) in STARTER_SEEDS {
        assert_eq!(
            fs::read_to_string(folder.dir().join(file_name)).unwrap(),
            contents
        );
    }
    // The three files that were already there did not change byte for byte.
    for (name, bytes) in &before {
        assert_eq!(
            fs::read(folder.dir().join(name)).unwrap(),
            *bytes,
            "{name} was kept untouched"
        );
    }
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 5);
    assert_unique_loaded_ids(&folder);
}

#[test]
fn an_edited_starter_is_kept_byte_identical() {
    let (_dir, folder) = open("edited");
    let edited_path = folder.dir().join("starter-norwegian-4x4.json");
    let edited = r#"{
        "version": 1,
        "name": "My Norwegian 4 x 4",
        "description": "An edited copy of the starter.",
        "sport": "bike",
        "starter": true,
        "slot_minutes": 60,
        "segments": [
            { "type": "steady", "label": "My own block", "duration_s": 600,
              "target": { "kind": "power", "value": "75%" } }
        ]
    }"#;
    fs::write(&edited_path, edited).unwrap();

    let restore = folder.restore_starter_workouts().unwrap();
    assert!(restore.added.is_empty());
    assert_eq!(restore.kept, seed_ids());
    assert_eq!(
        fs::read_to_string(&edited_path).unwrap(),
        edited,
        "an edited starter is byte-identical after restore"
    );

    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 5);
    let norwegian = load
        .templates
        .iter()
        .find(|template| template.id.as_str() == "starter-norwegian-4x4")
        .expect("the edited starter keeps its identity");
    assert_eq!(norwegian.name, "My Norwegian 4 x 4");
    assert_eq!(norwegian.description, "An edited copy of the starter.");
    assert!(norwegian.starter);
    assert_eq!(norwegian.default_plan().unwrap().total_duration_s, 600);
    assert_unique_loaded_ids(&folder);
}

#[test]
fn an_athlete_template_named_like_a_starter_is_kept_and_never_matched_by_name() {
    let (_dir, folder) = open("own-name");
    // The starter itself is gone; an athlete template carries the same
    // display name under its own identity (file stem).
    fs::remove_file(folder.dir().join("starter-vo2max-30-15.json")).unwrap();
    let own_path = folder.dir().join("my-vo2.json");
    let own = r#"{
        "version": 1,
        "name": "VO₂max 30/15",
        "description": "My own version of the short intervals.",
        "sport": "bike",
        "segments": [
            { "type": "work", "label": "30 s", "duration_s": 30,
              "target": { "kind": "power", "value": "120%" } }
        ]
    }"#;
    fs::write(&own_path, own).unwrap();

    let restore = folder.restore_starter_workouts().unwrap();
    assert_eq!(
        restore.added,
        vec!["starter-vo2max-30-15"],
        "the missing starter is matched by identity, never by display name"
    );
    assert_eq!(
        restore.kept,
        vec![
            "starter-norwegian-4x4",
            "starter-over-under-3x12",
            "starter-sweet-spot-3x20",
            "starter-the-long-ride"
        ]
    );
    assert_eq!(
        fs::read_to_string(&own_path).unwrap(),
        own,
        "the athlete's template named like a starter is kept untouched"
    );

    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 6);
    assert!(
        load.templates
            .iter()
            .any(|template| { template.id.as_str() == "starter-vo2max-30-15" && template.starter })
    );
    assert!(
        load.templates
            .iter()
            .any(|template| { template.id.as_str() == "my-vo2" && !template.starter })
    );
    assert_unique_loaded_ids(&folder);
}

#[test]
fn a_file_with_a_seed_name_but_a_different_identity_is_never_overwritten() {
    let (_dir, folder) = open("name-collision");
    // Same file stem (the identity), but the file says `starter: false`: it
    // is a different identity and must never be overwritten.
    let taken_path = folder.dir().join("starter-over-under-3x12.json");
    let taken = r#"{
        "version": 1,
        "name": "Athlete Over Under",
        "sport": "bike",
        "segments": [
            { "type": "steady", "label": "Steady", "duration_s": 600,
              "target": { "kind": "power", "value": "70%" } }
        ]
    }"#;
    fs::write(&taken_path, taken).unwrap();

    let restore = folder.restore_starter_workouts().unwrap();
    assert!(restore.added.is_empty());
    assert_eq!(restore.kept, seed_ids());
    assert_eq!(
        fs::read_to_string(&taken_path).unwrap(),
        taken,
        "a file with the same name but a different identity is never overwritten"
    );
    assert_unique_loaded_ids(&folder);
}

#[test]
fn an_invalid_file_at_a_seed_name_is_never_overwritten() {
    let (_dir, folder) = open("invalid-collision");
    let taken_path = folder.dir().join("starter-the-long-ride.json");
    let taken = "{ not a template";
    fs::write(&taken_path, taken).unwrap();

    let restore = folder.restore_starter_workouts().unwrap();
    assert!(restore.added.is_empty());
    assert_eq!(restore.kept, seed_ids());
    assert_eq!(fs::read_to_string(&taken_path).unwrap(), taken);
    let load = folder.load().unwrap();
    assert_eq!(load.loaded(), 4);
    assert_eq!(load.failed, 1);
    assert_unique_loaded_ids(&folder);
}

#[test]
fn running_restore_twice_adds_nothing_the_second_time() {
    let (_dir, folder) = open("twice");
    remove_all_seeded(&folder);
    let first = folder.restore_starter_workouts().unwrap();
    assert_eq!(first.added, seed_ids());
    let after_first = folder_files(&folder);

    let second = folder.restore_starter_workouts().unwrap();
    assert!(second.added.is_empty());
    assert_eq!(second.kept, seed_ids());
    assert_eq!(second.added_count(), 0);
    assert_eq!(second.kept_count(), 5);
    assert_eq!(
        folder_files(&folder),
        after_first,
        "the second restore writes nothing"
    );
    assert_unique_loaded_ids(&folder);
}

#[test]
fn restore_never_deletes_and_never_writes_outside_the_library_folder() {
    let (dir, folder) = open("bounded");
    fs::remove_file(folder.dir().join("starter-sweet-spot-3x20.json")).unwrap();
    let sentinel = dir.dir().join("sentinel.txt");
    fs::write(&sentinel, "outside the library").unwrap();
    let nested = folder.dir().join("archive");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("keep.json"), "not a template file in place").unwrap();

    let top_level_before: Vec<String> = {
        let mut names: Vec<String> = fs::read_dir(dir.dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };

    let restore = folder.restore_starter_workouts().unwrap();
    assert_eq!(restore.added, vec!["starter-sweet-spot-3x20"]);
    assert_eq!(
        fs::read(&sentinel).unwrap(),
        b"outside the library",
        "nothing outside the library folder was touched"
    );
    assert_eq!(
        fs::read(nested.join("keep.json")).unwrap(),
        b"not a template file in place",
        "nothing in the library folder was deleted or overwritten"
    );
    let top_level_after: Vec<String> = {
        let mut names: Vec<String> = fs::read_dir(dir.dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        top_level_after, top_level_before,
        "restore writes nothing beside the library folder"
    );
    assert!(dir.dir().join(WORKOUTS_DIR_NAME).is_dir());
    assert_unique_loaded_ids(&folder);
}

#[test]
fn the_folder_adapter_passes_the_library_source_port_contract() {
    let root = TempDir::new("contract");
    let mut next = 0u32;
    library_source_port_contract(|| {
        next += 1;
        let dir = root.dir().join(format!("case-{next}"));
        fs::create_dir_all(&dir).unwrap();
        let store = SqliteStore::open_in_data_dir(&dir).unwrap();
        let folder = TemplateFolder::open_in_data_dir(&dir, &store).unwrap();
        remove_all_seeded(&folder);
        Box::new(folder) as Box<dyn LibrarySourcePort>
    });
}
