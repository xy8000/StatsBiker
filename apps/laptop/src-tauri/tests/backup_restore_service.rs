//! BE-73 — the shell's `backup_store` and `restore_backup` methods in the
//! default build (DATA-10, D-V4-13). The build the workspace test and
//! coverage jobs run: a seeded temp store, a backup file, a fresh temp data
//! dir, and the reopened store's ride count and summary.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_store::{SqliteStore, TemplateFolder};
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    build_plan, starter_templates,
};
use sb_ipc::HistoryQueryDto;
use sb_ports::{Capabilities, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeTrainer, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-backup-service-{tag}-{}-{}",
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

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .expect("the temp dir is readable")
            .map(|entry| {
                entry
                    .expect("a readable entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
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

fn runtime_in_memory(clock: Arc<ManualClock>) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open(":memory:").expect("the in-memory store opens"),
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

fn trainer_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Control,
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

/// Seed one finalised planned ride at FTP 225 with max HR 185 into the store
/// of `dir`, and seed the starter template folder beside it.
fn seed_store(dir: &TempDir, raw_id: &str) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(plan.checksum())
    .with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()))
    .with_devices(vec![trainer_device()]);
    store
        .open_planned_ride(&header, &snapshot)
        .expect("the planned ride opens");
    let rows: Vec<Sample> = (0..5).map(|i| sample(i + 1, i as i64 * 500, 200)).collect();
    store.append(&ride, &rows).expect("the samples commit");
    store
        .append_intervention(
            &ride,
            &RideIntervention::new(
                Millis::from_millis(2_500),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(&ride).expect("the ride finalises");
    let _templates = TemplateFolder::open_in_data_dir(dir.path(), &store)
        .expect("the starter folder seeds beside the store");
    ride
}

fn all_rides_query() -> HistoryQueryDto {
    HistoryQueryDto {
        range: "all".to_owned(),
        workout_id: None,
        sort: "newest".to_owned(),
    }
}

fn write_document(path: &Path, document: &str) {
    fs::write(path, document).expect("the test document is written");
}

#[test]
fn backup_store_writes_a_v2_document_and_refuses_bad_destinations() {
    let data = TempDir::new("backup-data");
    seed_store(&data, "ride-planned");
    let dest = TempDir::new("backup-dest");
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in(&data, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");

    // Empty and blank destinations are refused non-retryably before a write.
    for bad in ["", "   "] {
        let error = shell
            .backup_store(bad)
            .expect_err("an empty destination is refused");
        assert!(!error.retryable, "{}", error.message);
        assert!(error.message.contains("empty"), "{}", error.message);
    }

    // A missing parent directory is a permanent write error that leaves no
    // partial file and no temp file behind.
    let missing = dest.path().join("absent").join("backup.json");
    let error = shell
        .backup_store(missing.to_str().unwrap())
        .expect_err("a missing directory is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(dest.entries().is_empty(), "no partial or temp file is left");

    // A directory as the destination is refused and the directory stays whole.
    let error = shell
        .backup_store(dest.path().to_str().unwrap())
        .expect_err("a directory destination is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(dest.entries().is_empty());

    // A successful backup writes the chosen path: > 0 bytes, valid v2 JSON
    // with the seeded ride.
    let target = dest.path().join("statsbiker-backup-20261216-180512.json");
    let written = shell
        .backup_store(target.to_str().unwrap())
        .expect("the backup writes");
    assert_eq!(written.file_name, "statsbiker-backup-20261216-180512.json");
    assert_eq!(written.place, target.to_str().unwrap());
    assert_eq!(written.ride_count, 1);
    assert!(written.byte_count > 0);
    let bytes = fs::read(&target).expect("the backup file exists");
    assert_eq!(bytes.len() as u64, written.byte_count);
    let parsed: serde_json::Value = serde_json::from_slice(&bytes).expect("the backup is JSON");
    assert_eq!(parsed["format_version"], 2);
    assert_eq!(
        parsed["rides"].as_array().expect("rides is an array").len(),
        1
    );
    assert!(parsed["settings"].is_object());
    assert_eq!(
        dest.entries(),
        vec!["statsbiker-backup-20261216-180512.json"]
    );

    // A second dump is byte-identical (the document is deterministic).
    let second = dest.path().join("second.json");
    shell
        .backup_store(second.to_str().unwrap())
        .expect("the second backup writes");
    assert_eq!(fs::read(&second).unwrap(), bytes);

    shell.shutdown();
}

#[test]
fn restore_backup_refuses_without_confirmation_a_bad_source_and_a_newer_document_before_any_write()
{
    let source_dir = TempDir::new("restore-source");
    seed_store(&source_dir, "ride-planned");
    let backup_dir = TempDir::new("restore-backup");
    let backup = backup_dir.path().join("backup.json");
    let data_clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let source_shell =
        Shell::from_runtime(runtime_in(&source_dir, Arc::clone(&data_clock)), SLOW_TICK)
            .expect("the source shell opens");
    source_shell
        .backup_store(backup.to_str().unwrap())
        .expect("the backup writes");
    source_shell.shutdown();

    let fresh = TempDir::new("restore-fresh");
    let shell = Shell::from_runtime(runtime_in(&fresh, Arc::clone(&data_clock)), SLOW_TICK)
        .expect("the fresh shell opens");
    let before = fresh.entries();

    // Without `confirmed` nothing is read or written.
    let error = shell
        .restore_backup(backup.to_str().unwrap(), false)
        .expect_err("an unconfirmed restore is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(error.message.contains("not confirmed"), "{}", error.message);
    assert_eq!(fresh.entries(), before);

    // Empty, blank and missing sources are refused non-retryably.
    for bad in ["", "   "] {
        let error = shell
            .restore_backup(bad, true)
            .expect_err("an empty source is refused");
        assert!(!error.retryable, "{}", error.message);
        assert!(error.message.contains("empty"), "{}", error.message);
        assert_eq!(fresh.entries(), before);
    }
    let missing = backup_dir.path().join("absent.json");
    let error = shell
        .restore_backup(missing.to_str().unwrap(), true)
        .expect_err("a missing source is refused");
    assert!(!error.retryable, "{}", error.message);
    assert_eq!(fresh.entries(), before);

    // A newer format version is refused non-retryably before any write; the
    // store stays fresh and the directory is untouched.
    let newer = backup_dir.path().join("newer.json");
    write_document(&newer, r#"{"format_version":3,"rides":[]}"#);
    let error = shell
        .restore_backup(newer.to_str().unwrap(), true)
        .expect_err("a newer document is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("format version 3"),
        "{}",
        error.message
    );
    assert!(error.message.contains("newer"), "{}", error.message);
    assert_eq!(fresh.entries(), before);
    assert_eq!(
        shell
            .ride_history(&all_rides_query())
            .expect("the store answers")
            .matched_count,
        0
    );

    // A malformed document is refused non-retryably too, with nothing written.
    let malformed = backup_dir.path().join("malformed.json");
    write_document(&malformed, "not a full-store document");
    let error = shell
        .restore_backup(malformed.to_str().unwrap(), true)
        .expect_err("a malformed document is refused");
    assert!(!error.retryable, "{}", error.message);
    assert_eq!(fresh.entries(), before);

    shell.shutdown();
}

#[test]
fn restoring_into_the_live_non_fresh_store_is_refused() {
    let data = TempDir::new("live-data");
    let ride = seed_store(&data, "ride-planned");
    let backup_dir = TempDir::new("live-backup");
    let backup = backup_dir.path().join("backup.json");
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in(&data, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens");
    shell
        .backup_store(backup.to_str().unwrap())
        .expect("the backup writes");

    let error = shell
        .restore_backup(backup.to_str().unwrap(), true)
        .expect_err("restoring into a store with rides is refused");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("fresh instance only"),
        "{}",
        error.message
    );
    assert!(error.message.contains("1 ride"), "{}", error.message);

    // The live store stays whole: the ride is still there and readable.
    let history = shell
        .ride_history(&all_rides_query())
        .expect("the live store answers");
    assert_eq!(history.matched_count, 1);
    assert_eq!(history.rides[0].ride_id, ride.as_str());
    assert!(shell.ride_detail(ride.as_str()).is_ok());

    shell.shutdown();
}

#[test]
fn a_successful_restore_into_a_fresh_dir_answers_the_report_and_reopens_with_the_same_ride() {
    let source = TempDir::new("restore-src-success");
    let ride = seed_store(&source, "ride-planned");
    let backup_dir = TempDir::new("restore-success-backup");
    let backup = backup_dir
        .path()
        .join("statsbiker-backup-20261216-180512.json");
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let source_shell = Shell::from_runtime(runtime_in(&source, Arc::clone(&clock)), SLOW_TICK)
        .expect("the source shell opens");
    let original_summary = source_shell
        .ride_detail(ride.as_str())
        .expect("the seeded ride has a summary");
    source_shell
        .backup_store(backup.to_str().unwrap())
        .expect("the backup writes");
    source_shell.shutdown();

    let fresh = TempDir::new("restore-success-fresh");
    let shell = Shell::from_runtime(runtime_in(&fresh, Arc::clone(&clock)), SLOW_TICK)
        .expect("the fresh shell opens");
    let report = shell
        .restore_backup(backup.to_str().unwrap(), true)
        .expect("the restore succeeds into the fresh directory");
    assert_eq!(report.format_version, 2);
    assert_eq!(report.rides, 1);
    assert_eq!(report.templates, 5);
    assert!(report.settings);
    assert_eq!(report.skipped_operational, 0);

    // The reopened shell still answers from the restored store.
    let live = shell
        .ride_history(&all_rides_query())
        .expect("the restored shell answers");
    assert_eq!(live.matched_count, 1);
    assert_eq!(live.rides[0].ride_id, ride.as_str());
    // No restore placeholder or safety directory is left beside the data dir.
    assert!(
        fresh
            .entries()
            .iter()
            .all(|name| !name.starts_with('.') && !name.contains("restore")),
        "{:?}",
        fresh.entries()
    );
    shell.shutdown();
    drop(shell);

    // A following open of the fresh directory returns the same ride count
    // and the same summary.
    let reopened = Shell::from_runtime(runtime_in(&fresh, Arc::clone(&clock)), SLOW_TICK)
        .expect("the restored directory opens");
    let history = reopened
        .ride_history(&all_rides_query())
        .expect("the restored store answers");
    assert_eq!(history.matched_count, 1);
    assert_eq!(history.rides[0].ride_id, ride.as_str());
    let summary = reopened
        .ride_detail(ride.as_str())
        .expect("the restored ride has its summary");
    assert_eq!(summary, original_summary);
    reopened.shutdown();
}

#[test]
fn a_store_without_a_data_directory_refuses_backup_and_restore() {
    let dest = TempDir::new("memory-backup");
    let doc = dest.path().join("doc.json");
    write_document(&doc, r#"{"format_version":2,"rides":[]}"#);
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in_memory(Arc::clone(&clock)), SLOW_TICK)
        .expect("the in-memory shell opens");

    let target = dest.path().join("backup.json");
    let error = shell
        .backup_store(target.to_str().unwrap())
        .expect_err("a store with no data directory has no template folder or backup place");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("no data directory"),
        "{}",
        error.message
    );
    assert!(!target.exists());

    let error = shell
        .restore_backup(doc.to_str().unwrap(), true)
        .expect_err("a store with no data directory is no restore target");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("no data directory"),
        "{}",
        error.message
    );
    shell.shutdown();
}

#[test]
fn backup_store_refuses_when_the_template_folder_cannot_open() {
    let data = TempDir::new("backup-broken-folder");
    fs::write(data.path().join("workouts"), b"not a directory").expect("the blocking file exists");
    let dest = TempDir::new("backup-broken-dest");
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in(&data, clock), SLOW_TICK)
        .expect("the shell opens over the store");
    let target = dest.path().join("backup.json");
    let error = shell
        .backup_store(target.to_str().unwrap())
        .expect_err("an unreadable template folder refuses the dump");
    assert!(!error.retryable, "{}", error.message);
    assert!(dest.entries().is_empty());
    shell.shutdown();
}

#[cfg(unix)]
#[test]
fn a_restore_reports_a_failed_staging_directory_as_non_retryable() {
    use std::os::unix::fs::PermissionsExt;

    let outer = TempDir::new("restore-staging-parent");
    let data_dir = outer.path().join("data");
    fs::create_dir_all(&data_dir).expect("the nested data dir is created");
    let data = TempDir(data_dir);
    let doc_dir = TempDir::new("restore-staging-doc");
    let doc = doc_dir.path().join("doc.json");
    write_document(&doc, r#"{"format_version":2,"rides":[]}"#);
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in(&data, clock), SLOW_TICK)
        .expect("the shell opens over the fresh store");

    // A read-only parent refuses to create the staging directory beside the
    // data directory; the restore fails non-retryably instead of panicking or
    // reporting a retryable error.
    let original = fs::metadata(outer.path()).unwrap().permissions();
    let mut read_only = original.clone();
    read_only.set_mode(0o555);
    fs::set_permissions(outer.path(), read_only).expect("the parent is read-only");
    let error = shell
        .restore_backup(doc.to_str().unwrap(), true)
        .expect_err("the staging directory cannot be prepared");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("restore staging"),
        "{}",
        error.message
    );
    fs::set_permissions(outer.path(), original).expect("the parent is writable again");
    shell.shutdown();
}

#[test]
fn a_failed_restore_puts_the_fresh_store_back_and_reopens_it() {
    let backup_dir = TempDir::new("restore-fail-backup");
    // Passes the format-version check but is not a full-store document the
    // adapter can restore: the restore fails after the fresh store was set
    // aside and the shell must put it back and reopen it.
    let corrupt = backup_dir.path().join("corrupt.json");
    write_document(&corrupt, r#"{"format_version":2,"rides":[]}"#);

    let fresh = TempDir::new("restore-fail-fresh");
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3_600_000));
    let shell = Shell::from_runtime(runtime_in(&fresh, Arc::clone(&clock)), SLOW_TICK)
        .expect("the fresh shell opens");
    let error = shell
        .restore_backup(corrupt.to_str().unwrap(), true)
        .expect_err("a corrupt document aborts the restore");
    assert!(!error.retryable, "{}", error.message);

    // The fresh store is open again and holds no ride; the shell still
    // answers the history read, and no restore scratch directory is left.
    let history = shell
        .ride_history(&all_rides_query())
        .expect("the reopened fresh store answers");
    assert_eq!(history.matched_count, 0);
    assert!(
        fresh
            .entries()
            .iter()
            .all(|name| !name.starts_with('.') && !name.contains("restore")),
        "{:?}",
        fresh.entries()
    );
    assert!(
        fresh.entries().iter().any(|name| name == "statsbiker.db"),
        "{:?}",
        fresh.entries()
    );
    shell.shutdown();
}
