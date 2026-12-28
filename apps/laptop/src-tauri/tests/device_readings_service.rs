//! Issue #238 — `Shell::device_readings` at the shell boundary in the default
//! build (no trainer adapter feature): the same service path the `sim` device
//! tests drive is exercised here over `sb-testkit` doubles, so the coverage
//! job (default features) measures it too.
//!
//! It proves the one read that drains the idle port: the drained samples land
//! in the host's readings cache, per device and per value type, with the
//! resolved source through the stored priority and the ERG key on the control
//! trainer; two seconds later the same numbers read stale; a link error marks
//! the device `lost` instead of failing the screen; no device answers the
//! empty shape.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{Capabilities, ClockPort, PortError};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-device-readings-service-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;

/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn controllable() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
        power: true,
        cadence: true,
        ..Capabilities::default()
    }
}

fn power_meter() -> Capabilities {
    Capabilities {
        power: true,
        ..Capabilities::default()
    }
}

fn heart_rate_strap() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

/// A trainer with a power meter and an HR strap, three queued readings: the
/// trainer's combined FTMS tick (205 W, 88 rpm under `Metric::Power`), the
/// meter's 218 W and the strap's 142 bpm.
fn three_devices() -> FakeTrainer {
    let mut trainer = FakeTrainer::new(controllable())
        .with_sensor("fake-power", "Fake Power", power_meter())
        .with_sensor("fake-hr", "Fake Strap", heart_rate_strap());
    trainer.samples.push_back(sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: sb_domain::Millis::ZERO,
        power: Some(sb_domain::Watt::new(205).unwrap()),
        cadence_rpm: Some(88),
        heart_rate_bpm: None,
        speed_kmh: None,
    });
    trainer.samples.push_back(sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-power"),
            sb_domain::Metric::Power,
        ),
        at: sb_domain::Millis::ZERO,
        power: Some(sb_domain::Watt::new(218).unwrap()),
        cadence_rpm: None,
        heart_rate_bpm: None,
        speed_kmh: None,
    });
    trainer.samples.push_back(sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-hr"),
            sb_domain::Metric::HeartRate,
        ),
        at: sb_domain::Millis::ZERO,
        power: None,
        cadence_rpm: None,
        heart_rate_bpm: Some(142),
        speed_kmh: None,
    });
    trainer
}

fn world(tag: &str, trainer: FakeTrainer) -> (DataDir, Shell, Arc<ManualClock>) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, shell, clock)
}

/// Scan, pair the trainer and the two sensors, and store the operator's power
/// priority (meter first).
fn connect(shell: &Shell) {
    shell
        .scan_devices(50)
        .expect("the scan answers the fake devices");
    for id in ["fake-kickr", "fake-power", "fake-hr"] {
        shell.pair_device(id).expect("the device pairs");
    }
    shell
        .set_source_priority("power", &["fake-power".to_owned(), "fake-kickr".to_owned()])
        .expect("the power priority stores");
}

fn value<'a>(dto: &'a sb_ipc::DeviceReadingsDto, value_type: &str) -> &'a sb_ipc::ValueReadingDto {
    dto.values
        .iter()
        .find(|value| value.value_type == value_type)
        .expect("the five value types are always present")
}

fn row<'a>(dto: &'a sb_ipc::DeviceReadingsDto, device: &str) -> &'a sb_ipc::DeviceReadingRowDto {
    dto.devices
        .iter()
        .find(|row| row.device_id == device)
        .unwrap_or_else(|| panic!("the device `{device}` has a row"))
}

