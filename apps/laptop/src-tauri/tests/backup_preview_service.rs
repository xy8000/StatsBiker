//! UI-44 — the shell's `backup_preview` and `restore_preview` methods in the
//! default build (DATA-10): the core's suggested backup file name for the save
//! dialog and the facts of a backup document read before the destructive
//! confirmation, with a newer `format_version` refused non-retryably, naming
//! the version, before anything is written.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{Capabilities, ClockPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-backup-preview-{tag}-{}-{}",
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
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_in(dir: &TempDir, clock: Arc<dyn ClockPort + Send + Sync>) -> Runtime {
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

/// A wall clock whose epoch can jump after the shell opened: the shell opens on
/// a valid instant and the preview then sees an instant outside the calendar
/// range (the one refusal the shell does not already make at open).
struct JumpingClock {
    epoch: AtomicU64,
}

impl ClockPort for JumpingClock {
    fn epoch_millis(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    fn monotonic_millis(&self) -> u64 {
        0
    }
}

fn write(path: &Path, document: &str) {
    fs::write(path, document).expect("the document is written");
}

#[test]
fn backup_preview_answers_the_core_name_from_the_shell_clock() {
    let dir = TempDir::new("preview");
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(
        runtime_in(&dir, Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>),
        SLOW_TICK,
    )
    .expect("the shell opens");

    let answer = shell.backup_preview().expect("the preview answers");
    let stamp = sb_shell_laptop::local_backup_stamp(EPOCH_MS + 3_600_000)
        .expect("the manual clock instant is in range");
    let expected = sb_app::suggested_backup_file_name(stamp);
    assert_eq!(answer.suggested_file_name, expected);
    assert!(answer.suggested_file_name.starts_with("statsbiker-backup-"));
    assert!(answer.suggested_file_name.ends_with(".json"));
    // `statsbiker-backup-YYYYMMDD-HHMMSS.json`: the 18-char stem, 8 digits, a
    // dash, 6 digits and the extension.
    assert_eq!(answer.suggested_file_name.len(), 18 + 8 + 1 + 6 + 5);
    // Nothing was written anywhere: the preview only reads the clock, so the
    // data directory holds no backup document.
    let names: Vec<String> = fs::read_dir(dir.path())
        .expect("the temp dir reads")
        .map(|entry| {
            entry
                .expect("a readable entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(
        names.iter().all(|name| !name.ends_with(".json")),
        "no backup document is written: {names:?}"
    );

    shell.shutdown();
}

#[test]
fn restore_preview_reads_the_documents_facts_and_refuses_a_newer_format_before_any_write() {
    let data = TempDir::new("data");
    let source = TempDir::new("source");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(
        runtime_in(
            &data,
            Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        ),
        SLOW_TICK,
    )
    .expect("the shell opens");

    // An empty and a blank path are refused non-retryably.
    for bad in ["", "   "] {
        let error = shell
            .restore_preview(bad)
            .expect_err("an empty path is refused");
        assert!(!error.retryable, "{}", error.message);
        assert!(error.message.contains("empty"), "{}", error.message);
    }

    // A missing file is the file port's permanent read error.
    let missing = source.path().join("absent.json");
    let error = shell
        .restore_preview(missing.to_str().unwrap())
        .expect_err("a missing file is refused");
    assert!(!error.retryable, "{}", error.message);

    // A document without a format_version is not the documented document.
    let malformed = source.path().join("malformed.json");
    write(&malformed, "{\"rides\": []}");
    let error = shell
        .restore_preview(malformed.to_str().unwrap())
        .expect_err("a malformed document is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("not a readable full-store document"),
        "{}",
        error.message
    );

    // A v1 document carries format 1 and its ride count.
    let v1 = source.path().join("v1.json");
    write(
        &v1,
        "{\"format_version\": 1, \"rides\": [{}, {}, {}], \"settings\": null}",
    );
    let facts = shell
        .restore_preview(v1.to_str().unwrap())
        .expect("the v1 facts answer");
    assert_eq!(facts.format_version, 1);
    assert_eq!(facts.rides, 3);

    // A v2 document with an empty rides section.
    let v2 = source.path().join("v2.json");
    write(&v2, "{\"format_version\": 2, \"rides\": []}");
    let facts = shell
        .restore_preview(v2.to_str().unwrap())
        .expect("the v2 facts answer");
    assert_eq!(facts.format_version, 2);
    assert_eq!(facts.rides, 0);

    // A newer format version is refused non-retryably, naming the version, and
    // the store is untouched (a fresh store stays fresh).
    let newer = source.path().join("newer.json");
    write(&newer, "{\"format_version\": 3, \"rides\": []}");
    let error = shell
        .restore_preview(newer.to_str().unwrap())
        .expect_err("a newer format is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("format version 3"),
        "{}",
        error.message
    );
    assert!(
        error.message.contains("format version 2"),
        "{}",
        error.message
    );
    let rides = shell
        .ride_history(&sb_ipc::HistoryQueryDto {
            range: "all".to_owned(),
            workout_id: None,
            sort: "newest".to_owned(),
        })
        .expect("the history reads");
    assert!(rides.rides.is_empty(), "the store stayed fresh");

    shell.shutdown();
}

#[test]
fn backup_preview_refuses_a_wall_clock_outside_the_calendar_range() {
    let dir = TempDir::new("clock-range");
    let jumping = Arc::new(JumpingClock {
        epoch: AtomicU64::new(EPOCH_MS),
    });
    let clock: Arc<dyn ClockPort + Send + Sync> = jumping.clone();
    let shell = Shell::from_runtime(runtime_in(&dir, clock), SLOW_TICK).expect("the shell opens");
    // The shell opened on a valid instant; the clock then jumps outside the
    // calendar range and the preview refuses non-retryably.
    jumping.epoch.store(u64::MAX, Ordering::SeqCst);

    let error = shell
        .backup_preview()
        .expect_err("an out-of-range clock instant is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("outside the calendar range"),
        "{}",
        error.message
    );

    shell.shutdown();
}
