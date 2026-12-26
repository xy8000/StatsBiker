//! #282 — two instances on one database file: the busy timeout, the
//! migration race and concurrent writers.
//!
//! These tests use the real SQLite store over a temporary file and a second
//! raw connection standing in for another StatsBiker process: no radio, no
//! desktop and no second binary are needed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use sb_adapter_store::{BUSY_TIMEOUT, CURRENT_SCHEMA_VERSION, DATABASE_FILE_NAME, SqliteStore};
use sb_domain::Watt;
use sb_ports::{PortError, SettingsPatch, SettingsPort};
use sb_testkit::test_budget;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-store-concurrent-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn db(&self) -> PathBuf {
        self.0.join(DATABASE_FILE_NAME)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ftp(value: u16) -> SettingsPatch {
    SettingsPatch {
        ftp_w: Some(Watt::new(value).expect("a valid FTP")),
        ..SettingsPatch::default()
    }
}

/// A write that hits another connection's `BEGIN IMMEDIATE` waits for the
/// lock (the busy timeout) and commits once the other side commits — instead
/// of failing at once with `database is locked` (#282 R1).
#[test]
fn a_write_waits_for_the_other_connections_lock_and_then_succeeds() {
    let dir = TempDir::new("wait");
    let mut store = SqliteStore::open(dir.db()).expect("the store opens");

    let holder = Connection::open(dir.db()).expect("the second connection opens");
    holder
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("hold the write lock");
    // The holder keeps the lock for a scaled fraction of the busy timeout, so
    // the instrumented runner's stalls cannot eat the whole margin; the floor
    // is two thirds of that hold (a write that did not wait would be far
    // below it).
    let hold = test_budget(Duration::from_millis(300)).min(BUSY_TIMEOUT / 2);
    let release = std::thread::spawn(move || {
        std::thread::sleep(hold);
        holder
            .execute_batch("COMMIT;")
            .expect("commit the held lock");
    });

    let started = Instant::now();
    let saved = store.save(&ftp(231)).expect("the write waits and commits");
    let waited = started.elapsed();
    release.join().expect("the holder thread finishes");

    assert_eq!(saved.ftp_w.value(), 231);
    assert!(
        waited >= hold * 2 / 3,
        "the write waited for the lock, took {waited:?} (held {hold:?})"
    );
    assert!(
        waited < BUSY_TIMEOUT,
        "the write succeeded inside the busy timeout, took {waited:?}"
    );
}

/// A lock that outlasts the busy timeout answers `database is locked` after
/// the configured wait (3 s), not immediately and not never.
#[test]
fn a_lock_held_past_the_timeout_fails_with_database_is_locked() {
    let dir = TempDir::new("timeout");
    let mut store = SqliteStore::open(dir.db()).expect("the store opens");

    let holder = Connection::open(dir.db()).expect("the second connection opens");
    holder
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("hold the write lock");
    // The holder outlasts the busy timeout by a scaled margin: a stall between
    // spawning the thread and the save call must not let the lock go early.
    let hold = BUSY_TIMEOUT + test_budget(Duration::from_millis(700));
    let release = std::thread::spawn(move || {
        std::thread::sleep(hold);
        let _ = holder.execute_batch("COMMIT;");
    });

    let started = Instant::now();
    let outcome = store.save(&ftp(232));
    let waited = started.elapsed();
    release.join().expect("the holder thread finishes");

    match outcome {
        Err(PortError::Store(message)) => assert!(
            message.to_ascii_lowercase().contains("locked"),
            "the message names the lock: {message}"
        ),
        other => panic!("expected a store lock error, got {other:?}"),
    }
    let timeout_floor = BUSY_TIMEOUT - test_budget(Duration::from_millis(200));
    assert!(
        waited >= timeout_floor,
        "the write waited out the busy timeout, took {waited:?} (floor {timeout_floor:?})"
    );
    let hang_limit = test_budget(Duration::from_millis(6_000));
    assert!(
        waited < hang_limit,
        "the write failed instead of hanging, took {waited:?} (limit {hang_limit:?})"
    );
}

/// An open that finds another connection holding the migration write lock
/// past the single-write `BUSY_TIMEOUT` still comes up: `migrate` retries the
/// `BEGIN IMMEDIATE` across the migration-run budget (#282 R2). Deterministic
/// — the lock is held by the test, no two-thread race decides the outcome.
#[test]
fn an_open_waits_out_a_migration_lock_past_the_busy_timeout() {
    let dir = TempDir::new("migrate-wait");
    drop(SqliteStore::open(dir.db()).expect("the store opens"));

    let holder = Connection::open(dir.db()).expect("the second connection opens");
    holder
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("hold the write lock");
    // A scaled margin past the single-write busy timeout: the open must still
    // wait for the migration lock instead of failing at the first busy error.
    let hold = BUSY_TIMEOUT + test_budget(Duration::from_millis(500));
    let release = std::thread::spawn(move || {
        std::thread::sleep(hold);
        holder
            .execute_batch("COMMIT;")
            .expect("commit the held lock");
    });

    let started = Instant::now();
    let outcome = SqliteStore::open(dir.db());
    let waited = started.elapsed();
    release.join().expect("the holder thread finishes");

    outcome.expect("the open waits for the migration lock instead of failing");
    assert!(
        waited >= BUSY_TIMEOUT,
        "the open waited past the single-write busy timeout, took {waited:?}"
    );
}

/// Two starts opening the same older database at the same instant: both come
/// up on the newest schema and each migration ran exactly once (#282 R2).
#[test]
fn two_concurrent_opens_of_an_older_database_both_migrate_once() {
    let dir = TempDir::new("race");
    let path: PathBuf = dir.db();
    let barrier = Arc::new(Barrier::new(2));

    let workers: Vec<_> = (0..2)
        .map(|_| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                SqliteStore::open(&path)
            })
        })
        .collect();
    let opened: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().expect("the opening thread finishes"))
        .collect();

    for (index, outcome) in opened.iter().enumerate() {
        assert!(
            outcome.is_ok(),
            "instance {index} came up on the migrated schema: {:?}",
            outcome.as_ref().err()
        );
    }
    let _ = opened;

    // The schema is complete and carries the later migrations' columns once.
    let verify = Connection::open(&path).expect("a verifying connection opens");
    let version: i64 = verify
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version reads");
    assert_eq!(
        version,
        i64::from(CURRENT_SCHEMA_VERSION),
        "the newest shipped migration is recorded"
    );

    let mut columns = Vec::new();
    let mut statement = verify
        .prepare("PRAGMA table_info(ride_headers)")
        .expect("the table info prepares");
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .expect("table info queries");
    for column in rows {
        columns.push(column.expect("a column name reads"));
    }
    assert!(
        columns.iter().any(|column| column == "free_ride"),
        "migration 9's column exists: {columns:?}"
    );
    assert!(
        columns.iter().any(|column| column == "plan_checksum"),
        "migration 12's column exists: {columns:?}"
    );
    let settings_columns: i64 = verify
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('settings') WHERE name = 'athlete_name'",
            [],
            |row| row.get(0),
        )
        .expect("the settings columns read");
    assert_eq!(settings_columns, 1, "migration 19 ran once, not twice");

    // The seeded settings row is a single row (a migration replayed would
    // have failed the UNIQUE/CHECK guard or duplicated it).
    let rows: i64 = verify
        .query_row("SELECT COUNT(*) FROM settings", [], |row| row.get(0))
        .expect("the settings count reads");
    assert_eq!(rows, 1);
}

