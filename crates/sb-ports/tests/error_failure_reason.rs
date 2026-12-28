//! F3 (DEV-01, PLT-19): every device failure a port error carries answers one
//! word of the shared vocabulary — never an OS text — and the retry rule, the
//! contention flag and the message all follow that one word.

use sb_ports::DeviceFailure;
use sb_ports::error::PortError;

fn device(reason: DeviceFailure, detail: Option<&str>) -> PortError {
    PortError::Device {
        reason,
        detail: detail.map(str::to_owned),
    }
}

/// DEV-01: one mapping test per reason word — the port error shape that
/// answers it and the copy key the UI keys its dialog copy on.
#[test]
fn dev01_each_reason_word_maps_from_its_port_error_shape() {
    let cases: [(PortError, DeviceFailure, &str); 9] = [
        (
            PortError::NotFound("kickr".into()),
            DeviceFailure::NotFound,
            "screens.pair.reason.notFound",
        ),
        (
            device(DeviceFailure::NoAdapter, None),
            DeviceFailure::NoAdapter,
            "screens.pair.reason.noAdapter",
        ),
        (
            PortError::Busy("access denied"),
            DeviceFailure::PermissionDenied,
            "screens.pair.reason.permissionDenied",
        ),
        (
            PortError::Busy("adapter busy"),
            DeviceFailure::BusyOtherProgram,
            "screens.pair.reason.busyOtherProgram",
        ),
        (
            device(DeviceFailure::OutOfSlots, None),
            DeviceFailure::OutOfSlots,
            "screens.pair.reason.outOfSlots",
        ),
        (
            PortError::Timeout(2_000),
            DeviceFailure::Timeout,
            "screens.pair.reason.timeout",
        ),
        (
            PortError::Unsupported("no control point"),
            DeviceFailure::Unsupported,
            "screens.pair.reason.unsupported",
        ),
        (
            PortError::Rejected {
                code: 4,
                permanent: true,
            },
            DeviceFailure::DeviceRejected,
            "screens.pair.reason.deviceRejected",
        ),
        (
            PortError::Disconnected("ble: D-Bus error".into()),
            DeviceFailure::Unknown,
            "screens.pair.reason.unknown",
        ),
    ];
    for (error, reason, key) in cases {
        assert_eq!(error.failure_reason(), Some(reason), "{error:?}");
        assert_eq!(reason.copy_key(), key);
        assert!(!reason.sentence().is_empty());
    }
}

/// DEV-01: an error that is not a device failure answers no reason word — a
/// store failure is not a connect failure the dialog would word.
#[test]
fn dev01_a_non_device_error_answers_no_reason_word() {
    assert_eq!(PortError::Store("corrupt".into()).failure_reason(), None);
    assert_eq!(PortError::RemoteRead("500".into()).failure_reason(), None);
    assert_eq!(
        PortError::Cluster("handshake".into()).failure_reason(),
        None
    );
    assert_eq!(PortError::SecretUnavailable.failure_reason(), None);
    assert_eq!(
        PortError::ExportWrite("read-only".into()).failure_reason(),
        None
    );
    assert_eq!(
        PortError::BackupFile("missing".into()).failure_reason(),
        None
    );
    assert_eq!(
        PortError::UnavailableReason("ActivityNotFoundException".into()).failure_reason(),
        None
    );
    // A capability refusal of this build or platform (no radio, no OS settings
    // route) is not a connect, scan or pair failure: its message keeps naming
    // the capability instead of turning into a pair reason word.
    assert_eq!(PortError::Unavailable("no radio").failure_reason(), None);
    assert_eq!(
        PortError::Unavailable("this platform has no OS settings screen").failure_reason(),
        None
    );
}

/// PLT-19: the message of a named device failure is the vocabulary sentence —
/// the OS detail it carries for the diagnostics never becomes the message.
#[test]
fn plt19_the_message_is_the_vocabulary_sentence_not_the_os_text() {
    let raw = "ble: D-Bus error: org.bluez.Error.Failed: No such object";
    let error = device(DeviceFailure::Unknown, Some(raw));
    assert_eq!(error.to_string(), DeviceFailure::Unknown.sentence());
    assert!(!error.to_string().contains("D-Bus"));
    assert!(!error.to_string().contains("org.bluez"));
    assert_eq!(error.diagnostic_detail(), Some(raw));
    assert_eq!(
        device(DeviceFailure::Timeout, None).diagnostic_detail(),
        None
    );
    // Only the named variant carries a diagnostic detail at all.
    assert_eq!(
        PortError::Disconnected(raw.into()).diagnostic_detail(),
        None
    );
}

/// ERG-01 / F4: the retry rule and the contention flag follow the reason
/// word — a full adapter (out of slots) is permanent and never contention,
/// a denied permission is no longer worded as another program's fault.
#[test]
fn f4_an_out_of_slots_refusal_is_permanent_and_never_contention() {
    let out_of_slots = device(DeviceFailure::OutOfSlots, None);
    assert!(out_of_slots.is_permanent());
    assert!(!out_of_slots.is_contention());
    assert!(device(DeviceFailure::BusyOtherProgram, None).is_contention());
    assert!(!device(DeviceFailure::Timeout, None).is_permanent());
    assert!(device(DeviceFailure::NotFound, None).is_permanent());
    assert!(device(DeviceFailure::NoAdapter, None).is_permanent());
    assert!(device(DeviceFailure::Unsupported, None).is_permanent());
    assert!(device(DeviceFailure::DeviceRejected, None).is_permanent());
    assert!(!PortError::Busy("access denied").is_contention());
    assert!(PortError::NotFound("kickr".into()).is_permanent());
    assert!(!PortError::NotFound("kickr".into()).is_contention());
}
