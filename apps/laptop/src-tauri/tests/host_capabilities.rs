//! BE-47 — the host capability probe at the shell boundary (PLT-12, PLT-18).
//!
//! A fresh `sim` shell wires `SimProbe` and answers `ble: true, ant: false,
//! background_recording: false, notifications: true` (BE-78); a shell over a
//! probe double answers the double's current answer on every call, so flipping
//! the answer flips the next read without rebuilding the shell — the probe is
//! never cached at boot.

use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_ports::{Capabilities, ClockPort, HostCapabilities, LocalNetworkAccess};
use sb_shell_laptop::{Runtime, Shell};
use sb_testkit::{FakeProbe, FakeTrainer, ManualClock};

const SLOW_TICK: Duration = Duration::from_secs(3_600);

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("sb-host-capabilities-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_probe_double_whose_answer_flips_is_answered_flipped_without_rebuilding_the_shell() {
    let dir = temp_dir("flip");
    let probe = FakeProbe::new(HostCapabilities {
        ble: false,
        ant: false,
        background_recording: false,
        notifications: false,
        local_network: LocalNetworkAccess::NotAsked,
    });
    let runtime = Runtime {
        clock: Arc::new(ManualClock::new(1_700_000_000_000)) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(probe.clone()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    };
    let shell = Shell::from_runtime(runtime, SLOW_TICK).expect("the shell opens");

    assert_eq!(
        shell
            .host_capabilities()
            .expect("the host capabilities answer"),
        HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: LocalNetworkAccess::NotAsked,
        }
    );
    probe.set_answer(HostCapabilities {
        ble: true,
        ant: false,
        background_recording: false,
        notifications: true,
        local_network: LocalNetworkAccess::NotAsked,
    });
    assert_eq!(
        shell
            .host_capabilities()
            .expect("the host capabilities answer"),
        HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::NotAsked,
        }
    );
    probe.set_answer(HostCapabilities {
        ble: false,
        ant: false,
        background_recording: false,
        notifications: false,
        local_network: LocalNetworkAccess::NotAsked,
    });
    assert_eq!(
        shell
            .host_capabilities()
            .expect("the host capabilities answer"),
        HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: LocalNetworkAccess::NotAsked,
        }
    );

    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fresh `sim` shell answers `ble: true, ant: false, notifications: true`,
/// local network access allowed (the simulator's stand-in laptop needs no
/// permission) and no background recording from its wired probe
/// (A-BLE-2, BE-47, BE-78, issue #494).
#[cfg(all(feature = "sim", not(feature = "ble")))]
#[test]
fn a_fresh_sim_shell_answers_ble_and_no_ant() {
    let dir = temp_dir("sim");
    let shell = Shell::open(&dir).expect("the sim shell opens");
    assert_eq!(
        shell
            .host_capabilities()
            .expect("the host capabilities answer"),
        HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::Allowed,
        }
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
