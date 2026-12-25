package de.xy8000.statsbiker

/**
 * The Android side of btleplug's platform init (BE-95, D-APK-6, Q54 = a).
 *
 * btleplug's Android backend is a hybrid Rust/Java build: the Rust adapter
 * looks up `com.nonpolynomial.btleplug.android.impl.*` and the vendored
 * `io.github.gedgygedgy.rust.*` jni-utils classes through the current thread's
 * context class loader. The crate's README: call `btleplug::platform::init`
 * on a thread whose context class loader sees the application's classes —
 * a thread that entered native code from Java already does.
 *
 * `MainActivity.onCreate` calls [init] on the activity's main thread; the
 * Rust side is the exported `Java_de_xy8000_statsbiker_Ble_nativeInit` in
 * `crates/sb-adapter-ble/src/android.rs`, which calls
 * `btleplug::platform::init(&mut Env)`. It must run before the first radio
 * call; btleplug treats a second call as a no-op (activity recreation).
 *
 * The `sim` APK is built without the radio feature and links no btleplug: the
 * init symbol is absent there, so the call answers `false` instead of
 * failing the activity.
 */
object Ble {
    /** Initialise btleplug's Java part. Runs on the calling (Java) thread. */
    @JvmStatic
    fun init(): Boolean {
        // Make sure the class loader that resolves btleplug's Java classes is
        // the application's, even if the activity runs on a thread whose
        // context class loader was changed (btleplug README, BE-95).
        Thread.currentThread().contextClassLoader = javaClass.classLoader
        return try {
            nativeInit()
        } catch (error: UnsatisfiedLinkError) {
            // The `sim` build has no radio and links no btleplug JNI entry.
            false
        }
    }

    /** `crates/sb-adapter-ble/src/android.rs`: `btleplug::platform::init`. */
    private external fun nativeInit(): Boolean
}
