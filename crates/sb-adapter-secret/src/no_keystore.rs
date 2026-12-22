//! The adapter for a build without an OS keystore (BE-59, Q41 = a, D-V4-5).
//!
//! [`NoKeystore`] reports `Unavailable` and refuses every call with the
//! permanent [`PortError::SecretUnavailable`]: with no plain-text fallback the
//! key is not saved and sync asks again. The laptop shell wires it for a build
//! without a keystore and the `sim` build unless a test wires the testkit's
//! double.

use sb_ports::{KeystoreAvailability, PortError, Secret, SecretPort};

/// A keystore that is not there: `Unavailable`, every call refused.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoKeystore;

impl NoKeystore {
    pub fn new() -> Self {
        Self
    }
}

impl SecretPort for NoKeystore {
    fn availability(&self) -> KeystoreAvailability {
        KeystoreAvailability::Unavailable
    }

    fn store(&mut self, _reference: &str, _secret: &Secret) -> Result<(), PortError> {
        Err(PortError::SecretUnavailable)
    }

    fn read(&self, _reference: &str) -> Result<Option<Secret>, PortError> {
        Err(PortError::SecretUnavailable)
    }

    fn delete(&mut self, _reference: &str) -> Result<(), PortError> {
        Err(PortError::SecretUnavailable)
    }
}
