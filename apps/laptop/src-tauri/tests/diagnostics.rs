//! BE-78 — the diagnostics read and the capability matrix at the shell
//! boundary over the `sim` build (PLT-10, PLT-12, DSN-09, Q52 = a).
//!
//! Over a real temp store and the simulated trainer:
//!
//! * `diagnostics` answers the build version (`env!("CARGO_PKG_VERSION")`),
//!   the schema version, the edge-read storage facts (database bytes, free
//!   bytes, ride count, template count), the five capability rows of PLT-12 in
//!   the fixed order (`ble: available`, `ant: notOnThisDevice`,
//!   `backgroundRecording: notOnThisDevice` until PLT-22, `notifications:
//!   allowed`, `localNetwork: allowed` — issue #494) and the connection-log
//!   entry of a finished ride;
//! * a probe double whose answer flips changes the next `diagnostics` call —
//!   the probe is read per call, never cached;
//! * `export_diagnostics("json"|"text")` writes both files > 0 bytes whose
//!   parsed entries are equal (DEV-10's parity rule) and carry the same
//!   facts as the DTO;
//! * an unknown format, an empty path and an unwritable directory are
//!   non-retryable refusals that leave no temp or partial file;
//! * nothing is uploaded: the upload adapter's base URL points at the
//!   loopback `FakeIntervalsServer`, which accepts zero connections and sees
//!   zero requests across the reads and the exports.
//!
//! The default-build counterpart is `tests/diagnostics_service.rs`.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_export::{ParsedReportEntry, parse_diagnostics_text};
use sb_adapter_store::{CURRENT_SCHEMA_VERSION, SqliteStore};
use sb_app::WorkoutLibrary;
use sb_ports::{ClockPort, HostCapabilities, LocalNetworkAccess};
use sb_shell_laptop::{Runtime, Shell, wire};
use sb_testkit::{FakeIntervalsServer, FakeProbe, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-diagnostics-{tag}-{}-{}",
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

/// A fresh `sim` install (`wire`) with the hand-advanced clock, the loopback
/// fake server as the upload destination and the in-memory keystore.
fn fresh_install(dir: &TempDir, clock: Arc<ManualClock>, base_url: String) -> Runtime {
    let mut runtime = wire(dir.path()).expect("the fresh install wires over a new data dir");
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    runtime.clock = clock_port;
    runtime.upload_base_url = base_url;
    runtime.secrets = Box::new(InMemorySecrets::new());
    runtime
}

#[test]
fn the_sim_shell_answers_the_diagnostics_and_exports_both_formats_with_parity() {
    let data = TempDir::new("data");
    let dest = TempDir::new("dest");
    let server = FakeIntervalsServer::start();
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = fresh_install(&data, Arc::clone(&clock), server.base_url());
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    // --- a fresh install: five capability rows, no ride, no sync summary ---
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
    assert_eq!(
        fresh.storage.template_count, 5,
        "the five starter templates are the library"
    );
    let rows: Vec<(&str, &str)> = fresh
        .capabilities
        .iter()
        .map(|row| (row.row, row.state))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("ble", "available"),
            ("ant", "notOnThisDevice"),
            ("backgroundRecording", "notOnThisDevice"),
            ("notifications", "allowed"),
            ("localNetwork", "allowed"),
        ],
        "the five rows of PLT-12 with the sim probe's states"
    );
    assert_eq!(fresh.connection_log.format, "json");
    assert_eq!(fresh.connection_log.ride_id, None, "no ride logged yet");
    assert_eq!(fresh.connection_log.entry_count, 0);
    assert_eq!(fresh.connection_log.suggested_file_name, None);
    assert_eq!(fresh.sync_summary, None, "no destination configured");

    // --- one free ride over the simulator: counts, bytes, log entry --------
    shell.pair_trainer(50).expect("the simulator pairs");
    let started = shell.start_free_ride().expect("the free ride starts");
    let ride_id = started.ride_id.expect("the free ride opens a ride");
    let erg = shell.set_control_mode("erg").expect("ERG is entered");
    assert_eq!(erg.control_mode, "erg");
    clock.advance_ms(1_000);
    shell.tick().expect("the tick publishes");
    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);

    let dto = shell.diagnostics().expect("the diagnostics read answers");
    assert_eq!(dto.storage.ride_count, 1, "the finished ride is counted");
    assert!(dto.storage.database_bytes > 0);
    assert_eq!(dto.connection_log.format, "json");
    assert_eq!(
        dto.connection_log.ride_id.as_deref(),
        Some(ride_id.as_str())
    );
    assert!(
        dto.connection_log.entry_count > 0,
        "the ride's connection log carries its entries"
    );
    let suggested = dto
        .connection_log
        .suggested_file_name
        .as_deref()
        .expect("a logged ride has a suggested file name");
    assert!(
        suggested.ends_with("_connection-log.json"),
        "the suggested name is the connection log's: {suggested}"
    );

    // --- export both formats to chosen paths -------------------------------
    let json_path = dest.path().join("chosen-diagnostics.json");
    let json = shell
        .export_diagnostics("json", json_path.to_str().unwrap())
        .expect("the JSON report writes");
    assert_eq!(json.format, "json");
    assert_eq!(json.file_name, "chosen-diagnostics.json");
    assert_eq!(json.place, json_path.to_str().unwrap());
    let json_bytes = fs::read(&json_path).expect("the JSON file exists");
    assert!(!json_bytes.is_empty(), "the JSON report is > 0 bytes");
    assert_eq!(json.byte_count, json_bytes.len() as u64);
    let json_text = String::from_utf8(json_bytes).expect("the JSON report is UTF-8");

    let text_path = dest.path().join("chosen-diagnostics.txt");
    let text = shell
        .export_diagnostics("text", text_path.to_str().unwrap())
        .expect("the text report writes");
    assert_eq!(text.format, "text");
    assert_eq!(text.file_name, "chosen-diagnostics.txt");
    assert_eq!(text.place, text_path.to_str().unwrap());
    let text_bytes = fs::read(&text_path).expect("the text file exists");
    assert!(!text_bytes.is_empty(), "the text report is > 0 bytes");
    assert_eq!(text.byte_count, text_bytes.len() as u64);
    let text_str = String::from_utf8(text_bytes).expect("the text report is UTF-8");

    // DEV-10 parity: both files carry the same entries, field for field.
    let from_json = json_entries(&json_text);
    let from_text = text_entries(&text_str);
    assert_eq!(
        from_text, from_json,
        "both exports carry the same entries — DEV-10 parity"
    );
    let words: Vec<&str> = from_json.iter().map(|entry| entry.entry.as_str()).collect();
    assert_eq!(
        words,
        vec![
            "build",
            "platform",
            "process",
            "startup",
            "schema",
            "storage",
            "capability",
            "capability",
            "capability",
            "capability",
            "capability",
            "connection_log",
        ]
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
    assert!(text_str.contains("build\tversion="));
    assert!(text_str.contains("capability\trow=backgroundRecording\tstate=notOnThisDevice"));
    assert!(text_str.contains("capability\trow=notifications\tstate=allowed"));

    // Exactly the two chosen files landed in the destination; nothing else.
    assert_eq!(
        dest.entries(),
        vec![
            "chosen-diagnostics.json".to_owned(),
            "chosen-diagnostics.txt".to_owned()
        ]
    );

    // --- refusals: non-retryable, no temp or partial file -------------------
    let refused_format = shell
        .export_diagnostics("csv", dest.path().join("never.csv").to_str().unwrap())
        .expect_err("an unknown format is refused");
    assert!(!refused_format.retryable, "{}", refused_format.message);
    for empty in ["", "   "] {
        let refused_empty = shell
            .export_diagnostics("json", empty)
            .expect_err("an empty destination is refused");
        assert!(!refused_empty.retryable, "{}", refused_empty.message);
        assert!(
            refused_empty.message.contains("empty"),
            "{}",
            refused_empty.message
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let read_only = dest.path().join("readonly");
        fs::create_dir_all(&read_only).unwrap();
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
        let destination = read_only.join("out.json");
        let refused = shell
            .export_diagnostics("json", destination.to_str().unwrap())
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
            "chosen-diagnostics.json".to_owned(),
            "chosen-diagnostics.txt".to_owned(),
            "readonly".to_owned(),
        ],
        "the refusals wrote no report and left no temp file"
    );

    // --- nothing is uploaded ------------------------------------------------
    assert_eq!(
        server.connection_count(),
        0,
        "no socket was opened by the diagnostics reads or exports"
    );
    assert_eq!(server.request_count(), 0);
    server.stop();
    shell.shutdown();
}

