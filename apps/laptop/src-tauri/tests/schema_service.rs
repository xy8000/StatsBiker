//! BE-70 — the shell's `schema_status` and `rollback_schema` methods in the
//! default build (PLT-09, D-V4-13, DSN-08 item 7). A seeded temp store at the
//! previous schema opens on this build: it takes its pre-migration backup,
//! journals the run and answers the schema block's facts; an unconfirmed
//! rollback changes nothing; a confirmed rollback puts the backup back over
//! the database and answers the restored version with every ride intact; a
//! fresh store with no backup answers `None` and is refused with the reason.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rusqlite::Connection;
use sb_adapter_store::{DATABASE_FILE_NAME, SqliteStore};
use sb_app::NO_PRE_MIGRATION_BACKUP_REASON;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{Capabilities, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

/// The newest shipped migration this build carries (migration 41: drops the
/// replication meta rows of unfinished rides, issue #801 Card 1).
const CURRENT_VERSION: u32 = 41;
/// The version before it — the store an upgrade finds (migrations 1–27, no
/// `schema_history` table yet).
const PREVIOUS_VERSION: u32 = 27;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-schema-service-{tag}-{}-{}",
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

    fn db(&self) -> PathBuf {
        self.0.join(DATABASE_FILE_NAME)
    }

    fn backups(&self) -> PathBuf {
        self.0.join("backups")
    }

    fn backup_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.backups())
            .expect("the backup folder reads")
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".db"))
            .collect();
        names.sort();
        names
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

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

fn header(ride: &str, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride_id(ride),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Control, DeviceRole::Power],
    )])
    .with_free_ride()
}

fn power_sample(seq: u64, at_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(at_ms),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    }
}

