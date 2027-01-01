//! Issue 781 — the generic failure-context ring at the shell boundary.
//!
//! Its own integration-test binary so the process-global failure ring is
//! isolated from every other shell test: a failed diagnostics export records
//! exactly one `export` failure entry with the `<path>` placeholder (no real
//! path) and no duplicate from the boundary; a seeded ring record rides both
//! export formats with the fixed field order; and the `diagnostics {}` DTO
//! carries no failure key (export-only, NFR-55 exception).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_export::parse_diagnostics_text;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{Capabilities, ClockPort, HostCapabilities, LocalNetworkAccess};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeIntervalsServer, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-failure-ring-{tag}-{}-{}",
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
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn shell_in(dir: &TempDir, base_url: String) -> Shell {
    let runtime = Runtime {
        clock: Arc::new(ManualClock::new(EPOCH_MS)) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(FakeProbe::new(HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: LocalNetworkAccess::NotAsked,
        })),
        library: WorkoutLibrary::starter(),
        upload_base_url: base_url,
        secrets: Box::new(InMemorySecrets::new()),
    };
    Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens")
}

#[test]
fn issue781_a_failed_export_records_one_failure_and_seeded_failures_ride_both_formats() {
    let data = TempDir::new("data");
    let dest = TempDir::new("dest");
    let server = FakeIntervalsServer::start();
    let shell = shell_in(&data, server.base_url());

    let seeded_detail = format!("issue781-seed-{}", std::process::id());
    sb_ports::record_failure(
        sb_ports::FailureRecord::new(
            sb_ports::FailureScope::Store,
            sb_ports::FailureOperation::Run,
            "store",
        )
        .detail(&seeded_detail)
        .command("tick"),
    );

    let before = sb_ports::failure_snapshot();
    let read_only = dest.path().join("readonly");
    fs::create_dir_all(&read_only).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
    }
    let refused = shell
        .export_diagnostics("json", read_only.join("out.json").to_str().unwrap())
        .expect_err("the unwritable directory fails the export");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert!(!refused.message.is_empty());
    let after = sb_ports::failure_snapshot();
    assert_eq!(
        after.len(),
        before.len() + 1,
        "exactly one new ring entry — no boundary duplicate: {after:?}"
    );
    let entry = after.last().expect("the new entry is the newest");
    assert_eq!(entry.scope, sb_ports::FailureScope::Export);
    assert_eq!(entry.operation, sb_ports::FailureOperation::Write);
    assert_eq!(entry.error_class, "export write");
    assert!(
        entry.detail.starts_with("could not write the export file:"),
        "{}",
        entry.detail
    );
    assert!(
        entry.detail.contains("<path>"),
        "the path is replaced: {}",
        entry.detail
    );
    assert!(
        !entry.detail.contains(read_only.to_str().unwrap()),
        "no real path enters the export: {}",
        entry.detail
    );
    assert_eq!(entry.command, "export_diagnostics");

    // Both formats carry the seeded failure entry with the fixed field order.
    let json_path = dest.path().join("diagnostics.json");
    shell
        .export_diagnostics("json", json_path.to_str().unwrap())
        .expect("the JSON report writes");
    let text_path = dest.path().join("diagnostics.txt");
    shell
        .export_diagnostics("text", text_path.to_str().unwrap())
        .expect("the text report writes");
    let json_text = fs::read_to_string(&json_path).expect("the JSON report is readable");
    let text_str = fs::read_to_string(&text_path).expect("the text report is readable");
    assert!(
        text_str.contains(&format!("detail={seeded_detail}")),
        "the seeded failure is in the text report: {text_str}"
    );
    let parsed = parse_diagnostics_text(&text_str).expect("the text report parses");
    let failure = parsed
        .iter()
        .find(|entry| {
            entry.entry == "failure"
                && entry
                    .fields
                    .iter()
                    .any(|(key, value)| key == "detail" && value == &seeded_detail)
        })
        .expect("the seeded failure is a text entry");
    let keys: Vec<&str> = failure.fields.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "at_ms",
            "last_at_ms",
            "repeats",
            "scope",
            "operation",
            "error_class",
            "detail",
            "entity_kind",
            "entity_id",
            "seq",
            "hlc",
            "command",
        ]
    );
    let json: serde_json::Value =
        serde_json::from_str(&json_text).expect("the JSON report is valid");
    let json_failure = json["entries"]
        .as_array()
        .expect("an entries array")
        .iter()
        .find(|entry| {
            entry["entry"] == "failure"
                && entry["fields"]["detail"].as_str() == Some(seeded_detail.as_str())
        })
        .expect("the seeded failure is a JSON entry");
    let json_keys: Vec<&str> = json_failure["fields"]
        .as_object()
        .expect("a fields object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(json_keys.len(), 12);
    for key in keys {
        assert!(json_keys.contains(&key), "missing JSON field {key}");
    }

    // Export-only: the diagnostics DTO has no failure key.
    let dto = shell.diagnostics().expect("the diagnostics read answers");
    let serialized = serde_json::to_string(&dto).expect("the diagnostics DTO serializes");
    assert!(
        !serialized.contains("failure"),
        "no failure key in the diagnostics answer: {serialized}"
    );

    server.stop();
    shell.shutdown();
}
