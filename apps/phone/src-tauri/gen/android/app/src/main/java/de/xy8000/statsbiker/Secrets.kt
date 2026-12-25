package de.xy8000.statsbiker

import android.content.Context

/**
 * The Android side of the credential store (BE-96, Q57 = b, D-APK-7, SYNC-09 on
 * the phone).
 *
 * `android-native-keyring-store` encrypts the sync credential with a key in the
 * Android Keystore and keeps the ciphertext in the app's SharedPreferences. The
 * store opens from an owned `AndroidContext` (`Store::new_with_context`) rather
 * than from `ndk-context`: the pinned Tauri (`tauri 2.11.6` / `wry 0.55.1` /
 * `tao 0.35.3`) initialises no `ndk-context` — the same finding BE-94 recorded
 * for the host probe.
 *
 * `MainActivity.onCreate` hands the application context over once; the Rust
 * side (`crates/sb-adapter-secret/src/android_secrets.rs`, the exported
 * `Java_de_xy8000_statsbiker_Secrets_nativeInit`) retains it in a global
 * reference and opens the store lazily on first use. Nothing is stored here and
 * no key ever passes through Kotlin.
 */
object Secrets {
    /** Called from `MainActivity.onCreate` with the running context. */
    @JvmStatic
    fun init(context: Context) {
        // The application context: the store keeps it for the process's life
        // and an activity is recreated on a configuration change.
        nativeInit(context.applicationContext)
    }

    /** `crates/sb-adapter-secret`: remembers the context; nothing is stored yet. */
    private external fun nativeInit(context: Context)
}