/// One finalised free ride in the store.
fn seed_free(store: &mut SqliteStore, ride: &str, started_at_epoch_ms: u64, power_w: u16) {
    let header = header(ride, started_at_epoch_ms);
    let id = ride_id(ride);
    store.open_ride(&header).expect("open the ride");
    store
        .append(&id, &[power_sample(1, 0, power_w)])
        .expect("append a sample");
    store
        .append_intervention(
            &id,
            &RideIntervention::new(
                Millis::from_millis(1_000),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("end the ride");
    store.finalise(&id).expect("finalise the ride");
}

/// Rewind a store to the schema before migration 28: drop what migrations 28
/// and 29 created and record 27 in `user_version`, exactly the file a build
/// without migration 28 left behind.
fn rewind_to_previous_version(dir: &TempDir) {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    raw.execute_batch(
        "DROP TRIGGER ride_headers_import_provenance_insert; ALTER TABLE ride_headers DROP COLUMN import_source; ALTER TABLE ride_headers DROP COLUMN import_activity_id; ALTER TABLE ride_headers DROP COLUMN import_format; DROP TABLE sync_athlete_value_proposals; DROP TABLE sync_athlete_values; DROP TABLE cluster_replication_cursors; DROP TABLE cluster_replication_tombstones; DROP TABLE cluster_replication_meta; DROP TABLE cluster_session_permits; DROP TABLE cluster_session_members; DROP TABLE cluster_session_meta; DROP TABLE cluster_link_state; DROP TABLE cluster_peers; DROP TABLE cluster_self; DROP TABLE import_audit; DROP TABLE import_state; DROP TABLE schema_history; DROP TABLE setup_state; DROP TABLE sync_field_mapping; PRAGMA user_version = 27;",
    )
    .expect("the store rewinds to the previous schema");
}

/// The schema version the file itself records.
fn file_user_version(dir: &TempDir) -> i64 {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    raw.query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("user_version reads")
}

/// How many ride headers the file holds.
fn file_ride_count(dir: &TempDir) -> i64 {
    let raw = Connection::open(dir.db()).expect("the raw connection opens");
    raw.query_row("SELECT COUNT(*) FROM ride_headers", [], |row| row.get(0))
        .expect("the ride count reads")
}

/// BE-70, PLT-09: an upgraded store answers its version, the run's from/to
/// and instant, the backup's version and the ride count of the backup; an
/// unconfirmed rollback changes nothing; a confirmed rollback puts the backup
/// back, answers the restored version and leaves every ride intact.
#[test]
fn schema_status_answers_the_upgrade_and_a_confirmed_rollback_restores_the_backup() {
    let data = TempDir::new("upgrade");
    {
        let mut store = SqliteStore::open_in_data_dir(data.path()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000, 210);
        seed_free(&mut store, "ride-b", 1_766_000_100_000, 230);
    }
    rewind_to_previous_version(&data);
    assert!(
        !data.backups().exists(),
        "no backup exists before the upgraded build opens the store"
    );

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in(&data, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens and migrates the store");

    let status = shell.schema_status().expect("the status reads");
    assert_eq!(status.version, CURRENT_VERSION, "the store ends at N+1");
    let run = status.last_migration.expect("the upgrade is journaled");
    assert_eq!(run.from_version, PREVIOUS_VERSION);
    assert_eq!(run.to_version, CURRENT_VERSION);
    assert!(
        run.migrated_at_epoch_ms > 1_600_000_000_000,
        "the run records a real instant: {}",
        run.migrated_at_epoch_ms
    );
    let backup = status.backup.expect("the pre-migration backup exists");
    assert_eq!(
        backup.version, PREVIOUS_VERSION,
        "the backup holds the version the run started from"
    );
    assert_eq!(backup.rides, 2, "the backup holds both seeded rides");
    assert!(status.rollback_available, "a backup offers the rollback");
    assert_eq!(status.rollback_unavailable_reason, None);
    let backup_files = data.backup_files();
    assert_eq!(backup_files.len(), 1, "one pre-migration backup file");
    assert!(
        backup_files[0].starts_with(&format!("statsbiker-v{PREVIOUS_VERSION}-")),
        "the backup is named for the version the run started from: {}",
        backup_files[0]
    );

    // Without `confirmed` the command refuses non-retryably and changes
    // nothing: the store still runs v28 and the backup is still the v27 copy.
    let error = shell
        .rollback_schema(false)
        .expect_err("an unconfirmed rollback is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("not confirmed"),
        "the refusal names the missing confirmation: {}",
        error.message
    );
    let unchanged = shell.schema_status().expect("the status still reads");
    assert_eq!(unchanged.version, CURRENT_VERSION);
    assert_eq!(unchanged.backup.map(|backup| backup.rides), Some(2));
    assert_eq!(file_user_version(&data), i64::from(CURRENT_VERSION));

    // With `confirmed` the backup is put back: the answer is the restored
    // version, the file records v27 and every ride of the backup is intact.
    let rolled = shell
        .rollback_schema(true)
        .expect("the rollback restores the backup");
    assert_eq!(rolled.version, PREVIOUS_VERSION, "the restored version");
    assert_eq!(file_user_version(&data), i64::from(PREVIOUS_VERSION));
    assert_eq!(
        file_ride_count(&data),
        2,
        "every ride of the backup is back"
    );
    let after = shell
        .schema_status()
        .expect("the status reads after the rollback");
    assert_eq!(after.version, PREVIOUS_VERSION);
    assert_eq!(
        after.last_migration, None,
        "the old schema has no schema_history table"
    );
    assert_eq!(
        data.backup_files(),
        backup_files,
        "the backup file stays where it is"
    );
}

/// BE-70, PLT-09, DSN-08: a fresh store takes no backup (D-V4-13). The status
/// answers the version, the run from 0 and `backup: None` with the rollback
/// disabled and the reason named; a confirmed rollback is refused
/// non-retryably with that reason and changes nothing.
#[test]
fn a_fresh_store_answers_no_backup_and_the_rollback_is_refused_with_the_reason() {
    let data = TempDir::new("fresh");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&data, clock), SLOW_TICK).expect("the shell opens");

    let status = shell.schema_status().expect("the status reads");
    assert_eq!(status.version, CURRENT_VERSION);
    let run = status.last_migration.expect("the fresh run is journaled");
    assert_eq!(run.from_version, 0, "a fresh store starts at version 0");
    assert_eq!(run.to_version, CURRENT_VERSION);
    assert_eq!(status.backup, None, "a fresh store holds no backup");
    assert!(!status.rollback_available, "the rollback is not offered");
    assert_eq!(
        status.rollback_unavailable_reason.as_deref(),
        Some(NO_PRE_MIGRATION_BACKUP_REASON),
        "the disabled action says why, never hidden"
    );
    assert!(
        !data.backups().exists(),
        "no backups folder on a fresh store"
    );

    let error = shell
        .rollback_schema(true)
        .expect_err("a store without a backup is refused");
    assert!(
        !error.retryable,
        "the refusal is permanent: {}",
        error.message
    );
    assert!(
        error.message.contains("no pre-migration backup exists"),
        "the refusal names the reason: {}",
        error.message
    );
    let still = shell.schema_status().expect("the status still reads");
    assert_eq!(still.version, CURRENT_VERSION, "nothing was rolled back");
    assert_eq!(file_user_version(&data), i64::from(CURRENT_VERSION));
}
