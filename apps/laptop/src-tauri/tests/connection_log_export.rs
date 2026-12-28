//! BE-51 — the shell's connection-log preview and export to a chosen path over
//! a real temp store and the deterministic simulator (DEV-10, RC-09, A-BLE-6).
//!
//! One free ride over the simulator with a reconnect carries a disconnect
//! (`ready → lost`), a device error refusal (code 4), a write timeout
//! (`fault=write_timeout`) and the failed/connected reconnect attempts. The
//! preview names the ride id, the entry count and a format-specific suggested
//! name; the JSON and text exports write files > 0 bytes to the athlete's
//! chosen paths whose decoded entries are equal (parity, DEV-10) and contain
//! the disconnect/error/timeout lines; the store is unchanged by the exports;
//! an unknown ride, an empty path and an unwritable directory are non-retryable
//! `ErrorDto`s that leave no temp or partial file; no ride with a log is the
//! no-ride preview shape.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sb_adapter_export::connection_log::parse_text;
use sb_adapter_sim::{Fault, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    AttemptOutcome, ConnectionLogEntry, ConnectionLogEvent, DeviceId, DeviceState, FaultEvent,
    GearLevel, ReconnectAttempt, ReconnectOutcome, RideId, Watt,
};
use sb_ports::{
    Ack, ClockPort, DiscoveredTrainer, PortError, RideLogPort, SampleTick, TrainerPort,
};
use sb_shell_laptop::{Runtime, Shell, local_stamp};
use sb_testkit::{FakeProbe, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-connlog-shell-{tag}-{}-{}",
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
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

/// The simulator behind a scripted set-target error queue: the test injects a
/// `Timeout` or a device refusal for the next `set_target` exactly as a real
/// trainer would answer it, while every other port call reaches the simulator.
struct ScriptedSim {
    sim: Arc<Mutex<SimTrainer>>,
    errors: Arc<Mutex<VecDeque<PortError>>>,
}

impl TrainerPort for ScriptedSim {
    fn scan(&mut self, timeout: Duration) -> Result<Vec<DiscoveredTrainer>, PortError> {
        self.sim.lock().unwrap().scan(timeout)
    }

    fn connect(&mut self, id: &DeviceId) -> Result<sb_ports::Capabilities, PortError> {
        self.sim.lock().unwrap().connect(id)
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        self.sim.lock().unwrap().request_control()
    }

    fn set_target(&mut self, target: Watt) -> Result<Ack, PortError> {
        if let Some(error) = self.errors.lock().unwrap().pop_front() {
            return Err(error);
        }
        self.sim.lock().unwrap().set_target(target)
    }

    fn release(&mut self) -> Result<(), PortError> {
        self.sim.lock().unwrap().release()
    }

    fn set_gear(&mut self, percent: GearLevel) -> Result<Ack, PortError> {
        self.sim.lock().unwrap().set_gear(percent)
    }

    fn state(&self) -> DeviceState {
        self.sim.lock().unwrap().state()
    }

    fn poll_sample(&mut self, wait: Duration) -> Result<Option<SampleTick>, PortError> {
        self.sim.lock().unwrap().poll_sample(wait)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        self.sim.lock().unwrap().disconnect()
    }

    fn disconnect_device(&mut self, device: &DeviceId) -> Result<(), PortError> {
        self.sim.lock().unwrap().disconnect_device(device)
    }

    fn linked_devices(&mut self) -> Vec<DeviceId> {
        self.sim.lock().unwrap().linked_devices()
    }
}

/// The comparable shape of one connection-log row: timestamp, kind word and
/// the sorted `(key, value)` fields.
type Signature = (i64, &'static str, Vec<(String, String)>);

fn signature(entry: &ConnectionLogEntry) -> Signature {
    let mut fields: Vec<(String, String)> = entry
        .fields()
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    fields.sort();
    (entry.at.as_millis(), entry.kind(), fields)
}

/// One free ride over the simulator with a timeout, a device error refusal and
/// a scripted drop + reconnect; finalise and read the stored record back.
fn ride_with_reconnect(dir: &TempDir) -> (Shell, String, Vec<ConnectionLogEntry>) {
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let sim = Arc::new(Mutex::new(SimTrainer::new()));
    let errors: Arc<Mutex<VecDeque<PortError>>> = Arc::new(Mutex::new(VecDeque::new()));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(ScriptedSim {
            sim: Arc::clone(&sim),
            errors: Arc::clone(&errors),
        }),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    shell.pair_trainer(50).expect("the simulator pairs");
    let started = shell.start_free_ride().expect("the free ride starts");
    let ride_id = started.ride_id.expect("the free ride opens a ride");
    assert_eq!(started.control_mode, "sim");

    // SIM → ERG writes the default free target (200 W), acknowledged.
    let erg = shell.set_control_mode("erg").expect("ERG is entered");
    assert_eq!(erg.control_mode, "erg");
    assert_eq!(erg.written_target_w, Some(200));

    // A timeout on the target change runs the §9.4 ladder: the initial write
    // and five retries fail with a write timeout, the sixth refusal reaches
    // `advisory` and the fault monitor records `fault=write_timeout`.
    errors.lock().unwrap().push_back(PortError::Timeout(2_000));
    let retrying = shell
        .set_free_target(250)
        .expect("the refused target stays");
    assert_eq!(retrying.target_w, Some(250));
    // #280 C1: the command answers before the write is acknowledged; wait for
    // the setpoint lane's completion to publish the retrying status.
    wait_for_setpoint(&shell, "retrying");
    for delay_ms in [500u64, 1_000, 2_000, 4_000, 8_000] {
        errors.lock().unwrap().push_back(PortError::Timeout(2_000));
        clock.advance_ms(delay_ms);
        shell.tick().expect("the retry tick publishes");
    }
    assert_eq!(
        shell.session_state().setpoint,
        "advisory",
        "six refused writes exhaust the ladder"
    );

    // A permanent device refusal (error code 4): setpoint refused + the
    // previous written target stays in force.
    errors.lock().unwrap().push_back(PortError::Rejected {
        code: 4,
        permanent: true,
    });
    let warned = shell
        .set_free_target(320)
        .expect("the warned state publishes");
    assert_eq!(warned.target_w, Some(320));
    wait_for_setpoint(&shell, "warned");

    // The link drops; the first reconnect attempt fails, the second succeeds.
    {
        let mut sim = sim.lock().unwrap();
        sim.script_fault(Fault::Drop);
        sim.script_fault(Fault::Connect);
    }
    clock.advance_ms(1_000);
    let dropped = shell.tick().expect("the drop tick publishes");
    assert_eq!(dropped.state, "running");
    assert_eq!(dropped.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(dropped.devices[0].state, "reconnecting");

    clock.advance_ms(1_000);
    let failed = shell.tick().expect("the first reconnect attempt publishes");
    assert_eq!(failed.devices[0].state, "reconnecting");
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .len(),
        1
    );

    clock.advance_ms(2_000);
    let back = shell
        .tick()
        .expect("the second reconnect attempt publishes");
    assert_eq!(back.devices[0].state, "ready");
    assert_eq!(back.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(
        shell
            .reconnect_attempts()
            .expect("the reconnect attempts answer")
            .len(),
        2
    );

    let summary = shell.finish_ride().expect("the ride finalises");
    assert!(summary.finalised);

    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens for the read");
    let record = store
        .read_record(&RideId::new(ride_id.as_str()).unwrap())
        .expect("the record reads")
        .expect("the ride is stored");
    let entries = record.connection_log.clone();
    assert!(
        entries.iter().any(|entry| matches!(
            entry.event,
            ConnectionLogEvent::DeviceState {
                to: DeviceState::Lost,
                ..
            }
        )),
        "the disconnect row is logged"
    );
    assert!(
        entries.iter().any(|entry| matches!(
            entry.event,
            ConnectionLogEvent::SetpointWrite {
                outcome: AttemptOutcome::Refused { code: Some(4), .. },
                ..
            }
        )),
        "the device error row is logged"
    );
    assert!(
        entries.iter().any(|entry| matches!(
            entry.event,
            ConnectionLogEvent::Fault(FaultEvent::Detected {
                fault: sb_domain::Fault::WriteTimeout,
                ..
            })
        )),
        "the timeout row is logged"
    );
    assert!(
        entries.iter().any(|entry| matches!(
            entry.event,
            ConnectionLogEvent::Reconnect(ReconnectAttempt {
                outcome: ReconnectOutcome::Failed { .. },
                ..
            })
        )),
        "the failed reconnect attempt is logged"
    );
    assert!(entries.iter().any(|entry| matches!(
        entry.event,
        ConnectionLogEvent::Reconnect(ReconnectAttempt {
            outcome: ReconnectOutcome::Connected,
            ..
        })
    )));
    (shell, ride_id, entries)
}

#[test]
fn the_sim_ride_with_reconnect_previews_and_exports_json_and_text_with_parity() {
    let data_dir = TempDir::new("data");
    let export_dir = TempDir::new("dest");
    let (shell, ride_id, entries) = ride_with_reconnect(&data_dir);
    let store = SqliteStore::open_in_data_dir(data_dir.path()).expect("the store opens");
    let ride = RideId::new(ride_id.as_str()).unwrap();
    let record = store.read_record(&ride).unwrap().unwrap();
    let finalised = store.finalisation(&ride).unwrap().unwrap();
    let data_entries = data_dir.entries();
    let stamp = local_stamp(record.header.started_at_epoch_ms).expect("the start has a stamp");

    // --- preview: ride id, entry count, format-specific suggested name ------
    let preview = shell
        .connection_log_preview("json")
        .expect("the logged ride has a preview");
    assert_eq!(preview.format, "json");
    assert_eq!(preview.ride_id.as_deref(), Some(ride_id.as_str()));
    assert_eq!(preview.entry_count as usize, entries.len());
    assert_eq!(
        preview.suggested_file_name.as_deref(),
        Some(format!("{stamp}_connection-log.json").as_str())
    );
    let text_preview = shell
        .connection_log_preview("text")
        .expect("the text preview reads");
    assert_eq!(text_preview.format, "text");
    assert_eq!(text_preview.ride_id, preview.ride_id);
    assert_eq!(text_preview.entry_count, preview.entry_count);
    assert_eq!(
        text_preview.suggested_file_name.as_deref(),
        Some(format!("{stamp}_connection-log.txt").as_str())
    );

    // --- both formats written to the athlete's chosen paths ----------------
    let json_path = export_dir.path().join("chosen-connection-log.json");
    let json = shell
        .export_connection_log_to(&ride_id, "json", json_path.to_str().unwrap())
        .expect("the JSON export writes");
    assert_eq!(json.format, "json");
    assert_eq!(json.file_name, "chosen-connection-log.json");
    assert_eq!(json.place, json_path.to_str().unwrap());
    assert_eq!(json.entry_count, preview.entry_count);
    let json_bytes = fs::read(&json_path).expect("the JSON file exists");
    assert!(!json_bytes.is_empty(), "the JSON export is > 0 bytes");
    assert_eq!(json.byte_count, json_bytes.len() as u64);
    let json_text = String::from_utf8(json_bytes).expect("the JSON export is UTF-8");

    let text_path = export_dir.path().join("chosen-connection-log.txt");
    let text = shell
        .export_connection_log_to(&ride_id, "text", text_path.to_str().unwrap())
        .expect("the text export writes");
    assert_eq!(text.format, "text");
    assert_eq!(text.file_name, "chosen-connection-log.txt");
    assert_eq!(text.place, text_path.to_str().unwrap());
    assert_eq!(text.entry_count, preview.entry_count);
    let text_bytes = fs::read(&text_path).expect("the text file exists");
    assert!(!text_bytes.is_empty(), "the text export is > 0 bytes");
    assert_eq!(text.byte_count, text_bytes.len() as u64);
    let text_str = String::from_utf8(text_bytes).expect("the text export is UTF-8");

    // --- decoded entries are equal in both formats and the stored record ---
    let parsed = parse_text(&text_str).expect("the text export parses");
    assert_eq!(parsed.ride.as_deref(), Some(ride_id.as_str()));
    assert_eq!(parsed.entries, entries);
    let mut text_set: Vec<_> = parsed.entries.iter().map(signature).collect();
    text_set.sort();

    let value: serde_json::Value = serde_json::from_str(&json_text).expect("valid JSON");
    assert_eq!(value["version"], 1);
    assert_eq!(value["ride"], ride_id.as_str());
    let json_entries = value["entries"].as_array().expect("an entries array");
    assert_eq!(json_entries.len(), entries.len());
    let mut json_set: Vec<Signature> = json_entries
        .iter()
        .map(|entry| {
            let kind: &'static str = match entry["kind"].as_str().unwrap() {
                "device" => "device",
                "setpoint" => "setpoint",
                "fault" => "fault",
                "notice" => "notice",
                "reconnect" => "reconnect",
                other => panic!("unknown kind {other}"),
            };
            let mut fields: Vec<(String, String)> = entry["fields"]
                .as_object()
                .expect("a fields object")
                .iter()
                .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
                .collect();
            fields.sort();
            (entry["atMs"].as_i64().unwrap(), kind, fields)
        })
        .collect();
    json_set.sort();
    assert_eq!(text_set, json_set, "both exports carry the same entries");
    let mut stored_set: Vec<_> = entries.iter().map(signature).collect();
    stored_set.sort();
    assert_eq!(text_set, stored_set, "every stored entry is exported once");

    // Disconnect, error and timeout lines are in both exports.
    for needle in [
        "to=lost",
        "outcome=refused",
        "code=4",
        "fault=write_timeout",
    ] {
        assert!(
            text_str.contains(needle),
            "the text export carries {needle}"
        );
    }
    for needle in [
        "\"to\":\"lost\"",
        "\"outcome\":\"refused\"",
        "\"code\":\"4\"",
        "\"fault\":\"write_timeout\"",
    ] {
        assert!(
            json_text.contains(needle),
            "the JSON export carries {needle}"
        );
    }

    // Exactly the two chosen files landed in the destination, no temp file.
    assert_eq!(
        export_dir.entries(),
        vec![
            "chosen-connection-log.json".to_owned(),
            "chosen-connection-log.txt".to_owned()
        ]
    );

    // The store is unchanged by the preview and the exports.
    assert_eq!(store.read_record(&ride).unwrap().unwrap(), record);
    assert_eq!(store.finalisation(&ride).unwrap().unwrap(), finalised);
    assert_eq!(data_dir.entries(), data_entries);

    // --- refusals: non-retryable, no temp or partial file -------------------
    let refused_unknown = shell
        .export_connection_log_to(
            "ride-missing",
            "json",
            export_dir.path().join("never.json").to_str().unwrap(),
        )
        .expect_err("an unknown ride is refused");
    assert!(!refused_unknown.retryable, "{}", refused_unknown.message);
    for empty in ["", "   "] {
        let refused_empty = shell
            .export_connection_log_to(&ride_id, "json", empty)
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
        let read_only = export_dir.path().join("readonly");
        fs::create_dir_all(&read_only).unwrap();
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
        let destination = read_only.join("out.json");
        let refused = shell
            .export_connection_log_to(&ride_id, "json", destination.to_str().unwrap())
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
        export_dir.entries(),
        vec![
            "chosen-connection-log.json".to_owned(),
            "chosen-connection-log.txt".to_owned(),
            "readonly".to_owned(),
        ],
        "the refusals wrote no export and left no temp file"
    );

    shell.shutdown();
}

#[test]
fn no_ride_with_a_log_is_the_null_preview_shape() {
    let dir = TempDir::new("no-log");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    for format in ["json", "text"] {
        let preview = shell
            .connection_log_preview(format)
            .expect("no logged ride is a state, not an error");
        assert_eq!(preview.format, format);
        assert_eq!(preview.ride_id, None);
        assert_eq!(preview.entry_count, 0);
        assert_eq!(preview.suggested_file_name, None);
    }

    // A record-only free ride with no device logs nothing and finalises; the
    // preview stays the no-ride shape.
    let started = shell
        .start_free_ride()
        .expect("a record-only free ride starts with no device");
    assert!(started.ride_id.is_some());
    shell.finish_ride().expect("the logless ride finalises");
    let preview = shell
        .connection_log_preview("json")
        .expect("a logless ride keeps the no-ride state");
    assert_eq!(preview.ride_id, None);
    assert_eq!(preview.entry_count, 0);
    assert_eq!(preview.suggested_file_name, None);

    shell.shutdown();
}

/// Wait until the setpoint lane's completion has published `expected`
/// (review #280 C1: the ride commands answer before the device ack).
fn wait_for_setpoint(shell: &Shell, expected: &str) {
    for _ in 0..1_000 {
        if shell.session_state().setpoint == expected {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!(
        "the setpoint never reached {expected}: {}",
        shell.session_state().setpoint
    );
}