/// A schema newer than the build is refused, even when two starts race for
/// the same file: the check runs under the write lock, not on a stale read.
#[test]
fn a_newer_schema_is_refused_under_the_write_lock() {
    let dir = TempDir::new("newer");
    let path = dir.db();
    {
        let _store = SqliteStore::open(&path).expect("the store opens");
        let raw = Connection::open(&path).expect("the raw connection opens");
        raw.pragma_update(None, "user_version", 99).expect("bump");
    }
    let barrier = Arc::new(Barrier::new(2));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let path = path.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                SqliteStore::open(&path)
            })
        })
        .collect();
    for worker in workers {
        let outcome = worker.join().expect("the thread finishes");
        match outcome {
            Err(PortError::Store(message)) => assert!(
                message.contains("newer than supported"),
                "the refusal names the schema: {message}"
            ),
            Ok(_) => panic!("expected a newer-schema refusal, got an open store"),
            Err(other) => panic!("expected a newer-schema refusal, got {other:?}"),
        }
    }
}

/// Two open stores on the same file: a write from each side succeeds without
/// `database is locked`, and each reads what the other wrote (#282 A5).
#[test]
fn two_open_stores_write_and_read_the_same_file_without_locking() {
    let dir = TempDir::new("two-writers");
    let mut first = SqliteStore::open(dir.db()).expect("first store opens");
    let mut second = SqliteStore::open(dir.db()).expect("second store opens");

    assert_eq!(
        first.save(&ftp(240)).expect("first write").ftp_w.value(),
        240
    );
    assert_eq!(second.load().expect("second reads").ftp_w.value(), 240);
    assert_eq!(
        second.save(&ftp(245)).expect("second write").ftp_w.value(),
        245
    );
    assert_eq!(first.load().expect("first reads").ftp_w.value(), 245);

    // Alternate writers on both sides: every save waits its turn, none fails.
    for value in 250..258u16 {
        if value % 2 == 0 {
            first.save(&ftp(value)).expect("first alternating write");
        } else {
            second.save(&ftp(value)).expect("second alternating write");
        }
    }
    assert_eq!(
        first
            .load()
            .expect("first reads the last write")
            .ftp_w
            .value(),
        257
    );
}

fn _assert_path_is_used(_path: &Path) {}
