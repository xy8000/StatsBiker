//! BE-78 — the diagnostics read and the report export in the default build
//! (PLT-10, PLT-12, DSN-09, Q52 = a).
//!
//! Without the `sim` feature the shell is driven with `FakeTrainer` and the
//! testkit doubles: the diagnostics read answers the build version, the
//! schema version, the edge-read storage facts (bytes, free space, ride and
//! template counts), the five capability rows from the probe double (flipped
//! answers change the next call), the connection-log entry and — once a
//! destination is configured — the sync summary without the key.
//! `export_diagnostics("json"|"text")` writes both files > 0 bytes whose
//! entries agree (DEV-10) and neither carries the credential; an unknown
//! format, an empty path and an unwritable directory are non-retryable
//! refusals that leave no temp file; the loopback fake server sees zero
//! connections and zero requests.
//!
//! The `sim` counterpart is `tests/diagnostics.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_export::{ParsedReportEntry, parse_diagnostics_text};
use sb_adapter_store::{CURRENT_SCHEMA_VERSION, SqliteStore};
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, Sample, SourceId, StartModeSource, Watt,
};
use sb_ports::{Capabilities, ClockPort, HostCapabilities, LocalNetworkAccess, RideLogPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
const DUMMY_KEY: &str = "test-key-not-real";

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-diagnostics-service-{tag}-{}-{}",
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

/// A shell over `dir` with the given probe, the hand-advanced clock and the
/// fake server as the upload destination.
fn shell_in(dir: &TempDir, probe: FakeProbe, base_url: String) -> Shell {
    let runtime = Runtime {
        clock: Arc::new(ManualClock::new(EPOCH_MS)) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(probe),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(InMemorySecrets::new()),
    };
    Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens")
}

fn quiet_probe() -> FakeProbe {
    FakeProbe::new(HostCapabilities {
        ble: false,
        ant: false,
        background_recording: false,
        notifications: false,
        local_network: LocalNetworkAccess::NotAsked,
    })
}

fn json_entries(json: &str) -> Vec<ParsedReportEntry> {
    let value: serde_json::Value = serde_json::from_str(json).expect("the JSON report is valid");
    assert_eq!(value["version"], 1);
    value["entries"]
        .as_array()
        .expect("an entries array")
        .iter()
        .map(|entry| {
            let mut fields: Vec<(String, String)> = entry["fields"]
                .as_object()
                .expect("a fields object")
                .iter()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        stable_value(key, value.as_str().expect("a string value").to_owned()),
                    )
                })
                .collect();
            // A JSON object has no field order: compare the field set.
            fields.sort();
            ParsedReportEntry {
                entry: entry["entry"].as_str().expect("an entry word").to_owned(),
                fields,
            }
        })
        .collect()
}

/// The text report parsed back with its fields sorted, comparable with the
/// JSON object's field set.
fn text_entries(text: &str) -> Vec<ParsedReportEntry> {
    let mut entries = parse_diagnostics_text(text).expect("the text report parses");
    for entry in &mut entries {
        entry.fields.sort();
        for (key, value) in &mut entry.fields {
            *value = stable_value(key, std::mem::take(value));
        }
    }
    entries
}

