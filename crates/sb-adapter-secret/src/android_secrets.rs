//! The Android credential store behind [`SecretPort`] (BE-96, Q57 = b,
//! D-APK-7, SYNC-09 on the phone, Q41 = a).
//!
//! The phone keeps the Intervals.icu key in the keyring ecosystem's Android
//! store: `android-native-keyring-store` 2.0.0 over `keyring-core` 1 — the
//! credential is encrypted with a key in the Android Keystore and the
//! ciphertext sits in the app's SharedPreferences file. `keyring` 4.2's `v1`
//! build links the Apple, Windows and zbus stores only, which is why the
//! store crate is added here; `keyring` stays the laptop's adapter.
//!
//! **No plain-text fallback** (Q41 = a): with no store every call answers
//! `Unavailable` / the permanent [`PortError::SecretUnavailable`], and the key
//! is not saved anywhere else. Like the laptop's [`crate::KeyringSecrets`],
//! the adapter never forwards a store error value into a `PortError` —
//! `keyring_core`'s errors can carry the stored bytes — and never logs a
//! secret.
//!
//! The mapping from the store's answers to the port's vocabulary lives over
//! the private [`AndroidStore`] trait, so it is unit-tested on the host over a
//! fake store. The one production store ([`platform`], Android target only) is
//! a `keyring-core` entry of an `android-native-keyring-store` vault, opened
//! from the application context Kotlin hands over in `MainActivity.onCreate`
//! (`Secrets.init(applicationContext)`). The pinned Tauri (`tauri 2.11.6` /
//! `wry 0.55.1` / `tao 0.35.3`) initialises no `ndk-context`, so the vault is
//! opened with an owned `android_native_keyring_store::AndroidContext`
//! (`Store::new_with_context`) instead of `Store::new()` — the same finding
//! BE-94 recorded for the host probe. The real store is proven on the device
//! only (Q57 = b).

use std::sync::{Arc, OnceLock};

use sb_ports::{KeystoreAvailability, PortError, Secret, SecretPort};

use crate::check_reference;

/// The service name every StatsBiker entry lives under; the same name the
/// laptop's [`crate::KeyringSecrets`] uses, so one reference
/// (`statsbiker.sync.<destination>`, D-V4-12) means the same entry on every
/// platform.
pub const SERVICE_NAME: &str = crate::SERVICE_NAME;

/// One failure of the platform store, reduced to the two cases the port's
/// vocabulary distinguishes. Deliberately carries no payload: a store error
/// can carry the stored bytes, and the adapter never forwards one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoreFailure {
    /// The credential is not in the store.
    NoEntry,
    /// Any other failure — no store yet, an unavailable keystore, a platform
    /// error, an unreadable store file.
    Unavailable,
}

/// The platform credential operations [`AndroidSecrets`] maps onto
/// [`SecretPort`]. Private: the production implementation is the Android
/// target's `android-native-keyring-store` vault ([`platform`]), and a test's
/// fake store drives the same mapping on the host.
trait AndroidStore: Send + Sync {
    fn set_password(&self, reference: &str, password: &str) -> Result<(), StoreFailure>;
    fn get_password(&self, reference: &str) -> Result<String, StoreFailure>;
    fn delete_credential(&self, reference: &str) -> Result<(), StoreFailure>;
}

/// The Android Keystore-backed store behind [`SecretPort`] (BE-96, Q57 = b):
/// what `sb-shell-core::select_secrets()` returns on `cfg(target_os =
/// "android")`. Its contract is the laptop's: an empty reference is a
/// permanent store error, a missing entry reads `None` and a delete of
/// nothing is fine, and any store failure is the permanent
/// [`PortError::SecretUnavailable`].
///
/// The store opens lazily on first use and is kept for the life of the
/// process; until it opens (the activity has not handed its context over yet,
/// the Keystore rejected the key) every call answers `Unavailable` /
/// `SecretUnavailable`, and the open is retried on the next call.
pub struct AndroidSecrets {
    store: OnceLock<Arc<dyn AndroidStore>>,
}

impl std::fmt::Debug for AndroidSecrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AndroidSecrets")
    }
}

