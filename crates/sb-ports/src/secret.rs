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

/// What [`Secret`]'s `Debug` and `Display` print instead of the value.
pub const REDACTED: &str = "••••";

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
