//! Secret adapter (CAP-06, SYNC-09, Q41 = a, D-V4-5): the OS keystore behind
//! [`sb_ports::SecretPort`], plus the `NoKeystore` adapter a build without a
//! keystore wires instead (and the `sim` build unless a test wires the
//! testkit double).
//!
//! This is the one crate that may name `keyring` (`scripts/arch-rules.py`
//! R5): `KeyringSecrets` stores the credential under the service name
//! `statsbiker` and the reference the store hands it (`statsbiker.sync.<
//! destination>`, D-V4-12) — on Linux through the D-Bus Secret Service, on
//! macOS the Keychain, on Windows the Credential Manager (`keyring` 4.2's
//! `v1` feature set, D-V4-5).
//!
//! **No plain-text fallback** (Q41 = a): an unavailable keystore refuses a
//! store with the permanent [`sb_ports::PortError::SecretUnavailable`], the
//! key is not saved anywhere else, and sync asks again. The crate never
//! forwards a `keyring` error value into a `PortError` — a keystore error can
//! carry the stored bytes — and never logs a secret.

#![forbid(unsafe_code)]

pub mod keyring_secrets;
pub mod no_keystore;

pub use keyring_secrets::{KeyringSecrets, SERVICE_NAME};
pub use no_keystore::NoKeystore;