impl Default for AndroidSecrets {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidSecrets {
    /// Build the adapter; the store opens lazily, so constructing this
    /// touches no keystore.
    pub fn new() -> Self {
        Self {
            store: OnceLock::new(),
        }
    }

    /// The open store, opening it on first success. A failed open is not
    /// cached: the next call tries again.
    fn opened(&self) -> Option<Arc<dyn AndroidStore>> {
        if let Some(store) = self.store.get() {
            return Some(store.clone());
        }
        let store = platform_store()?;
        let _ = self.store.set(store.clone());
        Some(store)
    }

    /// The reference check, then the open store — the empty reference is
    /// refused first, even with no keystore, as `KeyringSecrets` does.
    fn entry(&self, reference: &str) -> Result<Arc<dyn AndroidStore>, PortError> {
        check_reference(reference)?;
        self.opened().ok_or(PortError::SecretUnavailable)
    }
}

impl SecretPort for AndroidSecrets {
    fn availability(&self) -> KeystoreAvailability {
        if self.opened().is_some() {
            KeystoreAvailability::Available
        } else {
            KeystoreAvailability::Unavailable
        }
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        let store = self.entry(reference)?;
        store
            .set_password(reference, secret.expose())
            .map_err(|_| PortError::SecretUnavailable)
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        let store = self.entry(reference)?;
        match store.get_password(reference) {
            Ok(password) => Ok(Some(Secret::new(password))),
            Err(StoreFailure::NoEntry) => Ok(None),
            Err(StoreFailure::Unavailable) => Err(PortError::SecretUnavailable),
        }
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        let store = self.entry(reference)?;
        match store.delete_credential(reference) {
            Ok(()) | Err(StoreFailure::NoEntry) => Ok(()),
            Err(StoreFailure::Unavailable) => Err(PortError::SecretUnavailable),
        }
    }
}

/// Keeps the `Secrets.nativeInit` JNI export linked into the app's `cdylib`
/// (Android target): the JVM resolves the symbol by name, so
/// `sb-shell-core::select_secrets()` calls this once on Android. It
/// initialises nothing itself and is never called on the host.
#[cfg(target_os = "android")]
pub fn bind_jni() {
    platform::bind_jni();
}

/// The platform store, opened from the application context Kotlin handed
/// over (Android target) — or never on a host build, where the module exists
/// for the mapping's unit tests and answers the unavailable contract.
#[cfg(not(target_os = "android"))]
fn platform_store() -> Option<Arc<dyn AndroidStore>> {
    None
}

#[cfg(target_os = "android")]
fn platform_store() -> Option<Arc<dyn AndroidStore>> {
    platform::open()
        .ok()
        .map(|store| Arc::new(store) as Arc<dyn AndroidStore>)
}

#[cfg(target_os = "android")]
mod platform {
    //! The one production store (Android target): the `keyring-core` entries
    //! of one `android-native-keyring-store` vault, and the JNI entry that
    //! receives the application context from `Secrets.kt` (`MainActivity`).

    use std::sync::{Arc, OnceLock};

    use android_native_keyring_store::by_store::store::StoreConfig;
    use android_native_keyring_store::{AndroidContext, Store};
    use keyring_core::Entry;

    use super::{AndroidStore, SERVICE_NAME, StoreFailure};

    /// The app context Kotlin hands over in `MainActivity.onCreate`
    /// (`Secrets.init(applicationContext)`), kept for the process's life:
    /// `AndroidContext` holds a global reference to the application context and
    /// its JavaVM, so later store calls work from any Rust thread.
    static CONTEXT: OnceLock<AndroidContext> = OnceLock::new();

    /// `Secrets.nativeInit(applicationContext)` — `Secrets.kt` calls this once
    /// from `MainActivity.onCreate`, on the Java thread, with the application
    /// context. The context is retained; nothing is stored yet.
    // `Secrets.init` catches nothing: the export is compiled into every Android
    // build (sb-adapter-secret is a non-optional dependency of the shell), and
    // `bind_jni` keeps it linked into the app's cdylib.
    // The one place this crate touches `unsafe`: an exported JNI symbol needs
    // `no_mangle` (the JVM resolves the name), and the crate denies unsafe
    // code everywhere else (`#![deny(unsafe_code)]`), like sb-adapter-android
    // and sb-adapter-ble.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_de_xy8000_statsbiker_Secrets_nativeInit<'local>(
        mut env: jni::JNIEnv<'local>,
        _this: jni::objects::JObject<'local>,
        context: jni::objects::JObject<'local>,
    ) {
        if CONTEXT.get().is_some() {
            return;
        }
        if let Ok(android_context) = AndroidContext::new(&mut env, &context) {
            let _ = CONTEXT.set(android_context);
        }
    }

