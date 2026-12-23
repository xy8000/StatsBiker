//! The OS keystore behind [`SecretPort`] (`keyring` 4.2, `v1` feature set,
//! D-V4-5, Q41 = a).
//!
//! Every credential is one `keyring::Entry` under the service name
//! [`SERVICE_NAME`] and the reference the store hands in (D-V4-12:
//! `statsbiker.sync.<destination>`). The adapter is stateless: the entry is
//! built per call, and a missing entry reads `None` rather than an error.
//!
//! Errors are mapped at this edge to the port's vocabulary: no keystore (or
//! any failure the crate reports) is the permanent
//! [`PortError::SecretUnavailable`]. The crate's own error values are never
//! interpolated into the message — `keyring::Error` can carry the stored
//! bytes, and the credential must never reach a log, an audit row or a test's
//! failure output.

use sb_ports::{KeystoreAvailability, PortError, Secret, SecretPort};

/// The service name every StatsBiker entry lives under in the OS keystore.
pub const SERVICE_NAME: &str = "statsbiker";

/// The real keystore adapter: `keyring` 4.2 on the platform's own store
/// (Secret Service on Linux, Keychain on macOS, Credential Manager on
/// Windows; unsupported platforms report `Unavailable`).
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringSecrets;

impl KeyringSecrets {
    /// Build the adapter. The keystore itself is initialised lazily by
    /// `keyring` on the first call, so constructing this touches nothing.
    pub fn new() -> Self {
        Self
    }

    /// Build the one `keyring::Entry` for `reference`; an empty reference is a
    /// permanent store error and a keystore that cannot be initialised is
    /// `SecretUnavailable`.
    fn entry(reference: &str) -> Result<keyring::Entry, PortError> {
        if reference.trim().is_empty() {
            return Err(PortError::Store(
                "secret reference must not be empty".to_string(),
            ));
        }
        keyring::Entry::new(SERVICE_NAME, reference).map_err(|_| PortError::SecretUnavailable)
    }
}

/// Map `keyring`'s one-time store initialisation status to the port's
/// availability word (kept as a pure helper so both arms are unit-tested).
fn availability_for(status: &keyring::Result<()>) -> KeystoreAvailability {
    if status.is_ok() {
        KeystoreAvailability::Available
    } else {
        KeystoreAvailability::Unavailable
    }
}

impl SecretPort for KeyringSecrets {
    fn availability(&self) -> KeystoreAvailability {
        availability_for(keyring::Entry::store_status())
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        let entry = Self::entry(reference)?;
        entry
            .set_password(secret.expose())
            .map_err(|_| PortError::SecretUnavailable)
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        let entry = Self::entry(reference)?;
        match entry.get_password() {
            Ok(password) => Ok(Some(Secret::new(password))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(PortError::SecretUnavailable),
        }
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        let entry = Self::entry(reference)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(PortError::SecretUnavailable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn availability_follows_the_store_status() {
        assert_eq!(availability_for(&Ok(())), KeystoreAvailability::Available);
        assert_eq!(
            availability_for(&Err(keyring::Error::NoDefaultStore)),
            KeystoreAvailability::Unavailable
        );
    }

    #[test]
    fn an_empty_reference_is_a_permanent_store_error() {
        let error = match KeyringSecrets::entry("   ") {
            Ok(_) => panic!("an empty reference is refused"),
            Err(error) => error,
        };
        assert!(matches!(error, PortError::Store(_)), "got {error:?}");
        assert!(error.is_permanent());
    }
}
