//! BE-50 — the devices read at the shell boundary in the default build (no
//! trainer adapter feature): the same `Shell::devices_state` service path the
//! `sim` device tests drive is exercised here over `sb-testkit` doubles, so
//! the coverage job (default features) measures it too.
//!
//! A probe double whose answer flips is answered flipped on the next read (the
//! probe is read per call, never cached at boot); a device that does not
//! supply a metric never resolves for it; and a priority naming an absent (or
//! incapable) device stays listed while the next ready source supplies the
//! metric.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_ports::{Capabilities, ClockPort};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-devices-state-service-{tag}-{}",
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

fn world(tag: &str, trainer: FakeTrainer, probe: FakeProbe) -> (DataDir, Shell) {
    let dir = DataDir::new(tag);
    let runtime = Runtime {
        clock: Arc::new(ManualClock::new(EPOCH_MS)) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
        probe: Box::new(probe),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");
    (dir, shell)
}

/// A trainer that measures cadence but reports no power capability.
fn cadence_only_trainer() -> Capabilities {
    Capabilities {
        control: true,
        simulation: true,
        resistance: true,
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

fn priority_ids(dto: &sb_ipc::DevicesDto, metric: &str) -> Vec<String> {
    dto.priorities
        .iter()
        .find(|row| row.metric == metric)
        .expect("the priority row is always present")
        .device_ids
        .clone()
}

fn resolved_row<'a>(dto: &'a sb_ipc::DevicesDto, metric: &str) -> &'a sb_ipc::ResolvedSourceDto {
    dto.resolved
        .iter()
        .find(|row| row.metric == metric)
        .expect("the resolved row is always present")
}

/// BE-50: the probe is read per call — flipping the double's answer flips the
/// next `devices_state` answer without rebuilding the shell; a fresh shell has
/// no devices, four empty priority rows and four resolved rows with no id.
#[test]
fn devices_state_answers_the_probe_per_call_and_the_fresh_rows() {
    let probe = FakeProbe::new(HostCapabilities {
        ble: false,
        ant: false,
        background_recording: false,
        notifications: false,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let (_dir, shell) = world(
        "probe",
        FakeTrainer::new(cadence_only_trainer()),
        probe.clone(),
    );

    let first = shell.devices_state().expect("the devices state answers");
    assert!(!first.capabilities.ble);
    assert!(!first.capabilities.ant);
    assert_eq!(first.capabilities.platform, std::env::consts::OS);
    assert!(first.devices.is_empty());
    assert_eq!(
        first
            .priorities
            .iter()
            .map(|row| row.metric)
            .collect::<Vec<_>>(),
        vec!["power", "cadence", "heartRate", "speed"]
    );
    assert!(first.priorities.iter().all(|row| row.device_ids.is_empty()));
    assert_eq!(
        first
            .resolved
            .iter()
            .map(|row| row.metric)
            .collect::<Vec<_>>(),
        vec!["power", "cadence", "heartRate", "speed"]
    );
    assert!(
        first
            .resolved
            .iter()
            .all(|row| row.device_id.is_none() && row.device_name.is_none())
    );

    probe.set_answer(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let second = shell.devices_state().expect("the devices state answers");
    assert!(
        second.capabilities.ble,
        "the flipped answer is read at once"
    );
    assert!(
        second.devices.is_empty(),
        "a read moves no device into the registry"
    );

    probe.set_answer(HostCapabilities {
        ble: false,
        ant: true,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let third = shell.devices_state().expect("the devices state answers");
    assert!(!third.capabilities.ble);
    assert!(third.capabilities.ant);
    shell.shutdown();
}

/// BE-50: a device that lacks a capability never resolves for that metric,
/// and a priority naming an absent device stays listed and falls through to
/// the next ready source.
#[test]
fn a_capability_lacking_device_never_resolves_and_an_absent_id_falls_through() {
    let trainer = FakeTrainer::new(cadence_only_trainer()).with_sensor(
        "fake-power",
        "Fake Power",
        power_meter(),
    );
    let probe = FakeProbe::new(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let (_dir, shell) = world("capability", trainer, probe);

    shell.scan_devices(50).expect("scan");
    shell.pair_device("fake-kickr").expect("trainer pairs");

    // The trainer measures cadence but no power: naming it for power resolves
    // to nothing — a capability, not a role label, decides.
    shell
        .set_source_priority("power", &["fake-kickr".to_owned()])
        .expect("priority stores");
    let dto = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        resolved_row(&dto, "power").device_id,
        None,
        "a device without the power capability never resolves for power"
    );
    assert_eq!(resolved_row(&dto, "power").device_name, None);
    assert_eq!(
        resolved_row(&dto, "cadence").device_id.as_deref(),
        Some("fake-kickr"),
        "its cadence capability still resolves"
    );
    assert_eq!(priority_ids(&dto, "power"), vec!["fake-kickr".to_owned()]);

    // Pair the power meter; a priority naming an absent device first still
    // lists it and falls through to the ready meter.
    shell.pair_device("fake-power").expect("meter pairs");
    shell
        .set_source_priority(
            "power",
            &[
                "ghost-meter".to_owned(),
                "fake-kickr".to_owned(),
                "fake-power".to_owned(),
            ],
        )
        .expect("priority stores");
    let dto = shell.devices_state().expect("the devices state answers");
    assert_eq!(
        priority_ids(&dto, "power"),
        vec![
            "ghost-meter".to_owned(),
            "fake-kickr".to_owned(),
            "fake-power".to_owned()
        ]
    );
    let power = resolved_row(&dto, "power");
    assert_eq!(power.device_id.as_deref(), Some("fake-power"));
    assert_eq!(power.device_name.as_deref(), Some("Fake Power"));

    // The control row stays the trainer, with its kind and signal word.
    let trainer_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-kickr")
        .expect("trainer row");
    assert_eq!(trainer_row.line.role, "control");
    assert_eq!(trainer_row.line.state, "ready");
    assert!(trainer_row.line.control);
    assert!(!trainer_row.line.power);
    assert!(trainer_row.line.cadence);
    assert_eq!(trainer_row.kind, "trainer");
    assert_eq!(trainer_row.signal, "good");
    let meter_row = dto
        .devices
        .iter()
        .find(|row| row.line.id == "fake-power")
        .expect("meter row");
    assert_eq!(meter_row.line.role, "power");
    assert_eq!(meter_row.kind, "cyclingPower");
    shell.shutdown();
}