    /// Keeps [`Java_de_xy8000_statsbiker_Secrets_nativeInit`] linked into the
    /// app's `cdylib`: no Rust code calls the export (the JVM does), so the
    /// linker would drop the object otherwise.
    pub(super) fn bind_jni() {
        let entry: extern "system" fn(
            jni::JNIEnv<'_>,
            jni::objects::JObject<'_>,
            jni::objects::JObject<'_>,
        ) = Java_de_xy8000_statsbiker_Secrets_nativeInit;
        std::hint::black_box(entry as *const ());
    }

    /// The one real store: `keyring-core` entries of the
    /// `android-native-keyring-store` vault opened from the application
    /// context. Not `Debug` (it holds the vault and that context).
    pub(super) struct KeystoreStore {
        store: Arc<keyring_core::CredentialStore>,
    }

    /// Open the vault from the retained application context, once per adapter.
    /// Fails until `Secrets.init` has handed the context over.
    pub(super) fn open() -> Result<KeystoreStore, ()> {
        let context = CONTEXT.get().ok_or(())?;
        let store =
            Store::new_with_context(context.clone(), StoreConfig::default()).map_err(|_| ())?;
        let store: Arc<keyring_core::CredentialStore> = store;
        Ok(KeystoreStore { store })
    }

    impl KeystoreStore {
        fn entry(&self, reference: &str) -> Result<Entry, StoreFailure> {
            Entry::new_in_store(&self.store, SERVICE_NAME, reference).map_err(map_error)
        }
    }

    impl AndroidStore for KeystoreStore {
        fn set_password(&self, reference: &str, password: &str) -> Result<(), StoreFailure> {
            self.entry(reference)?
                .set_password(password)
                .map_err(map_error)
        }

        fn get_password(&self, reference: &str) -> Result<String, StoreFailure> {
            self.entry(reference)?.get_password().map_err(map_error)
        }

        fn delete_credential(&self, reference: &str) -> Result<(), StoreFailure> {
            self.entry(reference)?
                .delete_credential()
                .map_err(map_error)
        }
    }