/// A probe double whose answer flips changes the next `diagnostics` call —
/// and the next exported report (BE-78, PLT-12: one source of capability
/// truth, read per call).
#[test]
fn flipping_a_probe_double_changes_the_next_diagnostics_call() {
    let data = TempDir::new("probe");
    let dest = TempDir::new("probe-dest");
    let probe = FakeProbe::new(HostCapabilities {
        ble: false,
        ant: false,
        background_recording: false,
        notifications: false,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let runtime = Runtime {
        clock: Arc::new(ManualClock::new(EPOCH_MS)) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(data.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(sb_adapter_sim::SimTrainer::new()),
        probe: Box::new(probe.clone()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    let first = shell.diagnostics().expect("the first read answers");
    let rows = |dto: &sb_ipc::DiagnosticsDto| -> Vec<(&'static str, &'static str)> {
        dto.capabilities
            .iter()
            .map(|row| (row.row, row.state))
            .collect()
    };
    assert_eq!(
        rows(&first),
        vec![
            ("ble", "notOnThisDevice"),
            ("ant", "notOnThisDevice"),
            ("backgroundRecording", "notOnThisDevice"),
            ("notifications", "notAsked"),
            ("localNetwork", "notAsked"),
        ]
    );

    probe.set_answer(HostCapabilities {
        ble: true,
        ant: true,
        background_recording: true,
        notifications: true,
        local_network: LocalNetworkAccess::Allowed,
    });
    let second = shell.diagnostics().expect("the second read answers");
    assert_eq!(
        rows(&second),
        vec![
            ("ble", "available"),
            ("ant", "available"),
            ("backgroundRecording", "allowed"),
            ("notifications", "allowed"),
            ("localNetwork", "allowed"),
        ],
        "the flipped probe is answered on the next call"
    );

    // The exported report carries the flipped rows too (one source of truth).
    let path = dest.path().join("flipped.txt");
    shell
        .export_diagnostics("text", path.to_str().unwrap())
        .expect("the text report writes");
    let text = fs::read_to_string(&path).expect("the report reads");
    assert!(text.contains("capability\trow=ble\tstate=available"));
    assert!(text.contains("capability\trow=notifications\tstate=allowed"));
    assert!(!text.contains("notOnThisDevice"));

    shell.shutdown();
}
