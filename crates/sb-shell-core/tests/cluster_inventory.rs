//! CS-08 shell rigs: the peripheral inventory and the read-only `KNOWN`
//! section at the shell boundary (`docs/planning/cluster-session-plan.md` §6;
//! CLU-15, DEV-05, Q66 = b).
//!
//! The shell is built over a real SQLite store in a temp directory and an
//! injected `FakeClusterService`, so the test proves what the shell's cluster
//! lane hands to the port: the peripherals the device registry holds a live
//! link to (with their capability word, kind, protocol and link score), the
//! removal of a row when the link goes, and the remembered device list
//! published for the read-only `KNOWN` section.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceRole, Metric};
use sb_ports::cluster_session::PeripheralCapability;
use sb_ports::{
    Capabilities, ClockPort, ClusterPlatform, ClusterServicePort, ClusterTransportKind,
    RememberedDevice, RememberedDevicesPort, SettingsPort, ThisDevice,
};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{
    FAKE_RSSI_DBM, FakeClusterService, FakeProbe, FakeTrainer, InMemorySecrets, ManualClock,
};

const EPOCH_MS: u64 = 1_797_444_000_000;
const SLOW_TICK: Duration = Duration::from_secs(600);
/// This device's cluster id.
const OWN: &str = "9c1f0c2b3d4e5f60718293a4b5c6d8f4";

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-cluster-inventory-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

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

fn heart_rate() -> Capabilities {
    Capabilities {
        heart_rate: true,
        ..Capabilities::default()
    }
}

fn this_device() -> ThisDevice {
    ThisDevice {
        id: OWN.to_string(),
        short_id: OWN.chars().rev().take(4).collect(),
        name: "LP-XPS 15".to_string(),
        platform: ClusterPlatform::Laptop,
        transport: ClusterTransportKind::Wired,
    }
}

struct World {
    _dir: DataDir,
    shell: Shell,
    cluster: FakeClusterService,
}

/// A shell over a fresh store (remembering `fake-mps` as a power meter, with
/// the power priority naming it first) and an injected cluster service.
fn world(tag: &str) -> World {
    let dir = DataDir::new(tag);
    {
        let mut store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
        store
            .remember_device(&RememberedDevice::new(
                DeviceId::new("fake-mps"),
                "Fake MPS",
                DeviceRole::Power,
            ))
            .expect("the power meter is remembered");
        store
            .save_metric_priority(Metric::Power, &[DeviceId::new("fake-mps")])
            .expect("the power priority names the meter first");
    }
    let cluster = FakeClusterService::new(this_device(), EPOCH_MS as i64);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(controllable()).with_sensor(
            "fake-hr",
            "Fake HR",
            heart_rate(),
        )),
        probe: Box::new(FakeProbe::new(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::NotAsked,
        })),
        library: WorkoutLibrary::starter(),
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime_with_cluster(
        runtime,
        SLOW_TICK,
        Arc::new(cluster.clone()) as Arc<dyn ClusterServicePort + Send + Sync>,
    )
    .expect("the shell opens");
    World {
        _dir: dir,
        shell,
        cluster,
    }
}

/// CLU-15: the shell publishes every peripheral the device registry holds a
/// live link to — the endpoint id, kind, protocol (`ble`), the capability word
/// (`control` / `read`), the link score and the signal reading — and a
/// peripheral whose link is gone leaves the list (CLU-18).
#[test]
fn clu15_the_shell_publishes_the_live_peripherals_and_removes_a_forgotten_one() {
    let world = world("publish");
    // Discovery reports the link signal (BE-46); pair_device connects what the
    // scan registered.
    world.shell.scan_devices(50).expect("the scan settles");
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    world.shell.pair_device("fake-hr").expect("the strap pairs");

    let rows = world.cluster.published_peripherals();
    assert_eq!(rows.len(), 2, "the two live links are published: {rows:?}");
    let trainer = rows
        .iter()
        .find(|row| row.peripheral_id == "fake-kickr")
        .expect("the trainer row");
    assert_eq!(trainer.name, "Fake Kickr");
    assert_eq!(trainer.kind, "trainer");
    assert_eq!(trainer.protocol, "ble");
    assert_eq!(trainer.capability, PeripheralCapability::Control);
    assert_eq!(trainer.capability.word(), "control");
    assert_eq!(trainer.rssi_dbm, Some(i16::from(FAKE_RSSI_DBM)));
    // No control attempt recorded yet: score 1, no round-trip or loss.
    assert_eq!(trainer.score.value(), 1);
    assert_eq!(trainer.rtt_p95_ms, None);
    assert_eq!(trainer.loss_permille, None);

    let strap = rows
        .iter()
        .find(|row| row.peripheral_id == "fake-hr")
        .expect("the strap row");
    assert_eq!(strap.kind, "heart_rate");
    assert_eq!(strap.capability, PeripheralCapability::Read);
    assert_eq!(strap.capability.word(), "read");

    // The trainer is forgotten: its link goes and the row leaves the next
    // published list within 1 s (the publication happens on the state change).
    world
        .shell
        .forget_device("fake-kickr")
        .expect("the trainer is forgotten");
    let rows = world.cluster.published_peripherals();
    assert!(
        rows.iter().all(|row| row.peripheral_id != "fake-kickr"),
        "the forgotten trainer left the inventory: {rows:?}"
    );
    assert!(
        rows.iter().any(|row| row.peripheral_id == "fake-hr"),
        "the strap keeps its row: {rows:?}"
    );
}

/// Q66 = b: the shell publishes its remembered device list into the read-only
/// `KNOWN` section — names, roles and priority — and a forgotten device leaves
/// the list. Nothing of it enters the live inventory.
#[test]
fn q66_b_the_shell_publishes_the_remembered_devices_read_only() {
    let world = world("known");
    // The first publication at start carries the remembered device list.
    let known = world.cluster.published_known_devices();
    assert_eq!(known.len(), 1, "one remembered device at start: {known:?}");
    assert_eq!(known[0].device_id, "fake-mps");
    assert_eq!(known[0].name, "Fake MPS");
    assert_eq!(known[0].role, "power");
    assert_eq!(
        known[0].priority,
        Some(1),
        "first in the power priority list (the Devices screen's PRIORITY 1)"
    );
    // The row shape carries no control affordance and no score.
    let debug = format!("{:?}", known[0]).to_lowercase();
    assert!(!debug.contains("score"), "{debug}");
    assert!(!debug.contains("capability"), "{debug}");
    assert!(!debug.contains("permit"), "{debug}");
    // The remembered list is not in the live inventory.
    assert!(world.cluster.published_peripherals().is_empty());

    // A paired device is remembered too (the connect flow), so the next
    // publication lists it beside the meter.
    world
        .shell
        .pair_device("fake-kickr")
        .expect("the trainer pairs");
    let known = world.cluster.published_known_devices();
    assert!(
        known.iter().any(|row| row.device_id == "fake-kickr"
            && row.role == "control"
            && row.priority.is_none()),
        "the remembered trainer is listed with its control role: {known:?}"
    );

    // Forgetting the meter removes it from the published KNOWN list.
    world
        .shell
        .forget_device("fake-mps")
        .expect("the meter is forgotten");
    let known = world.cluster.published_known_devices();
    assert!(
        known.iter().all(|row| row.device_id != "fake-mps"),
        "the forgotten meter left the KNOWN list: {known:?}"
    );
}
