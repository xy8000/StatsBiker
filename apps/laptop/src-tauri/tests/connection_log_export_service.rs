//! BE-51 — the shell's `connection_log_preview` and `export_connection_log_to`
//! methods in the default build (DEV-10, RC-09, A-BLE-6).
//!
//! The feature-complete sim ride lives in `connection_log_export.rs` behind
//! the `sim` feature; this target drives the same shell methods without a
//! trainer adapter, seeding a real temp store directly and pairing the shell
//! with the testkit's fake trainer. That is the build the workspace test and
//! coverage jobs run, so the service-layer branches and error mappings are
//! exercised there too.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_export::connection_log::parse_text;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceState, EndedBy, Fault, FaultClass, FaultEvent, InterventionKind,
    Millis, RideHeader, RideId, RideIntervention, StartModeSource, Watt,
};
use sb_ports::{Capabilities, RideLogPort};
use sb_shell_laptop::{Runtime, Shell, local_stamp};
use sb_testkit::{FakeTrainer, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-connlog-service-{tag}-{}-{}",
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
const HOUR_MS: u64 = 3_600_000;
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

fn header(ride: &RideId, started_at_epoch_ms: u64) -> RideHeader {
    RideHeader::at_start(
        ride.clone(),
        started_at_epoch_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_free_ride()
}

fn device_entry(at_ms: i64, to: DeviceState) -> sb_domain::ConnectionLogEntry {
    sb_domain::ConnectionLogEntry::device(
        Millis::from_millis(at_ms),
        DeviceId::new("kickr"),
        DeviceState::Idle,
        to,
    )
}

fn timeout_entry(at_ms: i64) -> sb_domain::ConnectionLogEntry {
    sb_domain::ConnectionLogEntry::from_fault_event(&FaultEvent::Detected {
        at: Millis::from_millis(at_ms),
        fault: Fault::WriteTimeout,
        class: FaultClass::Transient,
        target: watts(200),
        measured_w: None,
    })
}

fn end_and_finalise(store: &mut SqliteStore, ride: &RideId, at_ms: i64) {
    store
        .append_intervention(
            ride,
            &RideIntervention::new(
                Millis::from_millis(at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(ride).expect("the ride finalises");
}

/// A finalised ride carrying three connection-log rows (connect, timeout
/// fault, disconnect).
fn seed_logged_ride(store: &mut SqliteStore, raw_id: &str, started_at_epoch_ms: u64) -> RideId {
    let ride = RideId::new(raw_id).unwrap();
    store
        .open_ride(&header(&ride, started_at_epoch_ms))
        .expect("the ride opens");
    store
        .append_connection_entry(&ride, &device_entry(0, DeviceState::Ready))
        .expect("the connect row commits");
    store
        .append_connection_entry(&ride, &timeout_entry(1_000))
        .expect("the timeout row commits");
    store
        .append_connection_entry(&ride, &device_entry(2_000, DeviceState::Lost))
        .expect("the disconnect row commits");
    end_and_finalise(store, &ride, 3_000);
    ride
}

/// A finalised ride whose connection log is empty.
fn seed_silent_ride(store: &mut SqliteStore, raw_id: &str, started_at_epoch_ms: u64) -> RideId {
    let ride = RideId::new(raw_id).unwrap();
    store
        .open_ride(&header(&ride, started_at_epoch_ms))
        .expect("the ride opens");
    end_and_finalise(store, &ride, 1_000);
    ride
}

/// The comparable shape of one connection-log row: timestamp, kind word and
/// the sorted `(key, value)` fields.
type Signature = (i64, &'static str, Vec<(String, String)>);

fn signature(entry: &sb_domain::ConnectionLogEntry) -> Signature {
    let mut fields: Vec<(String, String)> = entry
        .fields()
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    fields.sort();
    (entry.at.as_millis(), entry.kind(), fields)
}

fn json_signatures(json: &str) -> Vec<Signature> {
    let value: serde_json::Value = serde_json::from_str(json).expect("valid JSON");
    value["entries"]
        .as_array()
        .expect("an entries array")
        .iter()
        .map(|entry| {
            let mut fields: Vec<(String, String)> = entry["fields"]
                .as_object()
                .expect("a fields object")
                .iter()
                .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
                .collect();
            fields.sort();
            let kind: &'static str = match entry["kind"].as_str().unwrap() {
                "device" => "device",
                "setpoint" => "setpoint",
                "fault" => "fault",
                "notice" => "notice",
                "reconnect" => "reconnect",
                other => panic!("unknown kind {other}"),
            };
            (entry["atMs"].as_i64().unwrap(), kind, fields)
        })
        .collect()
}

#[test]
fn shell_connection_log_preview_reports_the_newest_logged_ride_and_both_names() {
    let dir = TempDir::new("preview");
    let mut seed = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let logged = seed_logged_ride(&mut seed, "ride-logged", EPOCH_MS);
    // A newer finalised ride without a log is skipped.
    seed_silent_ride(&mut seed, "ride-silent", EPOCH_MS + HOUR_MS);
    // A still newer unfinished ride with no finalisation row is not listed.
    let unfinished = RideId::new("ride-unfinished").unwrap();
    seed.open_ride(&header(&unfinished, EPOCH_MS + 2 * HOUR_MS))
        .expect("the unfinished ride opens");
    drop(seed);
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens for the read");

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");
    let record = store.read_record(&logged).unwrap().unwrap();
    let stamp = local_stamp(record.header.started_at_epoch_ms).unwrap();

    let json = shell
        .connection_log_preview("json")
        .expect("a logged ride has a preview");
    assert_eq!(json.format, "json");
    assert_eq!(json.ride_id.as_deref(), Some(logged.as_str()));
    assert_eq!(json.entry_count, record.connection_log.len() as u32);
    assert_eq!(
        json.suggested_file_name.as_deref(),
        Some(format!("{stamp}_connection-log.json").as_str())
    );

    let text = shell
        .connection_log_preview("text")
        .expect("the text preview reads");
    assert_eq!(text.format, "text");
    assert_eq!(text.ride_id, json.ride_id);
    assert_eq!(text.entry_count, json.entry_count);
    assert_eq!(
        text.suggested_file_name.as_deref(),
        Some(format!("{stamp}_connection-log.txt").as_str()),
        "the suggested name is format-specific: txt, not text"
    );

    // An unknown format word is refused non-retryable.
    let refused = shell
        .connection_log_preview("csv")
        .expect_err("an unknown format is refused");
    assert!(!refused.retryable, "{}", refused.message);
    assert!(refused.message.contains("json"), "{}", refused.message);

    shell.shutdown();
}

#[test]
fn shell_connection_log_preview_without_a_logged_ride_is_the_null_shape() {
    let dir = TempDir::new("no-log");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    for format in ["json", "text"] {
        let preview = shell
            .connection_log_preview(format)
            .expect("no ride with a log is a state, not an error");
        assert_eq!(preview.format, format);
        assert_eq!(preview.ride_id, None);
        assert_eq!(preview.entry_count, 0);
        assert_eq!(preview.suggested_file_name, None);
    }

    // A finalised ride whose log is empty is still no logged ride.
    let mut seed = SqliteStore::open_in_data_dir(dir.path()).expect("the seed store opens");
    seed_silent_ride(&mut seed, "ride-silent", EPOCH_MS);
    let preview = shell
        .connection_log_preview("json")
        .expect("a logless ride keeps the no-ride state");
    assert_eq!(preview.ride_id, None);
    assert_eq!(preview.entry_count, 0);
    assert_eq!(preview.suggested_file_name, None);

    shell.shutdown();
}

#[test]
fn shell_connection_log_export_writes_both_formats_atomically_and_leaves_the_store_unchanged() {
    let data_dir = TempDir::new("data");
    let export_dir = TempDir::new("dest");
    let mut seed = SqliteStore::open_in_data_dir(data_dir.path()).expect("the seed store opens");
    let ride = seed_logged_ride(&mut seed, "ride-logged", EPOCH_MS);
    drop(seed);
    let store = SqliteStore::open_in_data_dir(data_dir.path()).expect("the store opens");
    let record = store.read_record(&ride).unwrap().unwrap();
    let finalised = store.finalisation(&ride).unwrap().unwrap();
    let data_entries = data_dir.entries();

    let clock = Arc::new(ManualClock::new(EPOCH_MS + HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&data_dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    // JSON written to an athlete-chosen, renamed path.
    let json_path = export_dir.path().join("my-connection-log.json");
    let json = shell
        .export_connection_log_to(ride.as_str(), "json", json_path.to_str().unwrap())
        .expect("the JSON export writes");
    assert_eq!(json.format, "json");
    assert_eq!(json.file_name, "my-connection-log.json");
    assert_eq!(json.place, json_path.to_str().unwrap());
    assert_eq!(json.entry_count as usize, record.connection_log.len());
    let json_bytes = fs::read(&json_path).expect("the JSON file exists");
    assert!(
        !json_bytes.is_empty(),
        "the export is larger than zero bytes"
    );
    assert_eq!(json.byte_count, json_bytes.len() as u64);
    let json_text = String::from_utf8(json_bytes).expect("the JSON export is UTF-8");

    // Plain text written to a second chosen path.
    let text_path = export_dir.path().join("my-connection-log.txt");
    let text = shell
        .export_connection_log_to(ride.as_str(), "text", text_path.to_str().unwrap())
        .expect("the text export writes");
    assert_eq!(text.format, "text");
    assert_eq!(text.file_name, "my-connection-log.txt");
    assert_eq!(text.place, text_path.to_str().unwrap());
    assert_eq!(text.entry_count, json.entry_count);
    let text_bytes = fs::read(&text_path).expect("the text file exists");
    assert!(
        !text_bytes.is_empty(),
        "the export is larger than zero bytes"
    );
    assert_eq!(text.byte_count, text_bytes.len() as u64);
    let text_str = String::from_utf8(text_bytes).expect("the text export is UTF-8");

    // Decoded entries are the stored rows, and the two formats agree on them.
    let parsed = parse_text(&text_str).expect("the text export parses");
    assert_eq!(parsed.ride.as_deref(), Some(ride.as_str()));
    assert_eq!(parsed.entries, record.connection_log);
    let json_value: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(json_value["version"], 1);
    assert_eq!(json_value["ride"], ride.as_str());
    assert_eq!(
        json_value["entries"].as_array().unwrap().len(),
        parsed.entries.len()
    );
    let mut text_signatures = parsed.entries.iter().map(signature).collect::<Vec<_>>();
    text_signatures.sort();
    let mut json_sigs = json_signatures(&json_text);
    json_sigs.sort();
    assert_eq!(
        text_signatures, json_sigs,
        "both exports carry the same rows"
    );
    assert!(
        text_str.contains("to=lost"),
        "the disconnect line is in the export"
    );
    assert!(
        text_str.contains("fault=write_timeout"),
        "the timeout line is in the export"
    );
    assert!(json_text.contains("\"to\":\"lost\""));

    // Exactly the two chosen files landed in the destination, no temp file.
    assert_eq!(
        export_dir.entries(),
        vec![
            "my-connection-log.json".to_owned(),
            "my-connection-log.txt".to_owned()
        ]
    );

    // The store is unchanged by the exports: same record, same finalisation
    // row, no new file in the data dir.
    assert_eq!(store.read_record(&ride).unwrap().unwrap(), record);
    assert_eq!(store.finalisation(&ride).unwrap().unwrap(), finalised);
    assert_eq!(data_dir.entries(), data_entries);

    shell.shutdown();
}

#[test]
fn shell_connection_log_export_refuses_bad_rides_formats_and_destinations() {
    let data_dir = TempDir::new("data");
    let export_dir = TempDir::new("dest");
    let mut seed = SqliteStore::open_in_data_dir(data_dir.path()).expect("the seed store opens");
    let ride = seed_logged_ride(&mut seed, "ride-logged", EPOCH_MS);
    // An unfinished ride with a log: opened, logged, never finalised.
    let unfinished = RideId::new("ride-unfinished").unwrap();
    seed.open_ride(&header(&unfinished, EPOCH_MS + HOUR_MS))
        .expect("the unfinished ride opens");
    seed.append_connection_entry(&unfinished, &device_entry(0, DeviceState::Ready))
        .expect("the unfinished row commits");
    drop(seed);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&data_dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let target = export_dir.path().join("never.json");
    let target_path = target.to_str().unwrap();

    // Unknown and unfinished rides are non-retryable refusals.
    for refused_ride in ["ride-missing", "", unfinished.as_str()] {
        let refused = shell
            .export_connection_log_to(refused_ride, "json", target_path)
            .expect_err("an unknown or unfinished ride is refused");
        assert!(!refused.retryable, "{refused_ride}: {}", refused.message);
    }

    // An unknown format word is refused before anything is read or written.
    let bad_format = shell
        .export_connection_log_to(ride.as_str(), "csv", target_path)
        .expect_err("an unknown format is refused");
    assert!(!bad_format.retryable, "{}", bad_format.message);

    // Empty and blank destination paths are refused.
    for empty in ["", "   "] {
        let refused = shell
            .export_connection_log_to(ride.as_str(), "json", empty)
            .expect_err("an empty destination is refused");
        assert!(!refused.retryable, "{}", refused.message);
        assert!(refused.message.contains("empty"), "{}", refused.message);
    }

    // A directory destination and a missing parent directory are permanent
    // export-write errors.
    let directory_error = shell
        .export_connection_log_to(ride.as_str(), "text", export_dir.path().to_str().unwrap())
        .expect_err("a directory is not a file destination");
    assert!(!directory_error.retryable, "{}", directory_error.message);
    let missing = export_dir.path().join("missing").join("out.txt");
    let missing_error = shell
        .export_connection_log_to(ride.as_str(), "text", missing.to_str().unwrap())
        .expect_err("a missing parent directory is refused");
    assert!(!missing_error.retryable, "{}", missing_error.message);
    assert!(!export_dir.path().join("missing").exists());

    // A read-only destination directory: non-retryable and nothing left in it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let read_only = export_dir.path().join("readonly");
        fs::create_dir_all(&read_only).unwrap();
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
        let refused = shell
            .export_connection_log_to(
                ride.as_str(),
                "json",
                read_only.join("out.json").to_str().unwrap(),
            )
            .expect_err("a read-only directory is refused");
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!refused.retryable, "{}", refused.message);
        assert_eq!(
            fs::read_dir(&read_only).unwrap().count(),
            0,
            "no temp or partial file is left in the unwritable directory"
        );
    }

    // None of the refusals left a file behind.
    assert_eq!(
        export_dir.entries(),
        vec!["readonly".to_owned()],
        "only the read-only probe dir exists, no export or temp file"
    );

    shell.shutdown();
}
