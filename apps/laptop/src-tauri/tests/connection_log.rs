//! BE-20 — DEV-10, ERG-04: the connection log of a real ride over the
//! deterministic simulator and the SQLite store, exported as JSON and plain
//! text through the shell's store/use-case call.
//!
//! The ride records setpoint writes (GO, pause, resume), a sensor connected
//! mid-ride (device state moves) and is finalised; both exports are read from
//! the stored record in the same call and hold every entry exactly once. The
//! set-parity test proves no entry exists in one export only.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_export::connection_log::parse_text;
use sb_adapter_sim::{SimSensorKind, SimTrainer};
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{ConnectionLogEntry, Millis};
use sb_ports::ClockPort;
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::ManualClock;

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sb-connlog-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn runtime_in(dir: &DataDir, clock: Arc<ManualClock>, trainer: SimTrainer) -> Runtime {
    let clock_port: Arc<dyn ClockPort + Send + Sync> = clock;
    Runtime {
        clock: clock_port,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn signature(entry: &ConnectionLogEntry) -> (i64, &'static str, BTreeSet<(String, String)>) {
    (
        entry.at.as_millis(),
        entry.kind(),
        entry
            .fields()
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// DEV-10, BE-20: the stored connection log is exported as JSON and as plain
/// text from the same rows; every logged event appears once in both and the
/// two exports have exact set parity.
#[test]
fn the_stored_connection_log_exports_as_json_and_text_with_set_parity() {
    let dir = DataDir::new("parity");
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let trainer = SimTrainer::new().with_sensor("sim-hr", SimSensorKind::HeartRate { bpm: 140 });
    let runtime = runtime_in(&dir, Arc::clone(&clock), trainer);
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    shell.pair_trainer(50).expect("the simulator pairs");
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("the 30 min starter is in the library");
    let running = shell.go(None).expect("GO starts the ride");
    let ride_id = running.ride_id.expect("GO opens the ride");
    assert_eq!(shell.pump(1).expect("first sample appends"), 1);

    // A sensor connects mid-ride: device state moves land in the log.
    let devices = shell
        .connect_device("sim-hr")
        .expect("the simulated strap connects");
    assert!(
        devices
            .iter()
            .any(|device| device.id == "sim-hr" && device.ready)
    );

    clock.advance_ms(1_000);
    assert_eq!(shell.pump(1).expect("second sample appends"), 1);
    shell.pause().expect("pause writes the 20 % hold");
    shell.resume().expect("resume writes the full target");
    // #280 C2: both setpoint writes settle on the setpoint lane; wait for
    // them before the in-memory log is compared with the stored record.
    assert_eq!(shell.pump(0).expect("the setpoint writes settle"), 0);

    let in_memory = shell.connection_log().expect("the connection log answers");
    assert!(
        !in_memory.is_empty(),
        "the ride logged setpoint writes and the sensor connect"
    );
    assert!(in_memory.iter().any(|entry| entry.kind() == "setpoint"));
    assert!(in_memory.iter().any(|entry| entry.kind() == "device"));
    assert!(
        in_memory
            .windows(2)
            .all(|pair| pair[0].at.as_millis() <= pair[1].at.as_millis())
    );

    shell.finish_ride().expect("finish finalises the ride");

    // The export is a store call: the ride id names the stored record.
    let text = shell
        .export_connection_log(&ride_id, "text")
        .expect("the stored text export reads");
    let json = shell
        .export_connection_log(&ride_id, "json")
        .expect("the stored JSON export reads");
    let unknown_format = shell.export_connection_log(&ride_id, "csv");
    assert!(unknown_format.is_err(), "an unknown format is refused");
    assert!(
        shell.export_connection_log("ride-missing", "text").is_err(),
        "an unknown ride is refused"
    );

    let parsed = parse_text(&text).expect("the text export parses");
    assert_eq!(parsed.ride.as_deref(), Some(ride_id.as_str()));
    assert_eq!(
        parsed.entries, in_memory,
        "the stored log is the in-memory log, exported without loss"
    );

    let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    assert_eq!(value["ride"], ride_id);
    let json_entries = value["entries"].as_array().expect("an entries array");
    assert_eq!(json_entries.len(), parsed.entries.len());
    assert_eq!(json_entries.len(), in_memory.len());
    assert_eq!(parsed.entries.len(), in_memory.len());

    // Set parity between the two exports: no entry exists in one only.
    let text_set: BTreeSet<_> = parsed.entries.iter().map(signature).collect();
    let json_set: BTreeSet<_> = json_entries
        .iter()
        .map(|entry| {
            (
                entry["atMs"].as_i64().unwrap(),
                match entry["kind"].as_str().unwrap() {
                    "device" => "device",
                    "setpoint" => "setpoint",
                    "fault" => "fault",
                    "notice" => "notice",
                    "reconnect" => "reconnect",
                    other => panic!("unknown kind {other}"),
                },
                entry["fields"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
                    .collect::<BTreeSet<_>>(),
            )
        })
        .collect();
    assert_eq!(text_set, json_set, "no entry exists in one export only");
    assert_eq!(
        text_set.len(),
        in_memory.len(),
        "every entry appears exactly once"
    );
    assert_eq!(
        text_set,
        in_memory.iter().map(signature).collect::<BTreeSet<_>>()
    );

    // And the same entries are readable from a reopened store (the
    // connection log is part of the insert-only ride record).
    let reopened = SqliteStore::open_in_data_dir(&dir.0).expect("the store reopens");
    let record = {
        use sb_ports::RideLogPort;
        reopened
            .read_record(&sb_domain::RideId::new(ride_id.as_str()).unwrap())
            .expect("the record reads")
            .expect("the ride is stored")
    };
    assert_eq!(record.connection_log, in_memory);
    // Timestamps are ride-relative milliseconds.
    assert!(
        record
            .connection_log
            .iter()
            .all(|entry| entry.at >= Millis::ZERO)
    );
}
