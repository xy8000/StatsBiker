//! WKT-25 — the shell's `restore_starter_workouts` method in the default
//! build (BE-74, D-V4-14): a seeded starter folder whose one starter file was
//! deleted is restored by starter identity, an edited copy stays
//! byte-identical, nothing is deleted and the second call adds nothing. The
//! in-memory library and the chooser read list the restored starter at once.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::{SqliteStore, TemplateFolder, WORKOUTS_DIR_NAME};
use sb_app::WorkoutLibrary;
use sb_ports::Capabilities;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-starter-restore-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn workouts(&self) -> PathBuf {
        self.0.join(WORKOUTS_DIR_NAME)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_in(dir: &TempDir, clock: Arc<ManualClock>) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

#[test]
fn restore_starter_workouts_readds_only_the_missing_identity_and_keeps_an_edit() {
    let dir = TempDir::new("restore");
    // Seed the starter folder once through the store's own ledger (WKT-01,
    // WKT-24) and close that store before the shell opens the same data dir.
    {
        let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
        let seeded =
            TemplateFolder::open_in_data_dir(dir.path(), &store).expect("the starter folder seeds");
        assert_eq!(fs::read_dir(seeded.dir()).expect("folder reads").count(), 5);
    }

    let missing = "starter-sweet-spot-3x20.json";
    let kept = "starter-the-long-ride.json";
    fs::remove_file(dir.workouts().join(missing)).expect("one starter file is deleted");
    // An edited copy keeps its starter identity; `restore_starter_workouts`
    // must leave its bytes untouched.
    let kept_path = dir.workouts().join(kept);
    let original = fs::read_to_string(&kept_path).expect("the kept starter reads");
    let edited = format!("{original}\n");
    fs::write(&kept_path, &edited).expect("the edited copy is written");

    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, clock), SLOW_TICK).expect("the shell opens");

    let answer = shell
        .restore_starter_workouts()
        .expect("the starter restore answers");
    assert_eq!(answer.added, vec!["starter-sweet-spot-3x20".to_owned()]);
    assert_eq!(
        answer.kept,
        vec![
            "starter-vo2max-30-15".to_owned(),
            "starter-norwegian-4x4".to_owned(),
            "starter-over-under-3x12".to_owned(),
            "starter-the-long-ride".to_owned(),
        ]
    );
    // The missing file is back and the edit is byte-identical.
    assert!(dir.workouts().join(missing).exists());
    assert_eq!(
        fs::read_to_string(&kept_path).expect("the kept starter reads"),
        edited
    );

    // The chooser read lists all five starters again — the restored one
    // included; the in-memory library was refreshed, not just the folder.
    let library = shell.workout_library().expect("the library reads");
    let ids: Vec<String> = library
        .your_workouts
        .iter()
        .chain(library.slots.iter().flat_map(|slot| slot.workouts.iter()))
        .map(|row| row.id.clone())
        .collect();
    assert_eq!(ids.len(), 5);
    assert!(ids.contains(&"starter-sweet-spot-3x20".to_owned()));

    // A second restore adds nothing and keeps every starter.
    let again = shell
        .restore_starter_workouts()
        .expect("the second starter restore answers");
    assert!(again.added.is_empty());
    assert_eq!(again.kept.len(), 5);
    assert_eq!(
        fs::read_dir(dir.path().join(WORKOUTS_DIR_NAME))
            .expect("folder reads")
            .count(),
        5
    );
}