/// The one volatile fact of the two exports: each export reads the volume's
/// free space again, so two exports of the same shell seconds apart can differ
/// in `free_bytes` alone. Everything else must agree entry for entry.
fn stable_value(key: &str, value: String) -> String {
    if key == "free_bytes" {
        let bytes: u64 = value.parse().expect("free_bytes is a byte count");
        assert!(bytes > 0, "the free space is read, never a zero");
        return "<free>".to_owned();
    }
    // Issue 756: `uptimeMs` is the live process uptime, so the second export
    // reads a slightly later number; it must still be a millisecond count.
    if key == "uptimeMs" {
        let _ms: u64 = value.parse().expect("uptimeMs is a millisecond count");
        return "<uptime>".to_owned();
    }
    value
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn ride_id(raw: &str) -> RideId {
    RideId::new(raw).unwrap()
}

/// One finalised free ride written into the store before the shell opens it.
fn seed_free(store: &mut SqliteStore, ride: &str, started_at_epoch_ms: u64) {
    let id = ride_id(ride);
    let header = RideHeader::at_start(
        id.clone(),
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
    .with_free_ride();
    store.open_ride(&header).expect("open the ride");
    let sample = Sample {
        seq: 1,
        at: Millis::from_millis(0),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(210)),
        cadence_rpm: Some(90),
        heart_rate_bpm: None,
        speed_kmh: None,
    };
    store.append(&id, &[sample]).expect("append one sample");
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

#[test]
fn a_fresh_shell_answers_diagnostics_and_exports_both_formats_with_parity() {
    let data = TempDir::new("data");
    let dest = TempDir::new("dest");
    let server = FakeIntervalsServer::start();
    let probe = quiet_probe();
    let shell = shell_in(&data, probe.clone(), server.base_url());

    // --- a fresh install, every capability false ---------------------------
    let fresh = shell
        .diagnostics()
        .expect("the fresh diagnostics read answers");
    assert_eq!(fresh.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(fresh.schema_version, CURRENT_SCHEMA_VERSION);
    assert!(
        fresh.storage.database_bytes > 0,
        "the database file is read"
    );
    assert!(
        fresh.storage.free_bytes > 0,
        "the volume's free space is read"
    );
    assert_eq!(fresh.storage.ride_count, 0);
    assert_eq!(fresh.storage.template_count, 5);
    let rows: Vec<(&str, &str)> = fresh
        .capabilities
        .iter()
        .map(|row| (row.row, row.state))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("ble", "notOnThisDevice"),
            ("ant", "notOnThisDevice"),
            ("backgroundRecording", "notOnThisDevice"),
            ("notifications", "notAsked"),
            ("localNetwork", "notAsked"),
        ]
    );
    assert_eq!(fresh.connection_log.format, "json");
    assert_eq!(fresh.connection_log.ride_id, None);
    assert_eq!(fresh.connection_log.entry_count, 0);
    assert_eq!(fresh.connection_log.suggested_file_name, None);
    assert_eq!(fresh.sync_summary, None);

    // --- flipping the probe changes the next call --------------------------
    probe.set_answer(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: true,
        notifications: true,
        local_network: LocalNetworkAccess::Allowed,
    });
    let flipped = shell.diagnostics().expect("the flipped read answers");
    let flipped_rows: Vec<(&str, &str)> = flipped
        .capabilities
        .iter()
        .map(|row| (row.row, row.state))
        .collect();
    assert_eq!(
        flipped_rows,
        vec![
            ("ble", "available"),
            ("ant", "notOnThisDevice"),
            ("backgroundRecording", "allowed"),
            ("notifications", "allowed"),
            ("localNetwork", "allowed"),
        ]
    );

    // --- export both formats to chosen paths --------------------------------
    let json_path = dest.path().join("diagnostics.json");
    let json = shell
        .export_diagnostics("json", json_path.to_str().unwrap())
        .expect("the JSON report writes");
    assert_eq!(json.format, "json");
    assert_eq!(json.file_name, "diagnostics.json");
    assert_eq!(json.place, json_path.to_str().unwrap());
    let json_bytes = fs::read(&json_path).expect("the JSON file exists");
    assert!(!json_bytes.is_empty(), "the JSON report is > 0 bytes");
    assert_eq!(json.byte_count, json_bytes.len() as u64);
    let json_text = String::from_utf8(json_bytes).expect("the JSON report is UTF-8");

    let text_path = dest.path().join("diagnostics.txt");
    let text = shell
        .export_diagnostics("text", text_path.to_str().unwrap())
        .expect("the text report writes");
    assert_eq!(text.format, "text");
    assert_eq!(text.file_name, "diagnostics.txt");
    let text_bytes = fs::read(&text_path).expect("the text file exists");
    assert!(!text_bytes.is_empty(), "the text report is > 0 bytes");
    assert_eq!(text.byte_count, text_bytes.len() as u64);
    let text_str = String::from_utf8(text_bytes).expect("the text report is UTF-8");

    let from_json = json_entries(&json_text);
    let from_text = text_entries(&text_str);
    assert_eq!(
        from_text, from_json,
        "both exports carry the same entries — DEV-10 parity"
    );
    assert_eq!(
        from_json[0]
            .fields
            .iter()
            .find(|(key, _)| key == "version")
            .map(|(_, value)| value.as_str()),
        Some(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        from_json[0]
            .fields
            .iter()
            .find(|(key, _)| key == "commit")
            .map(|(_, value)| value.as_str()),
        Some(option_env!("GITHUB_SHA").unwrap_or("unknown"))
    );
    assert_eq!(from_json[1].entry, "platform");
    assert_eq!(
        from_json[1]
            .fields
            .iter()
            .find(|(key, _)| key == "shell")
            .map(|(_, value)| value.as_str()),
        Some("laptop")
    );
    assert_eq!(from_json[2].entry, "process");
    assert_eq!(from_json[3].entry, "startup");
    assert_eq!(from_json[4].fields[0].1, CURRENT_SCHEMA_VERSION.to_string());
    assert!(text_str.starts_with("# statsbiker diagnostics report v1\n"));
    assert!(text_str.contains("capability\trow=ble\tstate=available"));
    assert!(text_str.contains("capability\trow=backgroundRecording\tstate=allowed"));
    assert_eq!(
        dest.entries(),
        vec!["diagnostics.json".to_owned(), "diagnostics.txt".to_owned()]
    );

    // --- refusals: non-retryable, no temp or partial file --------------------
    let refused_format = shell
        .export_diagnostics("xml", dest.path().join("never.xml").to_str().unwrap())
        .expect_err("an unknown format is refused");
    assert!(!refused_format.retryable, "{}", refused_format.message);
    let refused_empty = shell
        .export_diagnostics("json", "  ")
        .expect_err("an empty destination is refused");
    assert!(!refused_empty.retryable, "{}", refused_empty.message);
    assert!(refused_empty.message.contains("empty"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let read_only = dest.path().join("readonly");
        fs::create_dir_all(&read_only).unwrap();
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
        let destination = read_only.join("out.txt");
        let refused = shell
            .export_diagnostics("text", destination.to_str().unwrap())
            .expect_err("a read-only directory is refused");
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!refused.retryable, "{}", refused.message);
        assert_eq!(
            fs::read_dir(&read_only).unwrap().count(),
            0,
            "no temp or partial file is left in the unwritable directory"
        );
    }
    assert_eq!(
        dest.entries(),
        vec![
            "diagnostics.json".to_owned(),
            "diagnostics.txt".to_owned(),
            "readonly".to_owned(),
        ]
    );

    // --- nothing is uploaded -------------------------------------------------
    assert_eq!(server.connection_count(), 0);
    assert_eq!(server.request_count(), 0);
    server.stop();
    shell.shutdown();
}

/// A missing database file is a loud non-retryable diagnostics error, never a
/// silent zero (BE-78).
#[test]
fn a_missing_database_file_is_a_non_retryable_diagnostics_error() {
    let data = TempDir::new("missing-db");
    let shell = shell_in(&data, quiet_probe(), String::new());
    fs::remove_file(data.path().join(sb_adapter_store::DATABASE_FILE_NAME))
        .expect("the database file is removed while the shell holds it open");
    let error = shell
        .diagnostics()
        .expect_err("the storage read fails loudly");
    assert!(!error.retryable, "{}", error.message);
    assert!(
        error.message.contains("could not read the size of"),
        "{}",
        error.message
    );
    shell.shutdown();
}

#[test]
fn a_seeded_store_counts_its_rides_and_a_configured_destination_adds_the_sync_summary() {
    let data = TempDir::new("seeded");
    let dest = TempDir::new("seeded-dest");
    {
        let mut store = SqliteStore::open_in_data_dir(data.path()).expect("the store opens");
        seed_free(&mut store, "ride-a", 1_766_000_000_000);
        seed_free(&mut store, "ride-b", 1_766_000_100_000);
        assert!(
            store.finalisation(&ride_id("ride-a")).unwrap().is_some(),
            "the seeded ride is finalised"
        );
        assert!(store.finalisation(&ride_id("ride-b")).unwrap().is_some());
    }
    let server = FakeIntervalsServer::start();
    let shell = shell_in(&data, quiet_probe(), server.base_url());

    // A configured destination: save a credential through the shell.
    let status = shell
        .set_credential("intervals", DUMMY_KEY)
        .expect("the credential saves into the in-memory keystore");
    assert_eq!(status.credential.state, "saved");

    let dto = shell.diagnostics().expect("the diagnostics read answers");
    assert_eq!(
        dto.storage.ride_count, 2,
        "both finalised rides are counted"
    );
    assert_eq!(dto.storage.template_count, 5);
    assert!(dto.storage.database_bytes > 0);
    assert!(dto.storage.free_bytes > 0);
    assert_eq!(dto.schema_version, CURRENT_SCHEMA_VERSION);
    let summary = dto
        .sync_summary
        .as_ref()
        .expect("a configured destination adds the sync summary");
    assert_eq!(summary.destination, "intervals");
    assert!(summary.credential.saved);
    assert_eq!(summary.credential.state, "saved");
    assert_eq!(summary.credential.last_four.as_deref(), Some("real"));

    // Both exports carry the sync entries as well and never the key.
    let json_path = dest.path().join("sync-diagnostics.json");
    let text_path = dest.path().join("sync-diagnostics.txt");
    shell
        .export_diagnostics("json", json_path.to_str().unwrap())
        .expect("the JSON report writes");
    shell
        .export_diagnostics("text", text_path.to_str().unwrap())
        .expect("the text report writes");
    let json_text = fs::read_to_string(&json_path).expect("the JSON report reads");
    let text_str = fs::read_to_string(&text_path).expect("the text report reads");
    let from_json = json_entries(&json_text);
    let from_text = text_entries(&text_str);
    assert_eq!(
        from_text, from_json,
        "DEV-10 parity holds with a sync summary"
    );
    assert!(
        from_json.iter().any(|entry| entry.entry == "sync"),
        "the sync entry is exported"
    );
    assert_eq!(
        from_json
            .iter()
            .filter(|entry| entry.entry == "sync_switch")
            .count(),
        4,
        "one export entry per switch"
    );
    assert!(
        !json_text.contains(DUMMY_KEY),
        "the JSON report carries no key"
    );
    assert!(
        !text_str.contains(DUMMY_KEY),
        "the text report carries no key"
    );
    assert!(text_str.contains("credential_last_four=real"));
    assert!(text_str.contains("credential_state=saved"));

    // Nothing is uploaded by the diagnostics read or the report export.
    assert_eq!(server.connection_count(), 0);
    assert_eq!(server.request_count(), 0);

    // The refusals wrote nothing.
    assert_eq!(
        dest.entries(),
        vec![
            "sync-diagnostics.json".to_owned(),
            "sync-diagnostics.txt".to_owned()
        ]
    );
    server.stop();
    shell.shutdown();
}