    /// Map a `keyring_core` error to the two cases the port distinguishes: a
    /// missing credential is `NoEntry`; everything else is `Unavailable`. The
    /// error's payload is dropped — it can hold stored bytes.
    fn map_error(error: keyring_core::Error) -> StoreFailure {
        match error {
            keyring_core::Error::NoEntry => StoreFailure::NoEntry,
            _ => StoreFailure::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use sb_ports::{PortError, Secret, SecretPort};
    use sb_testkit::secret_port_unavailable_contract;

    use super::*;

    const DUMMY_KEY: &str = "test-key-not-real";
    const REFERENCE: &str = "statsbiker.sync.intervals";

    /// A fake store for the host mapping tests: an in-memory map, or a store
    /// that fails every call (an unavailable keystore).
    #[derive(Default)]
    struct FakeStore {
        entries: Mutex<HashMap<String, String>>,
        fail: bool,
    }

    impl FakeStore {
        fn failing() -> Self {
            Self {
                entries: Mutex::new(HashMap::new()),
                fail: true,
            }
        }
    }

    impl AndroidStore for FakeStore {
        fn set_password(&self, reference: &str, password: &str) -> Result<(), StoreFailure> {
            if self.fail {
                return Err(StoreFailure::Unavailable);
            }
            self.entries
                .lock()
                .expect("fake store lock")
                .insert(reference.to_string(), password.to_string());
            Ok(())
        }

        fn get_password(&self, reference: &str) -> Result<String, StoreFailure> {
            if self.fail {
                return Err(StoreFailure::Unavailable);
            }
            self.entries
                .lock()
                .expect("fake store lock")
                .get(reference)
                .cloned()
                .ok_or(StoreFailure::NoEntry)
        }

        fn delete_credential(&self, reference: &str) -> Result<(), StoreFailure> {
            if self.fail {
                return Err(StoreFailure::Unavailable);
            }
            match self
                .entries
                .lock()
                .expect("fake store lock")
                .remove(reference)
            {
                Some(_) => Ok(()),
                None => Err(StoreFailure::NoEntry),
            }
        }
    }

    fn with_store<F: AndroidStore + 'static>(store: F) -> AndroidSecrets {
        let secrets = AndroidSecrets::new();
        assert!(secrets.store.set(Arc::new(store)).is_ok());
        secrets
    }

    #[test]
    fn names_the_statsbiker_service_and_prints_no_state() {
        assert_eq!(SERVICE_NAME, "statsbiker");
        assert_eq!(format!("{:?}", AndroidSecrets::new()), "AndroidSecrets");
    }

    #[test]
    fn without_a_store_it_passes_the_unavailable_contract() {
        // A host build has no platform store, and Android before
        // `Secrets.init` behaves the same way: the `NoKeystore` contract holds
        // verbatim.
        assert_eq!(
            AndroidSecrets::new().availability(),
            KeystoreAvailability::Unavailable
        );
        secret_port_unavailable_contract(|| Box::new(AndroidSecrets::new()));
    }

    #[test]
    fn an_empty_reference_is_a_permanent_store_error_even_without_a_store() {
        let mut secrets = AndroidSecrets::new();
        let error = secrets
            .store("  ", &Secret::new(DUMMY_KEY))
            .expect_err("an empty reference is refused");
        assert!(matches!(error, PortError::Store(_)), "got {error:?}");
        assert!(error.is_permanent());
        assert!(!error.to_string().contains(DUMMY_KEY));

        let error = secrets
            .read("")
            .expect_err("an empty reference is refused on read");
        assert!(matches!(error, PortError::Store(_)), "got {error:?}");
        assert!(error.is_permanent());

        let error = secrets
            .delete(" ")
            .expect_err("an empty reference is refused on delete");
        assert!(matches!(error, PortError::Store(_)), "got {error:?}");
        assert!(error.is_permanent());
    }

    #[test]
    fn a_store_with_a_keystore_round_trips_and_removes() {
        let mut secrets = with_store(FakeStore::default());
        assert_eq!(secrets.availability(), KeystoreAvailability::Available);

        // An unknown reference reads `None`, never an error.
        assert!(secrets.read(REFERENCE).expect("read").is_none());

        secrets
            .store(REFERENCE, &Secret::new(DUMMY_KEY))
            .expect("store");
        let read = secrets
            .read(REFERENCE)
            .expect("read")
            .expect("the stored key");
        assert_eq!(read.expose(), DUMMY_KEY);

        // Overwrite replaces the credential.
        secrets
            .store(REFERENCE, &Secret::new("second-test-key-not-real"))
            .expect("overwrite");
        assert_eq!(
            secrets
                .read(REFERENCE)
                .expect("read")
                .expect("key")
                .expose(),
            "second-test-key-not-real"
        );

        secrets.delete(REFERENCE).expect("delete");
        assert!(secrets.read(REFERENCE).expect("read").is_none());
        // Deleting a missing entry is no error, as on the laptop.
        secrets.delete(REFERENCE).expect("delete of nothing");
    }

    #[test]
    fn a_store_failure_is_secret_unavailable_and_carries_no_key() {
        let mut secrets = with_store(FakeStore::failing());

        let error = secrets
            .store(REFERENCE, &Secret::new(DUMMY_KEY))
            .expect_err("a failing store refuses");
        assert!(
            matches!(error, PortError::SecretUnavailable),
            "got {error:?}"
        );
        assert!(error.is_permanent());
        assert!(!format!("{error:?} {error}").contains(DUMMY_KEY));

        let error = secrets
            .read(REFERENCE)
            .expect_err("a failing store refuses");
        assert!(
            matches!(error, PortError::SecretUnavailable),
            "got {error:?}"
        );

        let error = secrets
            .delete(REFERENCE)
            .expect_err("a failing store refuses");
        assert!(
            matches!(error, PortError::SecretUnavailable),
            "got {error:?}"
        );
    }
}
