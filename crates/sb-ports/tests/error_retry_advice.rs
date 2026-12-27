//! Deterministic coverage for `PortError`'s retry advice text: the two
//! `RetryAdvice` displays are part of the port's public error vocabulary and
//! were the only uncovered lines in `sb-ports/src/error.rs`.

use sb_ports::PortError;
use sb_ports::error::RetryAdvice;

#[test]
fn retry_advice_displays_both_words() {
    assert_eq!(
        RetryAdvice::RetryAfter(1200).to_string(),
        "retry after 1200 ms"
    );
    assert_eq!(RetryAdvice::DoNotRetry.to_string(), "do not retry");
}

#[test]
fn port_error_retry_classification_is_stable() {
    assert!(!PortError::Timeout(2000).is_permanent());
    assert!(!PortError::Disconnected("link lost".into()).is_permanent());
    assert!(
        !PortError::Rejected {
            code: 1,
            permanent: false,
        }
        .is_permanent()
    );
    assert!(
        PortError::Rejected {
            code: 1,
            permanent: true,
        }
        .is_permanent()
    );
    assert!(PortError::Unsupported("no channel").is_permanent());
    assert!(PortError::Unavailable("no radio").is_permanent());
    // #434: the platform's own reason for a refused OS route, carried verbatim.
    let reason = PortError::UnavailableReason("ActivityNotFoundException: no activity".into());
    assert!(reason.is_permanent());
    assert_eq!(
        reason.to_string(),
        "unavailable: ActivityNotFoundException: no activity"
    );
    assert!(PortError::NotFound("dev".into()).is_permanent());
    assert!(PortError::Store("corrupt".into()).is_permanent());
    assert!(PortError::SecretUnavailable.is_permanent());
    assert_eq!(
        PortError::SecretUnavailable.to_string(),
        "secret store unavailable"
    );
    assert!(PortError::ExportWrite("read-only".into()).is_permanent());
    assert!(PortError::BackupFile("missing".into()).is_permanent());
    assert_eq!(
        PortError::BackupFile("missing".into()).to_string(),
        "could not read the backup file: missing"
    );
    assert!(PortError::Busy("adapter busy").is_contention());
    assert!(!PortError::Timeout(2000).is_contention());
}
