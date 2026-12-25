//! The Android side of `btleplug`'s hybrid Rust/Java build (BE-95, D-APK-6,
//! Q54 = a): the JNI entry `Ble.kt` calls from `MainActivity.onCreate`, and
//! the `btleplug::platform::init` call it makes.
//!
//! `btleplug` reaches its Java classes (`com.nonpolynomial.btleplug.android.impl`
//! and the vendored `io.github.gedgygedgy.rust` jni-utils, both carried under
//! `apps/phone/src-tauri/gen/android/app/src/main/java`) by class name through
//! the current thread's context class loader. Its README: call
//! `btleplug::platform::init` from a thread whose context class loader sees the
//! application's classes — a thread that entered native code from Java does.
//! Kotlin calls `Ble.init()` on the main thread inside `MainActivity.onCreate`
//! and hands this entry an `Env`; no Rust code calls it directly.
//!
//! Compiled only for the Android target in the `ble` build
//! (`cfg(all(target_os = "android", feature = "ble"))` in `lib.rs`).

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::JObject;
use jni::sys::jboolean;

/// `Ble.nativeInit()` (BE-95): called from Kotlin on the Android main thread
/// inside `MainActivity.onCreate`. Returns whether `btleplug`'s Java part is
/// initialised (the `sim` build links no symbol at all — `Ble.init` answers
/// `false` there).
///
/// This is the one place the crate touches `unsafe`: an exported JNI symbol
/// needs `no_mangle` (the JVM resolves the name) and the crate denies unsafe
/// code everywhere else (`#![deny(unsafe_code)]`), like `sb-adapter-android`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_xy8000_statsbiker_Ble_nativeInit<'caller>(
    mut unowned_env: EnvUnowned<'caller>,
    _this: JObject<'caller>,
) -> jboolean {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jboolean> {
            // The documented Android entry: it seeds the JavaVM singleton,
            // resolves and registers the Java classes through the thread's
            // context class loader and builds the global adapter. A second
            // call is a no-op (btleplug's own `OnceLock`).
            match btleplug::platform::init(env) {
                Ok(()) => Ok(true),
                Err(_) => Ok(false),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Keeps the exported JNI symbol linked into the app's `cdylib`: the JVM
/// resolves it by symbol name, so no Rust code references it and the linker
/// would drop the object otherwise. `sb-shell-core::wire` calls this once on
/// Android in the `ble` build; it initialises nothing itself and is never
/// called on the host.
pub fn bind_jni() {
    let entry: extern "system" fn(EnvUnowned<'_>, JObject<'_>) -> jboolean =
        Java_de_xy8000_statsbiker_Ble_nativeInit;
    std::hint::black_box(entry as *const ());
}
