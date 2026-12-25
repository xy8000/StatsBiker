//! Secret adapter (CAP-06, SYNC-09, Q41 = a, D-V4-5): the OS keystore behind
//! [`sb_ports::SecretPort`], the Android credential store (BE-96, Q57 = b,
//! D-APK-7) and the `NoKeystore` adapter a build without a keystore wires
//! instead (and the `sim` build unless a test wires the testkit double).
//!
//! This is the one crate that may name the keyring ecosystem
//! (`scripts/arch-rules.py` R3/R5): `KeyringSecrets` stores the credential
//! under the service name `statsbiker` and the reference the store hands it
//! (`statsbiker.sync.<destination>`, D-V4-12) — on Linux through the D-Bus
//! Secret Service, on macOS the Keychain, on Windows the Credential Manager
//! (`keyring` 4.2's `v1` feature set, D-V4-5). On Android, where `keyring`
//! 4.2's `v1` build carries no store, [`AndroidSecrets`] holds the same entry
//! in the keyring ecosystem's Android store (`keyring-core` 1 +
//! `android-native-keyring-store` 2.0.0: SharedPreferences ciphertext with the
//! key in the Android Keystore, Android 7/API 24+), selected by
//! `sb-shell-core::select_secrets()` on `cfg(target_os = "android")`.
//!
//! **No plain-text fallback** (Q41 = a): an unavailable keystore refuses a
//! store with the permanent [`sb_ports::PortError::SecretUnavailable`], the
//! key is not saved anywhere else, and sync asks again. Neither backend ever
//! forwards a store's own error value into a `PortError` — a keystore error
//! can carry the stored bytes — and neither logs a secret.

#![deny(unsafe_code)]

use sb_ports::PortError;

#[cfg(any(target_os = "android", test))]
pub mod android_secrets;
pub mod keyring_secrets;
pub mod no_keystore;

#[cfg(any(target_os = "android", test))]
pub use android_secrets::AndroidSecrets;
pub use keyring_secrets::{KeyringSecrets, SERVICE_NAME};
pub use no_keystore::NoKeystore;

/// Refuse an empty secret reference before any keystore is touched: a
/// permanent store error, not an unavailable keystore. Shared by both
/// backends so an empty reference is refused identically on every platform.
fn check_reference(reference: &str) -> Result<(), PortError> {
    if reference.trim().is_empty() {
        return Err(PortError::Store(
            "secret reference must not be empty".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_reference_is_checked_before_any_store() {
        for reference in ["", "   ", "\t\n"] {
            let error = check_reference(reference).expect_err("an empty reference is refused");
            assert!(matches!(error, PortError::Store(_)), "got {error:?}");
            assert!(error.is_permanent());
        }
        assert!(check_reference("statsbiker.sync.intervals").is_ok());
    }
}
