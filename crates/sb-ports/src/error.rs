//! The one error type crossing a port. It says what happened to the athlete's
//! ride, not what the transport did: `Disconnected` is a fact about the link,
//! never a `DBusError` or an `IOError` number.
//!
//! `Display` is the message the connection log records (DEV-10) and the notice
//! quotes; it is written in English (PLT-19).
//!
//! A connect, scan or pair failure answers one word of the shared
//! [`DeviceFailure`] vocabulary (DEV-01, PLT-19, F3) — the adapter classifies
//! the OS text at its edge and keeps that text to itself.

use std::fmt;

use sb_domain::DeviceFailure;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PortError {
    /// The adapter cannot do this on this build/target (no radio, no bridge).
    #[error("unavailable: {0}")]
    Unavailable(&'static str),

    /// The platform refused the one OS route the athlete asked for (#434): the
    /// platform's own reason, carried verbatim (on Android the Kotlin probe
    /// answers the exception class and message of the rejected settings
    /// intent, or that no activity is running). Permanent — a retry cannot
    /// open a screen the system does not resolve.
    #[error("unavailable: {0}")]
    UnavailableReason(String),

    /// The device is not there any more.
    #[error("device {0} not found")]
    NotFound(String),

    /// A write or a read exceeded its budget (2 s per write, §9.4).
    #[error("timed out after {0} ms")]
    Timeout(u64),

    /// The device said no. `code` is the device's own code, kept verbatim for
    /// the connection log; `permanent` decides retry (ERG-01).
    #[error("rejected by device (code {code})")]
    Rejected { code: u8, permanent: bool },

    /// The link dropped. Recovery is DEV-07's job, not the use case's.
    #[error("disconnected: {0}")]
    Disconnected(String),

    /// The peripheral does not expose what was asked for (DEV-01: read-only).
    #[error("unsupported: {0}")]
    Unsupported(&'static str),

    /// The Bluetooth adapter or the device refused access because something
    /// else holds it (#286): classified at the adapter from the OS error
    /// (`adapter busy`, `device busy`, `access denied`, …) — never a raw OS
    /// error string above the adapter. A contention *suspicion*, not proof:
    /// the message it raises says another program **may** be using it.
    #[error("bluetooth busy: {0}")]
    Busy(&'static str),

    /// A connect, scan or pair failed for a named reason (DEV-01, PLT-19, F3):
    /// `reason` is the shared vocabulary word the notice and the error DTO
    /// answer with. `detail` is the OS/stack's own text, kept for the
    /// diagnostics (PLT-25) only and never part of `Display` or a message the
    /// athlete reads.
    #[error("{reason}")]
    Device {
        reason: DeviceFailure,
        detail: Option<String>,
    },

    /// The local store could not complete the operation: a corrupt stored
    /// value, a schema version newer than this build knows, or a write
    /// refused by an invariant. Never turned into a silent default (PLT-09,
    /// ADR-0007).
    #[error("store error: {0}")]
    Store(String),

    /// The OS keystore cannot be used on this build/target, or refused the
    /// call (BE-59, Q41 = a, SYNC-09): with no plain-text fallback the key is
    /// not saved and sync asks again. Permanent — a retry cannot find a
    /// keystore that is not there.
    #[error("secret store unavailable")]
    SecretUnavailable,

    /// The export file could not be written where the athlete chose (BE-38,
    /// Q32 = c): an empty path, a missing or read-only destination directory,
    /// or a rename that failed after the temp file was written. Permanent —
    /// the same path cannot succeed on a retry — and never a partial file
    /// (the temp file is removed before the error is returned).
    #[error("could not write the export file: {0}")]
    ExportWrite(String),

    /// The backup document could not be read from the path the operator chose
    /// (BE-73, DATA-10): a missing, unreadable or non-text file. Permanent —
    /// the same path cannot succeed on a retry — and nothing was written.
    #[error("could not read the backup file: {0}")]
    BackupFile(String),

    /// Reading the remote copy of a synced activity failed (BE-65, SYNC-05):
    /// the destination answered with a status other than 200 (found) or 404
    /// (gone) — a refused credential, a rate limit, a server or transport
    /// failure — or the answer was not the documented activity. The message
    /// is the sanitised status line plus the body's message; never a key.
    /// Nothing was written: the ride keeps its stored state and the next check
    /// may try again.
    #[error("remote activity read failed: {0}")]
    RemoteRead(String),

    /// The cluster transport or its crypto failed (CLU-01, CLU-02, PLT-20): a
    /// device certificate that could not be generated or loaded, a TLS
    /// handshake that failed, a frame that did not parse. The message names no
    /// key material.
    #[error("cluster error: {0}")]
    Cluster(String),
}

impl PortError {
    /// ERG-01: never retry a permanent error.
    pub fn is_permanent(&self) -> bool {
        match self {
            PortError::Rejected { permanent, .. } => *permanent,
            PortError::Device { reason, .. } => !reason.retryable(),
            PortError::Unsupported(_)
            | PortError::Unavailable(_)
            | PortError::UnavailableReason(_)
            | PortError::NotFound(_)
            | PortError::Store(_)
            | PortError::SecretUnavailable
            | PortError::ExportWrite(_)
            | PortError::BackupFile(_) => true,
            _ => false,
        }
    }

    /// Whether the adapter classified this as Bluetooth contention (#286):
    /// another program may hold the adapter or the device.
    pub fn is_contention(&self) -> bool {
        matches!(self.failure_reason(), Some(DeviceFailure::BusyOtherProgram))
    }

    /// The named connect/scan/pair reason this error is (DEV-01, PLT-19, F3),
    /// or `None` when the error is not a device failure at all (a store
    /// failure, a broken sync read, …). Every device failure answers exactly
    /// one vocabulary word — the DTO and the notice quote it, never an OS
    /// text.
    pub fn failure_reason(&self) -> Option<DeviceFailure> {
        match self {
            PortError::Device { reason, .. } => Some(*reason),
            PortError::NotFound(_) => Some(DeviceFailure::NotFound),
            PortError::Timeout(_) => Some(DeviceFailure::Timeout),
            PortError::Rejected { .. } => Some(DeviceFailure::DeviceRejected),
            PortError::Unsupported(_) => Some(DeviceFailure::Unsupported),
            PortError::Busy(word) => Some(match *word {
                "access denied" => DeviceFailure::PermissionDenied,
                _ => DeviceFailure::BusyOtherProgram,
            }),
            PortError::Disconnected(_) => Some(DeviceFailure::Unknown),
            // `Unavailable` is a capability refusal of this build or platform
            // (no radio, no OS settings route) and `UnavailableReason` the
            // platform's own refusal — neither is a connect, scan or pair
            // failure, so neither answers a reason word.
            PortError::Unavailable(_)
            | PortError::UnavailableReason(_)
            | PortError::Store(_)
            | PortError::SecretUnavailable
            | PortError::ExportWrite(_)
            | PortError::BackupFile(_)
            | PortError::RemoteRead(_)
            | PortError::Cluster(_) => None,
        }
    }

    /// The OS/stack text the adapter kept for the diagnostics (PLT-25, F3),
    /// when it had one. Never shown in a message and never put in a DTO.
    pub fn diagnostic_detail(&self) -> Option<&str> {
        match self {
            PortError::Device { detail, .. } => detail.as_deref(),
            _ => None,
        }
    }

    /// One bounded lowercase word for a diagnostics note: the error's kind
    /// only, never its message text (which may quote stored values, #764).
    pub fn short_word(&self) -> &'static str {
        match self {
            PortError::Unavailable(_) | PortError::UnavailableReason(_) => "unavailable",
            PortError::NotFound(_) => "not found",
            PortError::Timeout(_) => "timeout",
            PortError::Rejected { .. } => "rejected",
            PortError::Disconnected(_) => "disconnected",
            PortError::Unsupported(_) => "unsupported",
            PortError::Busy(_) => "busy",
            PortError::Device { .. } => "device",
            PortError::Store(_) => "store",
            PortError::SecretUnavailable => "secret unavailable",
            PortError::ExportWrite(_) => "export write",
            PortError::BackupFile(_) => "backup file",
            PortError::RemoteRead(_) => "remote read",
            PortError::Cluster(_) => "cluster",
        }
    }
}

/// Human-readable cause for the ride log and the notice text.
impl fmt::Display for RetryAdvice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RetryAdvice::RetryAfter(ms) => write!(f, "retry after {ms} ms"),
            RetryAdvice::DoNotRetry => f.write_str("do not retry"),
        }
    }
}

