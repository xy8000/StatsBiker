//! The named connect/scan/pair failure vocabulary (DEV-01, PLT-19, F3).
//!
//! A connect, a scan or a pair can fail for reasons an athlete can tell apart
//! and act on: the device is not there, the adapter is off, Bluetooth access
//! was denied, another program holds the device, the adapter cannot hold
//! another link, the device did not answer in time, the device does not offer
//! what is needed, the device refused, or the adapter could not name it.
//!
//! The vocabulary lives here, once (CORE RULE, core once): the adapter's
//! classification, the error DTO and the UI copy all read the same words, so
//! none of them can drift. An OS or stack error text is **not** part of it —
//! the adapter classifies the text into one of these words and keeps the text
//! to itself (PLT-19). The sentences below are the athlete-facing English
//! (PLT-19); a client never quotes the adapter's own error text.

use std::fmt;

/// Why a connect, a scan or a pair failed (DEV-01, PLT-19, F3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceFailure {
    /// The device was not found: switched off, out of range, or gone.
    NotFound,
    /// No Bluetooth adapter is available (switched off, no radio, no bridge).
    NoAdapter,
    /// Bluetooth access was denied (the OS permission or the D-Bus policy).
    PermissionDenied,
    /// Another program may hold the adapter or the device (#286) — a
    /// suspicion and worded as one, never claimed as proof.
    BusyOtherProgram,
    /// The adapter or controller cannot hold another simultaneous link (F4).
    OutOfSlots,
    /// The device did not answer within the budgeted time.
    Timeout,
    /// The device or the adapter does not offer what was asked (DEV-01).
    Unsupported,
    /// The device said no: it rejected the connection or the request.
    DeviceRejected,
    /// The adapter could not name the reason; the OS text stays in the
    /// diagnostics (PLT-25) and never in this word.
    Unknown,
}

impl DeviceFailure {
    /// Every reason, in the fixed order the contract lists them.
    pub const ALL: [DeviceFailure; 9] = [
        DeviceFailure::NotFound,
        DeviceFailure::NoAdapter,
        DeviceFailure::PermissionDenied,
        DeviceFailure::BusyOtherProgram,
        DeviceFailure::OutOfSlots,
        DeviceFailure::Timeout,
        DeviceFailure::Unsupported,
        DeviceFailure::DeviceRejected,
        DeviceFailure::Unknown,
    ];

    /// The contract word (`notFound`, `noAdapter`, …): what the error DTO
    /// carries as `reason` and what the UI keys its copy on. The vocabulary
    /// lives here so adapter, DTO and UI cannot drift.
    pub const fn word(self) -> &'static str {
        match self {
            DeviceFailure::NotFound => "notFound",
            DeviceFailure::NoAdapter => "noAdapter",
            DeviceFailure::PermissionDenied => "permissionDenied",
            DeviceFailure::BusyOtherProgram => "busyOtherProgram",
            DeviceFailure::OutOfSlots => "outOfSlots",
            DeviceFailure::Timeout => "timeout",
            DeviceFailure::Unsupported => "unsupported",
            DeviceFailure::DeviceRejected => "deviceRejected",
            DeviceFailure::Unknown => "unknown",
        }
    }

    /// The copy key of this reason (`screens.pair.reason.<word>`): the one
    /// entry of the UI's string table that carries the athlete-language
    /// reason line. One key per word, so the UI never maps words itself.
    pub const fn copy_key(self) -> &'static str {
        match self {
            DeviceFailure::NotFound => "screens.pair.reason.notFound",
            DeviceFailure::NoAdapter => "screens.pair.reason.noAdapter",
            DeviceFailure::PermissionDenied => "screens.pair.reason.permissionDenied",
            DeviceFailure::BusyOtherProgram => "screens.pair.reason.busyOtherProgram",
            DeviceFailure::OutOfSlots => "screens.pair.reason.outOfSlots",
            DeviceFailure::Timeout => "screens.pair.reason.timeout",
            DeviceFailure::Unsupported => "screens.pair.reason.unsupported",
            DeviceFailure::DeviceRejected => "screens.pair.reason.deviceRejected",
            DeviceFailure::Unknown => "screens.pair.reason.unknown",
        }
    }

    /// The one-line English sentence for the athlete and the connection log
    /// (PLT-19): what happened and what to do next. Never quotes the OS text.
    pub const fn sentence(self) -> &'static str {
        match self {
            DeviceFailure::NotFound => {
                "The device was not found. Switch it on, keep it close, then scan again."
            }
            DeviceFailure::NoAdapter => {
                "No Bluetooth adapter is available. Switch Bluetooth on and try again."
            }
            DeviceFailure::PermissionDenied => {
                "Bluetooth access was denied. Allow Bluetooth for StatsBiker and try again."
            }
            DeviceFailure::BusyOtherProgram => {
                "Bluetooth is busy — another program may be using this device. \
                 Close it and try again."
            }
            DeviceFailure::OutOfSlots => {
                "This Bluetooth adapter cannot hold another connection. \
                 Disconnect a device and try again."
            }
            DeviceFailure::Timeout => {
                "The device did not answer in time. Keep it close and try again."
            }
            DeviceFailure::Unsupported => {
                "This device does not offer what StatsBiker needs. Serve another device."
            }
            DeviceFailure::DeviceRejected => {
                "The device rejected the connection. Put it in pairing mode and try again."
            }
            DeviceFailure::Unknown => {
                "The device could not be reached. Switch it on, keep it close, then try again."
            }
        }
    }

    /// ERG-01 / DEV-01: may a retry clear this reason? A busy adapter, a
    /// timeout, a denied permission the athlete grants and an unnamed
    /// transport failure can clear; a missing device, a missing adapter, a
    /// full adapter (F4: no reconnect of a limit refusal), something
    /// unsupported and a refusal cannot.
    pub const fn retryable(self) -> bool {
        match self {
            DeviceFailure::BusyOtherProgram
            | DeviceFailure::Timeout
            | DeviceFailure::PermissionDenied
            | DeviceFailure::Unknown => true,
            DeviceFailure::NotFound
            | DeviceFailure::NoAdapter
            | DeviceFailure::OutOfSlots
            | DeviceFailure::Unsupported
            | DeviceFailure::DeviceRejected => false,
        }
    }

    /// Read a contract word back. `None` for anything that is not one of the
    /// nine words — an OS error text is not a reason and never a default.
    pub fn parse(word: &str) -> Option<DeviceFailure> {
        DeviceFailure::ALL
            .into_iter()
            .find(|reason| reason.word() == word)
    }
}

