//! #335 / WKT-24 — the upgraded library at the laptop shell: a data
//! directory a pre-v0.1.14 build left behind (schema 26, the legacy
//! `library_seed` marker, four starter files) runs through the production
//! composition root (`wire()`) and lists `Norwegian 4 × 4` in the 60-minute
//! group ahead of `Over-Under 3 × 12` — every old file byte-identical, a
//! deleted old starter still deleted, an edited or own file never overwritten
//! and a second `wire()` changing nothing.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sb_adapter_store::{DATABASE_FILE_NAME, STARTER_SEEDS, SqliteStore};
use sb_shell_laptop::{Shell, wire};

/// A tick period long enough that the background thread never fires during
/// the deterministic command calls.
const SLOW_TICK: Duration = Duration::from_secs(600);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-library-upgrade-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn workouts(&self) -> PathBuf {
        self.0.join("workouts")
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn seed_contents(file_name: &str) -> &'static str {
    STARTER_SEEDS
        .into_iter()
        .find(|(name, _)| *name == file_name)
        .map(|(_, contents)| contents)
        .expect("the seed is in STARTER_SEEDS")
}

fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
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

/// A data directory as v0.1.0–v0.1.13 left it: schema version 26 (no
/// `library_seed_starters` table), the legacy `library_seed` row and the old
/// starter files except the ones named in `omitted`. Returns the bytes of the
/// files written.
fn legacy_dir(tag: &str, omitted: &[&str]) -> (DataDir, BTreeMap<String, Vec<u8>>) {
    let dir = DataDir::new(tag);
    drop(SqliteStore::open_in_data_dir(&dir.0).expect("the store opens"));
    let raw = rusqlite::Connection::open(dir.0.join(DATABASE_FILE_NAME)).unwrap();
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
    raw.execute("DROP TABLE cluster_link_state", []).unwrap();
    raw.execute("DROP TABLE cluster_session_permits", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_session_members", [])
        .unwrap();
    raw.execute("DROP TABLE cluster_session_meta", []).unwrap();
    undo_import_provenance(&raw);
    raw.execute("INSERT OR IGNORE INTO library_seed (id) VALUES (1)", [])
        .unwrap();
    raw.pragma_update(None, "user_version", 26).unwrap();
    std::fs::create_dir_all(dir.workouts()).unwrap();
    let mut written = BTreeMap::new();
    for (file_name, contents) in STARTER_SEEDS {
        if file_name == "starter-norwegian-4x4.json" || omitted.contains(&file_name) {
            continue;
        }
        std::fs::write(dir.workouts().join(file_name), contents).unwrap();
        written.insert(file_name.to_owned(), contents.as_bytes().to_vec());
    }
    (dir, written)
}

/// `wire()` + the shell over the data directory (no webview, no radio).
fn open_shell(dir: &DataDir) -> Shell {
    let runtime = wire(&dir.0).expect("the composition root wires");
    Shell::from_runtime(runtime, SLOW_TICK).expect("the shell starts")
}

#[test]
fn an_existing_four_seed_store_gets_norwegian_in_the_sixty_minute_group() {
    let (dir, before) = legacy_dir("upgrade", &[]);
    assert_eq!(before.len(), 4);
    assert!(!dir.workouts().join("starter-norwegian-4x4.json").exists());

    let shell = open_shell(&dir);
    let library = shell.workout_library().expect("the library lists");
    assert_eq!(library.loaded_count, 5, "the starter library is complete");
    assert_eq!(library.failed_count, 0);
    assert!(
        library.your_workouts.is_empty(),
        "every template in the upgraded folder is a starter"
    );

    let slots: Vec<u16> = library.slots.iter().map(|slot| slot.slot_minutes).collect();
    assert_eq!(slots, vec![30, 60, 90, 120]);
    let sixty = &library.slots[1];
    assert_eq!(sixty.slot_minutes, 60);
    let names: Vec<&str> = sixty
        .workouts
        .iter()
        .map(|workout| workout.name.as_str())
        .collect();
    assert_eq!(names, vec!["Norwegian 4 × 4", "Over-Under 3 × 12"]);
    let norwegian = &sixty.workouts[0];
    assert_eq!(norwegian.id, "starter-norwegian-4x4");
    assert_eq!(norwegian.duration_s, 38 * 60);
    assert_eq!(
        norwegian.repeat.as_ref().map(|repeat| repeat.count),
        Some(4)
    );

    // Norwegian is the embedded seed; every old file is byte-identical.
    assert_eq!(
        std::fs::read_to_string(dir.workouts().join("starter-norwegian-4x4.json")).unwrap(),
        seed_contents("starter-norwegian-4x4.json")
    );
    for (file_name, bytes) in &before {
        assert_eq!(
            std::fs::read(dir.workouts().join(file_name)).unwrap(),
            *bytes,
            "{file_name} is unchanged by the upgrade"
        );
    }

    // A second wire() over the same data directory changes nothing.
    let after_upgrade = files(&dir.workouts());
    assert_eq!(after_upgrade.len(), 5);
    drop(shell);
    let shell = open_shell(&dir);
    assert_eq!(files(&dir.workouts()), after_upgrade);
    assert_eq!(
        shell
            .workout_library()
            .expect("the library lists")
            .loaded_count,
        5
    );
}

#[test]
fn a_deleted_old_starter_stays_deleted_across_the_upgrade() {
    let (dir, _) = legacy_dir("deleted", &["starter-sweet-spot-3x20.json"]);
    assert!(!dir.workouts().join("starter-sweet-spot-3x20.json").exists());

    let shell = open_shell(&dir);
    let library = shell.workout_library().expect("the library lists");
    assert_eq!(library.loaded_count, 4);
    assert_eq!(library.failed_count, 0);
    assert!(
        !dir.workouts().join("starter-sweet-spot-3x20.json").exists(),
        "a deleted old starter stays deleted across the upgrade"
    );
    assert!(dir.workouts().join("starter-norwegian-4x4.json").is_file());
    let listed: Vec<&str> = library
        .slots
        .iter()
        .flat_map(|slot| slot.workouts.iter())
        .map(|workout| workout.id.as_str())
        .collect();
    assert!(listed.contains(&"starter-norwegian-4x4"));
    assert!(!listed.contains(&"starter-sweet-spot-3x20"));
}

#[test]
fn an_edited_starter_and_an_own_file_on_the_new_seed_name_are_never_overwritten() {
    // An edited old starter stays byte-identical; the athlete's own file on
    // the new seed's name stays untouched and is listed under YOUR WORKOUTS.
    let (dir, _) = legacy_dir("edited", &[]);
    let edited = r#"{
        "version": 1,
        "name": "My Sweet Spot",
        "sport": "bike",
        "starter": true,
        "slot_minutes": 90,
        "segments": [
            { "type": "steady", "label": "My own block", "duration_s": 600,
              "target": { "kind": "power", "value": "75%" } }
        ]
    }"#;
    std::fs::write(dir.workouts().join("starter-sweet-spot-3x20.json"), edited).unwrap();
    let own = r#"{
        "version": 1,
        "name": "My own Norwegian",
        "sport": "bike",
        "segments": [
            { "type": "steady", "duration_s": 300,
              "target": { "kind": "power", "value": "80%" } }
        ]
    }"#;
    std::fs::write(dir.workouts().join("starter-norwegian-4x4.json"), own).unwrap();

    let shell = open_shell(&dir);
    let library = shell.workout_library().expect("the library lists");
    assert_eq!(library.loaded_count, 5);
    assert_eq!(library.failed_count, 0);
    assert_eq!(
        std::fs::read_to_string(dir.workouts().join("starter-sweet-spot-3x20.json")).unwrap(),
        edited,
        "an edited starter is byte-identical after the upgrade"
    );
    assert_eq!(
        std::fs::read_to_string(dir.workouts().join("starter-norwegian-4x4.json")).unwrap(),
        own,
        "the athlete's file on the seed's name is never overwritten"
    );
    let own_ids: Vec<&str> = library
        .your_workouts
        .iter()
        .map(|workout| workout.id.as_str())
        .collect();
    assert_eq!(own_ids, vec!["starter-norwegian-4x4"]);
    let sixty: Vec<&str> = library.slots[1]
        .workouts
        .iter()
        .map(|workout| workout.name.as_str())
        .collect();
    assert_eq!(
        sixty,
        vec!["Over-Under 3 × 12"],
        "the own file is not a starter and does not join the 60-minute group"
    );

    // The ledger recorded the identity, so a second start tries nothing.
    let before = files(&dir.workouts());
    drop(shell);
    let shell = open_shell(&dir);
    assert_eq!(files(&dir.workouts()), before);
    assert_eq!(
        shell
            .workout_library()
            .expect("the library lists")
            .loaded_count,
        5
    );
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
         DROP TABLE sync_athlete_value_proposals;
         DROP TABLE sync_athlete_values;
         DROP TABLE import_audit;
         DROP TABLE import_state;",
    )
    .unwrap();
}