/// Issue #238: one `device_readings()` drains the idle port into the readings
/// cache — per-device numbers, the five value types resolved through the
/// stored priority, the ERG key on the control trainer; two seconds later the
/// same numbers read stale without a new sample.
#[test]
fn device_readings_answers_every_device_and_turns_stale_after_two_seconds() {
    let (_dir, shell, clock) = world("devices", three_devices());
    connect(&shell);

    let dto = shell.device_readings().expect("the device readings answer");
    assert_eq!(
        dto.devices
            .iter()
            .map(|row| row.device_id.as_str())
            .collect::<Vec<_>>(),
        ["fake-kickr", "fake-power", "fake-hr"],
        "one row per registry entry, in registration order"
    );
    for row in &dto.devices {
        assert_eq!(row.state, "ready");
    }
    let trainer = row(&dto, "fake-kickr");
    assert_eq!(
        trainer
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value, reading.age_ms, reading.stale))
            .collect::<Vec<_>>(),
        [
            ("power", Some(205), Some(0), false),
            ("cadence", Some(88), Some(0), false),
        ],
        "the trainer's FTMS tick carries power and cadence under its device"
    );
    let meter = row(&dto, "fake-power");
    assert_eq!(
        meter
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value))
            .collect::<Vec<_>>(),
        [("power", Some(218))]
    );
    let strap = row(&dto, "fake-hr");
    assert_eq!(
        strap
            .readings
            .iter()
            .map(|reading| (reading.metric, reading.value))
            .collect::<Vec<_>>(),
        [("heartRate", Some(142))]
    );

    // The five value types in their fixed order: power resolves the meter
    // (priority), cadence the trainer, heart rate the strap, speed nothing,
    // target nothing without a ride.
    assert_eq!(
        dto.values
            .iter()
            .map(|value| value.value_type)
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed", "target"]
    );
    let power = value(&dto, "power");
    assert_eq!(power.value, Some(218));
    assert_eq!(power.device_id.as_deref(), Some("fake-power"));
    assert_eq!(power.device_name.as_deref(), Some("Fake Power"));
    assert_eq!(power.age_ms, Some(0));
    assert!(!power.stale);
    assert_eq!(power.mode, None);
    let cadence = value(&dto, "cadence");
    assert_eq!(cadence.value, Some(88));
    assert_eq!(cadence.device_id.as_deref(), Some("fake-kickr"));
    assert_eq!(cadence.device_name.as_deref(), Some("Fake Kickr"));
    let heart = value(&dto, "heartRate");
    assert_eq!(heart.value, Some(142));
    assert_eq!(heart.device_id.as_deref(), Some("fake-hr"));
    assert_eq!(heart.device_name.as_deref(), Some("Fake Strap"));
    let speed = value(&dto, "speed");
    assert_eq!(speed.value, None);
    assert_eq!(speed.device_id, None);
    assert_eq!(speed.age_ms, None);
    assert!(!speed.stale);
    let target = value(&dto, "target");
    assert_eq!(target.value, None);
    assert_eq!(target.mode, None);
    assert!(!target.stale);
    assert_eq!(
        dto.erg_regulates_on.as_deref(),
        Some("fake-kickr:power"),
        "the ERG key is the control trainer's own power, in the LiveReadout spelling"
    );

    // A pure read beside it is unaffected: `devices_state` is still the
    // structural answer and the same numbers are not part of it.
    let state = shell.devices_state().expect("the devices state answers");
    assert_eq!(state.devices.len(), 3);
    assert_eq!(
        state
            .resolved
            .iter()
            .find(|row| row.metric == "power")
            .and_then(|row| row.device_id.as_deref()),
        Some("fake-power")
    );

    // Two seconds later, with nothing new on the wire: the same numbers read
    // stale, the values stay in the read (the screen shows `—` and STALE).
    clock.advance_ms(2_000);
    let stale = shell.device_readings().expect("the device readings answer");
    for value_type in ["power", "cadence", "heartRate"] {
        let reading = value(&stale, value_type);
        assert_eq!(reading.age_ms, Some(2_000), "{value_type} aged");
        assert!(reading.stale, "{value_type} is stale at 2 s");
    }
    assert_eq!(value(&stale, "power").value, Some(218));
    assert_eq!(value(&stale, "cadence").value, Some(88));
    assert_eq!(value(&stale, "heartRate").value, Some(142));
    assert!(
        row(&stale, "fake-kickr")
            .readings
            .iter()
            .all(|reading| reading.stale),
        "the per-device rows age with the value types"
    );
    assert!(
        !value(&stale, "target").stale && value(&stale, "target").value.is_none(),
        "no ride: the target stays absent and is never stale"
    );
    shell.shutdown();
}

/// A read with no device registered answers the empty shape: no rows, the
/// five value types all absent and no ERG key.
#[test]
fn a_fresh_shell_answers_no_devices_and_five_absent_value_types() {
    let (_dir, shell, _clock) = world("fresh", FakeTrainer::new(controllable()));
    let dto = shell.device_readings().expect("the device readings answer");
    assert!(dto.devices.is_empty());
    assert_eq!(
        dto.values
            .iter()
            .map(|value| value.value_type)
            .collect::<Vec<_>>(),
        ["power", "cadence", "heartRate", "speed", "target"]
    );
    for value in &dto.values {
        assert_eq!(value.value, None);
        assert_eq!(value.device_id, None);
        assert_eq!(value.device_name, None);
        assert_eq!(value.age_ms, None);
        assert!(!value.stale);
        assert_eq!(value.mode, None);
    }
    assert_eq!(dto.erg_regulates_on, None);
    // The read is stable: a second call answers the same document.
    assert_eq!(
        shell.device_readings().expect("the device readings answer"),
        dto
    );
    shell.shutdown();
}

/// A link error at the idle read marks the device `lost` (DEV-05) and answers
/// `Ok(0)` through the service — the screen gets the empty shape, not an
/// error, and the unread sample is not taken over.
#[test]
fn a_link_error_at_the_idle_read_marks_the_device_lost_instead_of_failing() {
    let mut trainer = FakeTrainer::new(controllable());
    trainer.samples.push_back(sb_ports::SampleTick {
        source: sb_domain::SourceId::new(
            sb_domain::DeviceId::new("fake-kickr"),
            sb_domain::Metric::Power,
        ),
        at: sb_domain::Millis::ZERO,
        power: Some(sb_domain::Watt::new(205).unwrap()),
        cadence_rpm: Some(88),
        heart_rate_bpm: None,
        speed_kmh: None,
    });
    trainer
        .poll_errors
        .push_back(PortError::Disconnected("the link dropped".into()));
    let (_dir, shell, _clock) = world("lost", trainer);
    shell.scan_devices(50).expect("the scan answers");
    shell.pair_device("fake-kickr").expect("the trainer pairs");

    let dto = shell.device_readings().expect("the device readings answer");
    assert_eq!(dto.devices.len(), 1);
    assert_eq!(dto.devices[0].device_id, "fake-kickr");
    assert_eq!(dto.devices[0].state, "lost");
    assert!(
        dto.devices[0]
            .readings
            .iter()
            .all(|reading| reading.value.is_none() && reading.age_ms.is_none() && !reading.stale),
        "the unread sample is not taken over"
    );
    let power = value(&dto, "power");
    assert_eq!(power.value, None);
    assert_eq!(power.device_id, None, "a lost device resolves nothing");
    assert_eq!(dto.erg_regulates_on, None);
    shell.shutdown();
}