/// The sentence is the athlete-facing message (PLT-19).
impl fmt::Display for DeviceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.sentence())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DEV-01: every failed connect, scan or pair answers one word of the
    /// shared vocabulary — a closed set of nine words, each with its copy key
    /// and an English sentence (PLT-19). The word is what the contract carries;
    /// an OS error text never is.
    #[test]
    fn dev01_a_failed_connect_answers_one_named_reason_word() {
        assert_eq!(DeviceFailure::ALL.len(), 9);
        for reason in DeviceFailure::ALL {
            assert_eq!(
                DeviceFailure::parse(reason.word()),
                Some(reason),
                "the word round-trips: {}",
                reason.word()
            );
            assert_eq!(
                reason.copy_key(),
                format!("screens.pair.reason.{}", reason.word())
            );
            let sentence = reason.sentence();
            assert!(
                sentence.starts_with(|c: char| c.is_ascii_uppercase()),
                "{sentence}"
            );
            assert!(sentence.ends_with('.'), "{sentence}");
            // PLT-19: the sentence an athlete reads names the reason in
            // English, never a transport word.
            let lower = sentence.to_ascii_lowercase();
            assert!(!lower.contains("d-bus"), "{sentence}");
            assert!(!lower.contains("bluez"), "{sentence}");
            assert!(!lower.contains("0x"), "{sentence}");
        }
    }

    /// DEV-01: the words are distinct, so a contract word identifies exactly
    /// one reason.
    #[test]
    fn dev01_the_reason_words_are_distinct() {
        for (index, reason) in DeviceFailure::ALL.iter().enumerate() {
            for other in DeviceFailure::ALL.iter().skip(index + 1) {
                assert_ne!(reason.word(), other.word());
                assert_ne!(reason.copy_key(), other.copy_key(), "{}", reason.word());
            }
        }
    }

    /// PLT-19 (#286): the contention reason keeps the honest wording — another
    /// program **may** hold the device, it is never claimed as proof.
    #[test]
    fn plt19_the_contention_reason_keeps_the_honest_may_wording() {
        let sentence = DeviceFailure::BusyOtherProgram.sentence();
        assert!(sentence.contains("may be using"), "{sentence}");
        assert!(!sentence.contains("is being used by another"), "{sentence}");
    }

    /// ERG-01 / DEV-01 / F4: only a reason a second try can clear asks for a
    /// retry; a missing device, a missing adapter, a full adapter (out of
    /// slots), something unsupported and a refusal do not.
    #[test]
    fn erg01_only_a_reason_a_second_try_can_clear_is_retryable() {
        assert!(DeviceFailure::BusyOtherProgram.retryable());
        assert!(DeviceFailure::Timeout.retryable());
        assert!(DeviceFailure::PermissionDenied.retryable());
        assert!(DeviceFailure::Unknown.retryable());
        assert!(!DeviceFailure::NotFound.retryable());
        assert!(!DeviceFailure::NoAdapter.retryable());
        assert!(!DeviceFailure::OutOfSlots.retryable());
        assert!(!DeviceFailure::Unsupported.retryable());
        assert!(!DeviceFailure::DeviceRejected.retryable());
    }

    /// DEV-01 / PLT-19: an OS error text is never a reason word — a contract
    /// reason is one of the vocabulary's words or nothing at all.
    #[test]
    fn plt19_an_os_error_text_is_not_a_reason_word() {
        assert_eq!(
            DeviceFailure::parse("ble: D-Bus error: org.bluez.Error.Failed"),
            None
        );
        assert_eq!(DeviceFailure::parse(""), None);
        assert_eq!(DeviceFailure::parse("NotFound"), None);
        assert_eq!(
            DeviceFailure::parse("notFound"),
            Some(DeviceFailure::NotFound)
        );
    }
}
