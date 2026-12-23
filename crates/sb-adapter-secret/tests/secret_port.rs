//! BE-59 acceptance tests for the secret adapter (SYNC-09, Q41 = a, D-V4-5).
//!
//! `NoKeystore` runs the shared unavailable contract from `sb-testkit`.
//! `KeyringSecrets` is only exercised on paths that do not touch a real OS
//! keystore: an empty reference is refused before any crate call, and on a
//! build without a keystore (the CI container) the adapter reports
//! `Unavailable` and refuses every call — guarded so a developer machine with
//! a live Secret Service never has a test write to their real keyring.

use sb_adapter_secret::{KeyringSecrets, NoKeystore, SERVICE_NAME};
use sb_ports::{KeystoreAvailability, PortError, Secret, SecretPort};
use sb_testkit::secret_port_unavailable_contract;

const DUMMY_KEY: &str = "test-key-not-real";

#[test]
fn no_keystore_passes_the_unavailable_contract() {
    secret_port_unavailable_contract(|| Box::new(NoKeystore::new()));
}

#[test]
fn keyring_secrets_names_the_statsbiker_service() {
    assert_eq!(SERVICE_NAME, "statsbiker");
    let port = KeyringSecrets::new();
    assert_eq!(format!("{port:?}"), "KeyringSecrets");
}

#[test]
fn keyring_secrets_refuses_an_empty_reference_before_touching_the_keystore() {
    let mut port = KeyringSecrets::new();
    let error = port
        .store("", &Secret::new(DUMMY_KEY))
        .expect_err("an empty reference is refused");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent());
    assert!(!error.to_string().contains(DUMMY_KEY));

    let error = port
        .read("")
        .expect_err("an empty reference is refused on read");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
    assert!(error.is_permanent());

    let error = port
        .delete(" ")
        .expect_err("an empty reference is refused on delete");
    assert!(matches!(error, PortError::Store(_)), "got {error:?}");
}

#[test]
fn keyring_secrets_reports_unavailable_when_no_keystore_is_initialised() {
    if KeyringSecrets::new().availability() == KeystoreAvailability::Available {
        // A machine with a live keystore: never write a test secret into it.
        return;
    }
    secret_port_unavailable_contract(|| Box::new(KeyringSecrets::new()));
}