/// What a caller may do about a `PortError`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryAdvice {
    RetryAfter(u64),
    DoNotRetry,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_port_error_answers_one_bounded_short_word() {
        let errors = [
            PortError::Unavailable("ble"),
            PortError::UnavailableReason("no activity".to_string()),
            PortError::NotFound("strap".to_string()),
            PortError::Timeout(2_000),
            PortError::Rejected {
                code: 3,
                permanent: true,
            },
            PortError::Disconnected("lost".to_string()),
            PortError::Unsupported("erg"),
            PortError::Busy("access denied"),
            PortError::Device {
                reason: DeviceFailure::Timeout,
                detail: Some("os text".to_string()),
            },
            PortError::Store("corrupt row".to_string()),
            PortError::SecretUnavailable,
            PortError::ExportWrite("denied".to_string()),
            PortError::BackupFile("missing".to_string()),
            PortError::RemoteRead("status 500".to_string()),
            PortError::Cluster("tls".to_string()),
        ];
        for error in errors {
            let word = error.short_word();
            assert!(!word.is_empty());
            assert!(word.len() <= 32, "one short word: {word}");
            assert!(!word.contains("corrupt"), "never the error text");
            assert_eq!(word, word.to_lowercase());
        }
        assert_eq!(PortError::Store("x".to_string()).short_word(), "store");
    }
}
