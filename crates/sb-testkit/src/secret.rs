//! The secret-store double and the shared `SecretPort` contract (BE-59,
//! SYNC-09, Q41 = a, NFR-20).
//!
//! [`secret_port_contract`] is the suite an available test double runs against
//! its own implementation (store → read returns the same secret, overwrite
//! replaces, delete removes, an unknown reference reads `None`).
//! [`secret_port_unavailable_contract`] is the suite every unavailable port
//! runs — the testkit double with its availability toggled off and the
//! adapter's `NoKeystore` — so "no plain-text fallback" is a tested property
//! rather than a comment.
//!
//! A double holds secrets in memory and prints only the references it holds;
//! it is a dev-dependency only and never reaches a product binary.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use sb_ports::{KeystoreAvailability, PortError, Secret, SecretPort};

/// In-memory `SecretPort` double: available by default, an availability
/// toggle, and a record of the references it holds (never their values).
///
/// Every clone shares the one keystore state, so a service that owns a clone
/// (the cluster service holds the keystore to release a displaced link record)
/// and the test that keeps a clone see the same entries and the same deletions.
#[derive(Clone)]
pub struct InMemorySecrets {
    state: Arc<Mutex<Keystore>>,
}

/// The shared state of one [`InMemorySecrets`].
struct Keystore {
    available: bool,
    entries: HashMap<String, Secret>,
    /// Every reference a `delete` was called for, in order — what the takeover
    /// test reads (`plan §10.6 point 2`).
    deleted: Vec<String>,
}

impl Default for InMemorySecrets {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemorySecrets {
    /// An available double with nothing stored.
    pub fn new() -> Self {
        Self::with_availability(true)
    }

    /// A double whose keystore reads `Unavailable`: every call refuses with
    /// `PortError::SecretUnavailable` (Q41 = a's no-keystore state).
    pub fn unavailable() -> Self {
        Self::with_availability(false)
    }

