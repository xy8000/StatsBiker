//! F3 (DEV-01, PLT-19): a failed pair answers a named reason word — at the
//! shell boundary (`Shell::pair_device`) and in the error DTO the UI receives.
//! The raw OS text the adapter kept for the diagnostics never reaches either.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sb_adapter_store::SqliteStore;
use sb_app::{AppError, HostCapabilities, LocalNetworkAccess, WorkoutLibrary};
use sb_domain::DeviceFailure;
use sb_ipc::ErrorDto;
use sb_ports::{Capabilities, ClockPort, PortError, TrainerPort};
use sb_shell_core::service::Shell;
use sb_shell_core::wire::{DEFAULT_UPLOAD_BASE_URL, Runtime};
use sb_testkit::{FakeProbe, FakeTrainer, InMemorySecrets, ManualClock};

const EPOCH_MS: u64 = 1_797_444_000_000;

struct DataDir(PathBuf);

impl DataDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("sb-pair-reasons-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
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

/// DEV-01 / PLT-19 (F3): a pair that the adapter classified as another program
/// holding the radio rejects with that named reason, its copy key and the
/// retry rule — the D-Bus text the adapter kept for the diagnostics is in no
/// field of the error the UI renders.
#[test]
fn a_failed_pair_answers_a_named_retryable_reason() {
    let raw = "ble: D-Bus error: org.bluez.Error.InProgress";
    let mut trainer = FakeTrainer::new(Capabilities::default());
    trainer.connect_errors.push_back(PortError::Device {
        reason: DeviceFailure::BusyOtherProgram,
        detail: Some(raw.to_owned()),
    });
    let (dir, shell) = world("named-reason", trainer);

    let error = match shell.pair_device("fake-kickr") {
        Ok(_) => panic!("a failed connect must reject the pair"),
        Err(error) => error,
    };
    assert_eq!(error.reason.as_deref(), Some("busyOtherProgram"));
    assert_eq!(
        error.copy_key.as_deref(),
        Some("screens.pair.reason.busyOtherProgram")
    );
    assert!(
        error.retryable,
        "a busy adapter can clear on a retry: {error:?}"
    );
    assert_eq!(error.message, DeviceFailure::BusyOtherProgram.sentence());
    assert!(!error.message.contains("D-Bus"), "{}", error.message);
    assert!(!error.message.contains("org.bluez"), "{}", error.message);
    assert!(!format!("{error:?}").contains(raw));
    shell.shutdown();
    drop(dir);
}

/// ERG-01 / F4: a permanent refusal (the device was not found) rejects with
/// its named reason and is not retryable.
#[test]
fn a_permanent_pair_refusal_is_a_named_non_retryable_reason() {
    let mut trainer = FakeTrainer::new(Capabilities::default());
    trainer
        .connect_errors
        .push_back(PortError::NotFound("kickr".into()));
    let (dir, shell) = world("not-found", trainer);

    let error = match shell.pair_device("fake-kickr") {
        Ok(_) => panic!("a failed connect must reject the pair"),
        Err(error) => error,
    };
    assert_eq!(error.reason.as_deref(), Some("notFound"));
    assert_eq!(
        error.copy_key.as_deref(),
        Some("screens.pair.reason.notFound")
    );
    assert!(
        !error.retryable,
        "a missing device is not retried: {error:?}"
    );
    assert_eq!(error.message, DeviceFailure::NotFound.sentence());
    shell.shutdown();
    drop(dir);
}

/// DEV-01: one mapping test per reason word — the port error the shell gets
/// becomes the DTO word, its copy key, the vocabulary sentence and the retry
/// rule of that word.
#[test]
fn dev01_every_reason_word_is_carried_by_the_error_dto_with_its_copy_key() {
    let device = |reason: DeviceFailure, detail: Option<&str>| PortError::Device {
        reason,
        detail: detail.map(str::to_owned),
    };
    let cases: [(PortError, DeviceFailure); 9] = [
        (PortError::NotFound("kickr".into()), DeviceFailure::NotFound),
        (
            device(DeviceFailure::NoAdapter, None),
            DeviceFailure::NoAdapter,
        ),
        (
            PortError::Busy("access denied"),
            DeviceFailure::PermissionDenied,
        ),
        (
            PortError::Busy("adapter busy"),
            DeviceFailure::BusyOtherProgram,
        ),
        (
            device(DeviceFailure::OutOfSlots, None),
            DeviceFailure::OutOfSlots,
        ),
        (PortError::Timeout(2_000), DeviceFailure::Timeout),
        (
            PortError::Unsupported("no control point"),
            DeviceFailure::Unsupported,
        ),
        (
            PortError::Rejected {
                code: 4,
                permanent: true,
            },
            DeviceFailure::DeviceRejected,
        ),
        (
            PortError::Disconnected("ble: D-Bus error".into()),
            DeviceFailure::Unknown,
        ),
    ];
    for (port, reason) in cases {
        let dto = ErrorDto::from(&AppError::Port(port));
        assert_eq!(
            dto.reason.as_deref(),
            Some(reason.word()),
            "{}",
            reason.word()
        );
        assert_eq!(dto.copy_key.as_deref(), Some(reason.copy_key()));
        assert_eq!(dto.message, reason.sentence());
        assert!(!dto.message.contains("D-Bus"), "{}", dto.message);
    }
}

/// PLT-19: a D-Bus detail the adapter kept never reaches any field of the DTO.
#[test]
fn plt19_a_dbus_detail_never_reaches_the_error_dto() {
    let raw = "ble: D-Bus error: org.bluez.Error.Failed: No such object";
    let dto = ErrorDto::from(&AppError::Port(PortError::Device {
        reason: DeviceFailure::Unknown,
        detail: Some(raw.to_owned()),
    }));
    assert_eq!(dto.reason.as_deref(), Some("unknown"));
    assert_eq!(dto.copy_key.as_deref(), Some("screens.pair.reason.unknown"));
    assert!(dto.retryable);
    assert!(!format!("{dto:?}").contains(raw), "{dto:?}");
    assert!(!dto.message.contains("No such object"));
}

/// DEV-01: the shell's own bounded-wait timeout answers the named `timeout`
/// reason — and an error that is not a device failure carries no reason word.
#[test]
fn a_named_timeout_answer_is_retryable_and_a_store_error_has_no_reason_word() {
    let timeout = ErrorDto::from(DeviceFailure::Timeout);
    assert_eq!(timeout.reason.as_deref(), Some("timeout"));
    assert_eq!(
        timeout.copy_key.as_deref(),
        Some("screens.pair.reason.timeout")
    );
    assert!(timeout.retryable);
    assert_eq!(timeout.message, DeviceFailure::Timeout.sentence());

    let out_of_slots = ErrorDto::from(DeviceFailure::OutOfSlots);
    assert!(!out_of_slots.retryable, "F4: a full adapter is not retried");

    let store = ErrorDto::from(&AppError::Port(PortError::Store("corrupt".into())));
    assert_eq!(store.reason, None);
    assert_eq!(store.copy_key, None);
    assert!(store.message.contains("store error"), "{}", store.message);
}
