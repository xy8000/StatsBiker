package de.xy8000.statsbiker

import android.app.Application

/**
 * The earliest user code of the Android app (PLT-25, DSN-09 Error reports).
 *
 * Declared as `android:name=".SbApplication"` in `AndroidManifest.xml` so it
 * runs before `MainActivity` — and before the generated `Rust` object loads
 * `libsb_shell_phone_lib.so` (an `UnsatisfiedLinkError` there is only a
 * logcat crash without this). `onCreate` appends the launch breadcrumb and
 * installs the default uncaught-exception handler: the handler writes
 * `errors/android-<epoch>-<thread>.txt` and then delegates to the previous
 * handler, so the process still dies the way the system expects — the report
 * is written, never swallowed.
 */
class SbApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        ErrorFiles.launchBreadcrumb(this)
        installUncaughtHandler()
        // PLT-22, CLU-10 (issue #699): the live notification's static entry
        // points need the application context before any activity attaches.
        RideRecordingService.attach(applicationContext)
    }

    private fun installUncaughtHandler() {
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            ErrorFiles.androidCrashReport(this, thread, error)
            if (previous != null) {
                previous.uncaughtException(thread, error)
            } else {
                // Never swallow: with no previous handler the system default
                // is to kill the process. Mirror that instead of returning.
                android.os.Process.killProcess(android.os.Process.myPid())
                Runtime.getRuntime().exit(10)
            }
        }
    }
}