    fn with_availability(available: bool) -> Self {
        Self {
            state: Arc::new(Mutex::new(Keystore {
                available,
                entries: HashMap::new(),
                deleted: Vec::new(),
            })),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Keystore> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Flip the availability toggle mid-test (a keystore that disappears or
    /// comes back); stored entries are kept across the flip.
    pub fn set_available(&mut self, available: bool) {
        self.lock().available = available;
    }

    /// The references this double holds, sorted — the double records
    /// references only and never exposes a stored value.
    pub fn references(&self) -> Vec<String> {
        let mut references: Vec<String> = self.lock().entries.keys().cloned().collect();
        references.sort();
        references
    }

    /// Every reference a `delete` was called for, in order.
    pub fn deletions(&self) -> Vec<String> {
        self.lock().deleted.clone()
    }
}

impl fmt::Debug for InMemorySecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.lock();
        let mut references: Vec<&String> = state.entries.keys().collect();
        references.sort();
        f.debug_struct("InMemorySecrets")
            .field("available", &state.available)
            .field("references", &references)
            .finish()
    }
}

impl SecretPort for InMemorySecrets {
    fn availability(&self) -> KeystoreAvailability {
        if self.lock().available {
            KeystoreAvailability::Available
        } else {
            KeystoreAvailability::Unavailable
        }
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        let mut state = self.lock();
        if !state.available {
            return Err(PortError::SecretUnavailable);
        }
        state.entries.insert(reference.to_string(), secret.clone());
        Ok(())
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        let state = self.lock();
        if !state.available {
            return Err(PortError::SecretUnavailable);
        }
        Ok(state.entries.get(reference).cloned())
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        let mut state = self.lock();
        if !state.available {
            return Err(PortError::SecretUnavailable);
        }
        state.deleted.push(reference.to_string());
        state.entries.remove(reference);
        Ok(())
    }
}

/// The `SecretPort` contract for an available keystore (SYNC-09, BE-59).
///
/// `fresh` returns a new, available, empty port — for the testkit, a fresh
/// [`InMemorySecrets::new`]. The assertions compare `Secret::expose()` (the
/// one reader) instead of a `PartialEq` on `Secret`, which deliberately does
/// not exist.
pub fn secret_port_contract(mut fresh: impl FnMut() -> Box<dyn SecretPort>) {
    let reference = "statsbiker.sync.intervals";
    let other = "statsbiker.sync.other";
    let first = "test-key-not-real";
    let second = "test-key-rotated-not-real";

    // 1. A fresh port is available, empty, and an unknown reference is `None`.
    {
        let port = fresh();
        assert_eq!(port.availability(), KeystoreAvailability::Available);
        let read = port.read(reference).expect("read from a fresh port");
        assert!(read.is_none(), "an unknown reference reads None");
    }

    // 2. Store → read returns the same secret; overwrite replaces; references
    //    are independent.
    {
        let mut port = fresh();
        port.store(reference, &Secret::new(first))
            .expect("store a secret");
        let stored = port
            .read(reference)
            .expect("read the stored secret")
            .expect("the secret is there after store");
        assert_eq!(stored.expose(), first);

        port.store(reference, &Secret::new(second))
            .expect("overwrite the secret");
        let replaced = port
            .read(reference)
            .expect("read the replaced secret")
            .expect("the secret is there after overwrite");
        assert_eq!(replaced.expose(), second, "overwrite replaces the value");

        assert!(
            port.read(other)
                .expect("read the other reference")
                .is_none(),
            "storing one reference leaves another empty"
        );
        port.store(other, &Secret::new(first))
            .expect("store a second reference");
        assert_eq!(
            port.read(reference)
                .expect("read the first reference")
                .expect("the first secret is still there")
                .expose(),
            second
        );
        assert_eq!(
            port.read(other)
                .expect("read the second reference")
                .expect("the second secret is there")
                .expose(),
            first
        );
    }

    // 3. Delete removes the secret; deleting an unknown reference is a no-op.
    {
        let mut port = fresh();
        port.store(reference, &Secret::new(first))
            .expect("store a secret");
        port.delete(reference).expect("delete the secret");
        assert!(
            port.read(reference).expect("read after delete").is_none(),
            "delete removes the secret"
        );
        port.delete(reference)
            .expect("deleting an unknown reference is a no-op");
        port.delete("never.stored")
            .expect("deleting a reference that was never stored is a no-op");
    }

    // 4. A `Secret` never prints its value in `Debug` or `Display`, so a
    //    failure message quoting either cannot echo the key.
    {
        let secret = Secret::new(first);
        let debug = format!("{secret:?}");
        let display = secret.to_string();
        assert!(!debug.contains(first), "Debug must not print the value");
        assert!(!display.contains(first), "Display must not print the value");
    }
}

/// The `SecretPort` contract for an unavailable keystore (Q41 = a): the port
/// reports `Unavailable` and every call is the permanent
/// [`PortError::SecretUnavailable`], with no plain-text fallback and no key
/// in the error text.
///
/// `fresh` returns a new unavailable port — the adapter's `NoKeystore` or
/// [`InMemorySecrets::unavailable`].
pub fn secret_port_unavailable_contract(mut fresh: impl FnMut() -> Box<dyn SecretPort>) {
    let reference = "statsbiker.sync.intervals";
    let dummy = "test-key-not-real";

    let mut port = fresh();
    assert_eq!(port.availability(), KeystoreAvailability::Unavailable);

    let error = port
        .store(reference, &Secret::new(dummy))
        .expect_err("an unavailable keystore refuses a store");
    assert!(
        matches!(error, PortError::SecretUnavailable),
        "a store without a keystore is SecretUnavailable"
    );
    assert!(error.is_permanent(), "SecretUnavailable is permanent");
    assert!(!error.to_string().contains(dummy), "the key never leaks");

    let error = port
        .read(reference)
        .expect_err("an unavailable keystore refuses a read");
    assert!(matches!(error, PortError::SecretUnavailable));
    assert!(error.is_permanent());
    assert!(!error.to_string().contains(dummy));

    let error = port
        .delete(reference)
        .expect_err("an unavailable keystore refuses a delete");
    assert!(matches!(error, PortError::SecretUnavailable));
    assert!(error.is_permanent());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_secrets_pass_the_port_contract() {
        secret_port_contract(|| Box::new(InMemorySecrets::new()));
    }

    #[test]
    fn in_memory_secrets_unavailable_pass_the_unavailable_contract() {
        secret_port_unavailable_contract(|| Box::new(InMemorySecrets::unavailable()));
    }

    #[test]
    fn the_toggle_refuses_calls_and_keeps_entries_and_debug_names_references_only() {
        let reference = "statsbiker.sync.intervals";
        let dummy = "test-key-not-real";
        let mut port = InMemorySecrets::new();
        port.store(reference, &Secret::new(dummy))
            .expect("store while available");

        assert_eq!(port.references(), vec![reference.to_string()]);
        let debug = format!("{port:?}");
        assert!(debug.contains(reference), "Debug names the reference");
        assert!(!debug.contains(dummy), "Debug never prints the value");

        // Toggled off: every call refuses, the entry is kept for the return.
        port.set_available(false);
        assert_eq!(port.availability(), KeystoreAvailability::Unavailable);
        assert!(matches!(
            port.store("statsbiker.sync.other", &Secret::new(dummy)),
            Err(PortError::SecretUnavailable)
        ));
        assert!(matches!(
            port.read(reference),
            Err(PortError::SecretUnavailable)
        ));
        assert!(matches!(
            port.delete(reference),
            Err(PortError::SecretUnavailable)
        ));
        assert_eq!(port.references(), vec![reference.to_string()]);

        // Toggled back on: the kept secret is readable with the same value.
        port.set_available(true);
        let kept = port
            .read(reference)
            .expect("read after the keystore returns")
            .expect("the stored secret survived the toggle");
        assert_eq!(kept.expose(), dummy);
        port.delete(reference)
            .expect("delete after the keystore returns");
        assert!(port.references().is_empty());
    }
}
