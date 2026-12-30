//! The `Secret` newtype a credential crosses a port in (BE-55, BE-59, SYNC-09,
//! NFR-20, §2.3 item 12).
//!
//! A credential is never a `String` at a port boundary: the port types carry
//! [`Secret`], whose [`Debug`](std::fmt::Debug) and [`Display`] print the
//! redacted form only. The one place that reads the value is the adapter that
//! has to send it ([`Secret::expose`], "for the upload port only"); a log line,
//! a debug print, a fixture or a test's failure output can therefore never
//! echo a key by accident.

use std::fmt;

use crate::error::PortError;

/// What [`Secret`]'s `Debug` and `Display` print instead of the value.
pub const REDACTED: &str = "••••";

/// The keystore reference of one destination's sync credential (D-V4-12):
/// `statsbiker.sync.<destination>`. The one place that spells the reference —
/// the credential record of `sb-app` and the cluster engine's key release after
/// a takeover (plan §10.6 point 2) both call it.
pub fn credential_reference(destination: &str) -> String {
    format!("statsbiker.sync.{destination}")
}

/// A credential value with a redacted `Debug` and `Display`.
///
/// No `PartialEq`, no `Hash`, no serialiser: a secret is compared by the
/// adapter's own transport, never by the hexagon, and it never reaches a wire
/// type or a store document.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    /// Wrap a credential value. The value is moved in and only readable
    /// through [`Secret::expose`].
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The raw credential value — the single reader, for the adapter that
    /// sends it (the upload port; the keystore adapter in BE-59).
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for Secret {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for Secret {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({REDACTED})")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

/// Whether an OS keystore can be used on this build/target (BE-59, Q41 = a,
/// SYNC-09): `Unavailable` means the key is not saved at all — there is no
/// plain-text fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeystoreAvailability {
    /// A keystore answers on this build/target.
    Available,
    /// No keystore is usable here (a build without one, the `sim` build, or
    /// a machine with no Secret Service session).
    Unavailable,
}

/// The keystore port (BE-59, SYNC-09, Q41 = a, NFR-20): the credential value
/// lives in the OS keystore under a reference; the local store keeps only the
/// reference and the last four characters (BE-61).
///
/// Implemented by the keystore adapter (`sb-adapter-secret`), the testkit's
/// `InMemorySecrets` and the adapter's `NoKeystore` build. Every method is
/// synchronous (ADR-0005) and an unavailable keystore answers the permanent
/// [`PortError::SecretUnavailable`].
pub trait SecretPort {
    /// Whether a keystore is usable here.
    fn availability(&self) -> KeystoreAvailability;

    /// Store `secret` under `reference`, replacing any stored value.
    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError>;

    /// Read the secret stored under `reference` (`None` when nothing is stored).
    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError>;

    /// Delete the secret stored under `reference`; deleting an unknown
    /// reference is a no-op.
    fn delete(&mut self, reference: &str) -> Result<(), PortError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_prints_redacted_in_debug_and_display_and_exposes_only_through_expose() {
        let dummy = "test-key-not-real";
        let secret = Secret::new(dummy);
        assert_eq!(secret.expose(), dummy);

        let debug = format!("{secret:?}");
        let display = secret.to_string();
        assert_eq!(debug, format!("Secret({REDACTED})"));
        assert_eq!(display, REDACTED);
        for text in [&debug, &display] {
            assert!(
                !text.contains(dummy),
                "the key must never be printed: {text}"
            );
        }
    }

    #[test]
    fn conversions_and_an_empty_secret_keep_the_redaction() {
        let from_string = Secret::from(String::from("test-key-not-real"));
        assert_eq!(from_string.expose(), "test-key-not-real");
        let from_str = Secret::from("test-key-not-real");
        assert_eq!(from_str.expose(), "test-key-not-real");

        let empty = Secret::new("");
        assert_eq!(empty.expose(), "");
        assert_eq!(format!("{empty:?}"), format!("Secret({REDACTED})"));
        assert_eq!(format!("{empty}"), REDACTED);
    }
}
