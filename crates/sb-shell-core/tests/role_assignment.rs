//! DEV-04 (#554): the role-assignment command path on the shared shell —
//! a controllable trainer takes the control role back when no other device
//! holds it, the port's control link follows the role, a refusal answers its
//! named reason word and copy key (never wire text), and the remembered row
//! keeps the promoted role.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{AppError, HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::{DeviceId, DeviceRole, RoleRefusal};
use sb_ipc::ErrorDto;
use sb_ports::{Capabilities, ClockPort, RememberedDevicesPort, TrainerPort};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-role-assignment-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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

fn world(tag: &str, trainer: impl TrainerPort + Send + 'static) -> (DataDir, Shell) {
    let dir = DataDir::new(tag);
    let clock = Arc::new(ManualClock::new(EPOCH_MS));
    let runtime = Runtime {
        clock: Arc::clone(&clock) as Arc<dyn ClockPort + Send + Sync>,
        log: SqliteStore::open_in_data_dir(&dir.0).expect("the store opens in the temp dir"),
        trainer: Box::new(trainer),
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
    let shell = Shell::from_runtime(runtime, Duration::from_secs(600)).expect("the shell opens");
    (dir, shell)
}

/// DEV-04 (#554, operator answer 2026-12-29): a controllable trainer takes
/// the `Control` role back once no other device holds it — refused with the
/// named `controlHeld` word while the holder is there, promoted after the
/// holder is forgotten, the ERG target then written and the screen's
/// `ERG regulates on …` key naming the promoted trainer, and the remembered
/// row keeps the promoted `control` role for the next start.
#[test]
fn dev_04_promoted_trainer_takes_control_and_erg_regulates_on_it() {
    let trainer = FakeTrainer::new(controllable()).with_sensor(
        "fake-kickr-2",
        "Second Kickr",
        controllable(),
    );
    let (dir, shell) = world("promote", trainer);

    let paired = shell.pair_trainer(50).expect("the first trainer pairs");
    let lines = shell
        .connect_device("fake-kickr-2")
        .expect("the second trainer connects beside the first");
    assert_eq!(
        lines[1].role, "power",
        "the second trainer measures while control is held"
    );

    // While the holder is there the promotion is refused with the named word
    // and its copy key — the sheet never prints the wire reason.
    let refused = shell
        .set_device_role("fake-kickr-2", "control")
        .expect_err("no hand-over between two connected trainers");
    assert_eq!(refused.reason.as_deref(), Some("controlHeld"));
    assert_eq!(
        refused.copy_key.as_deref(),
        Some("screens.devices.roleSheet.refused.controlHeld")
    );
    assert_eq!(refused.message, RoleRefusal::ControlHeld.sentence());
    assert!(!refused.message.contains("role assignment refused"));
    assert!(!refused.message.contains("another device already holds"));

    // The holder is forgotten; the second trainer takes the free role.
    shell
        .forget_device(&paired.device_id)
        .expect("the holder is forgotten");
    let lines = shell
        .set_device_role("fake-kickr-2", "control")
        .expect("the second trainer takes the free control role");
    let promoted = lines
        .iter()
        .find(|line| line.id == "fake-kickr-2")
        .expect("the promoted line");
    assert_eq!(promoted.role, "control");

    // The control holder keeps Control (no hand-over) — named refusal.
    let kept = shell
        .set_device_role("fake-kickr-2", "power")
        .expect_err("the control trainer keeps Control while it is connected");
    assert_eq!(kept.reason.as_deref(), Some("controlKept"));
    assert_eq!(
        kept.copy_key.as_deref(),
        Some("screens.devices.roleSheet.refused.controlKept")
    );

    // The ERG loop regulates on the promoted trainer and a target is written.
    let readings = shell.device_readings().expect("the device readings answer");
    assert_eq!(
        readings.erg_regulates_on.as_deref(),
        Some("fake-kickr-2:power"),
        "the ERG loop regulates on the promoted trainer"
    );
    shell
        .choose_workout("starter-vo2max-30-15")
        .expect("choose the starter");
    let running = shell.go(None).expect("GO reaches the promoted trainer");
    assert_eq!(running.state, "running");
    assert_eq!(running.written_target_w, Some(110));
    let _ = shell.finish_ride();
    shell.shutdown();

    // DEV-11: the remembered row keeps the promoted role across starts.
    let store = SqliteStore::open_in_data_dir(&dir.0).expect("the store opens");
    let remembered = store
        .load_remembered_devices()
        .expect("remembered devices load");
    let row = remembered
        .iter()
        .find(|row| row.id.as_str() == "fake-kickr-2")
        .expect("the promoted trainer is remembered");
    assert_eq!(row.role, DeviceRole::Control);
}

/// DEV-04 (#554): every role refusal answers one word of the shared
/// vocabulary with its copy key and English sentence, never a wire sentence.
#[test]
fn dev_04_a_refused_role_answers_its_named_word_and_copy_key() {
    for refusal in RoleRefusal::ALL {
        let dto = ErrorDto::from(&AppError::RoleRefused {
            device: DeviceId::new("kickr"),
            reason: refusal,
        });
        assert_eq!(dto.reason.as_deref(), Some(refusal.word()));
        assert_eq!(dto.copy_key.as_deref(), Some(refusal.copy_key()));
        assert_eq!(dto.message, refusal.sentence());
        assert!(!dto.retryable, "a refused role is not retried");
        assert!(!dto.message.contains("role assignment refused"));
    }
}
