package de.xy8000.statsbiker

import android.app.Activity
import android.app.ActivityManager
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import android.view.WindowManager
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The Android side of the host probe (BE-94, PLT-21, PLT-12, §8.11).
 *
 * The Rust probe in `crates/sb-adapter-android` calls this object over JNI
 * and owns the mapping — which PLT-21 row is backed by which OS permission at
 * which API level, the three state words (`granted`, `denied`, `notAsked`)
 * and whether asking a row raises a dialog. This object only does what needs
 * the Android runtime: the permission and special-access states, one
 * `requestPermissions` dialog through the running activity, and the OS
 * settings screen of a row.
 *
 * Android itself answers only granted or not granted; an ask is kept on
 * record (and `shouldShowRequestPermissionRationale` consulted), so a row the
 * athlete was never asked for stays `notAsked` instead of reading `denied`.
 */
object Probe {
    /** The request code of the one permission dialog this probe raises. */
    private const val REQUEST_CODE = 9451
    private const val PREFS = "sb_probe"
    private const val ASKED_PERMISSION = "asked:"
    private const val ASKED_BATTERY = "asked:batteryExemption"

    /** How long the dialog may stay open before the bridge stops waiting. */
    private const val DIALOG_TIMEOUT_SECONDS = 180L

    /** How long the JNI thread waits for `startActivity`'s answer on the main looper. */
    private const val SETTINGS_TIMEOUT_SECONDS = 10L

    /** The logcat tag of the probe: `adb logcat -s StatsBikerProbe` shows every refusal. */
    private const val LOG_TAG = "StatsBikerProbe"

    @Volatile
    private var activity: Activity? = null

    @Volatile
    private var pending: CountDownLatch? = null

    /** Called from `MainActivity.onCreate`: hands the running activity to the probe. */
    @JvmStatic
    fun attach(activity: Activity) {
        this.activity = activity
        nativeAttach(activity)
    }

    /** Called from `MainActivity.onDestroy`. */
    @JvmStatic
    fun detach(activity: Activity) {
        if (this.activity === activity) {
            this.activity = null
        }
    }

    /**
     * Called from `MainActivity.onRequestPermissionsResult`: the dialog's
     * answer arrived, the waiting `requestPermissions` call reads the state
     * back.
     */
    @JvmStatic
    fun onRequestPermissionsResult(requestCode: Int) {
        if (requestCode == REQUEST_CODE) {
            pending?.countDown()
        }
    }

    /** `Build.VERSION.SDK_INT`. */
    @JvmStatic
    fun apiLevel(): Int = Build.VERSION.SDK_INT

    /** The Android release and API level, `"<RELEASE> (API <n>)"` (issue 756). */
    @JvmStatic
    fun osRelease(): String = "${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})"

    /** `Build.MODEL` — the device model (issue 756). */
    @JvmStatic
    fun deviceModel(): String = Build.MODEL ?: ""

    /**
     * The running activity, for the recording foreground service bridge
     * (BE-100): `RideRecordingService` starts/stops the service from the
     * visible activity's context.
     */
    internal fun currentActivity(): Activity? = activity

    /**
     * `NotificationManagerCompat.areNotificationsEnabled()` (BE-100, §8.11):
     * the state the probe reports as the `notifications` capability — the
     * `POST_NOTIFICATIONS` runtime permission on API 33+ and the app's own
     * notification toggle on every API level.
     */
    @JvmStatic
    fun notificationsEnabled(): Boolean {
        val act = activity ?: return false
        return NotificationManagerCompat.from(act).areNotificationsEnabled()
    }

    /**
     * `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON` on the running
     * activity's window (BE-101, PLT-22, D-APK-12 (4)): the workout screen
     * holds the display awake while it is visible. The flag may only be set
     * in an activity, never in a service, holds "as long as this window is
     * visible to the user", and the system lets the screen turn off normally
     * once the app is in the background — so the shell clears nothing on
     * background. Returns whether the flag request was posted; a refused flag
     * is swallowed (the ride never depends on the screen flag).
     */
    @JvmStatic
    fun setScreenAwake(awake: Boolean): Boolean {
        val act = activity ?: return false
        act.runOnUiThread {
            try {
                if (awake) {
                    act.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                } else {
                    act.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                }
            } catch (error: RuntimeException) {
                // The ride never depends on the screen flag.
            }
        }
        return true
    }

    /**
     * Leave the app from the root route (issue 437): the Android system back
     * on `home` has no route edge to walk, so the shell asks the platform to
     * leave. Finishes the running activity on the main thread — Android's own
     * root back — and returns whether the request was posted; no activity
     * means false. The system back press itself arrives in the shell as
     * Tauri's `back-button` event (`AppPlugin.kt` triggers it while a JS
     * listener exists), which is why the decision stays in `ui/src/app.ts`.
     */
    @JvmStatic
    fun leaveApp(): Boolean {
        val act = activity ?: return false
        act.runOnUiThread { act.finish() }
        return true
    }

    /** The OS state of one Android permission: `granted`, `denied`, `notAsked`. */
    @JvmStatic
    fun permissionState(permission: String): String {
        val act = activity ?: return "denied"
        if (ContextCompat.checkSelfPermission(act, permission) == PackageManager.PERMISSION_GRANTED) {
            return "granted"
        }
        val asked = prefs(act).getBoolean(ASKED_PERMISSION + permission, false) ||
            ActivityCompat.shouldShowRequestPermissionRationale(act, permission)
        return if (asked) "denied" else "notAsked"
    }

    /** `PowerManager.isIgnoringBatteryOptimizations` — the `batteryExemption` row. */
    @JvmStatic
    fun batteryExemption(): String {
        val act = activity ?: return "denied"
        val power = act.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return "denied"
        if (power.isIgnoringBatteryOptimizations(act.packageName)) {
            return "granted"
        }
        return if (prefs(act).getBoolean(ASKED_BATTERY, false)) "denied" else "notAsked"
    }

    /** `ActivityManager.isBackgroundRestricted` (API 28+) — the `backgroundActivity` row. */
    @JvmStatic
    fun backgroundActivity(): String {
        val act = activity ?: return "denied"
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) {
            return "notAsked"
        }
        val manager = act.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
            ?: return "denied"
        return if (manager.isBackgroundRestricted) "denied" else "granted"
    }

    /**
     * Raise `Activity.requestPermissions` for one permission group on the
     * running activity and wait until `onRequestPermissionsResult` reports the
     * answer (or the wait times out). Answers whether the dialog answered
     * before the wait timed out (`false`: no running activity to ask from, or
     * no answer within `DIALOG_TIMEOUT_SECONDS`).
     */
    @JvmStatic
    fun requestPermissions(permissions: Array<String>): Boolean {
        val act = activity ?: return false
        val latch = CountDownLatch(1)
        pending = latch
        val editor = prefs(act).edit()
        for (permission in permissions) {
            editor.putBoolean(ASKED_PERMISSION + permission, true)
        }
        editor.apply()
        act.runOnUiThread {
            try {
                ActivityCompat.requestPermissions(act, permissions, REQUEST_CODE)
            } catch (error: RuntimeException) {
                latch.countDown()
            }
        }
        val answered = try {
            latch.await(DIALOG_TIMEOUT_SECONDS, TimeUnit.SECONDS)
        } catch (error: InterruptedException) {
            latch.countDown()
            false
        }
        pending = null
        return answered
    }

    /**
     * Start the OS settings screen for one row word: `batteryExemption` →
     * the battery-optimisation list, `notifications` → the app's notification
     * settings (API 26+), every other row → this app's OS settings page. When
     * the row's own screen is refused (`ActivityNotFoundException`, an OEM
     * without the settings action) the app-info screen is the fallback.
     *
     * Answers `""` when a settings screen was started, otherwise the reason the
     * system refused it (`<exception class>: <message>`, or no running
     * activity) — the Rust probe turns that into the athlete-visible error
     * line (#434). `startActivity` runs on the main looper and its answer is
     * awaited with a `CountDownLatch` (the shape `requestPermissions` already
     * uses): from a JNI-attached thread `runOnUiThread` posts asynchronously, so
     * a posted call can never say whether the screen opened. `startActivity`
     * needs no package visibility (Android docs); every attempt and every
     * refusal is one line on logcat (`adb logcat -s StatsBikerProbe`).
     */
    @JvmStatic
    fun openSettings(row: String): String {
        val act = activity ?: return "there is no running activity"
        if (row == "batteryExemption") {
            prefs(act).edit().putBoolean(ASKED_BATTERY, true).apply()
        }
        val latch = CountDownLatch(1)
        var failure: String? = null
        act.runOnUiThread {
            try {
                failure = startSettingsScreen(act, row)
            } catch (error: RuntimeException) {
                failure = "${error.javaClass.name}: ${error.message}"
                Log.w(LOG_TAG, "openSettings($row) failed: $failure")
            } finally {
                latch.countDown()
            }
        }
        val answered = try {
            latch.await(SETTINGS_TIMEOUT_SECONDS, TimeUnit.SECONDS)
        } catch (error: InterruptedException) {
            Thread.currentThread().interrupt()
            latch.countDown()
            false
        }
        if (!answered) {
            val reason = "the main thread did not answer within $SETTINGS_TIMEOUT_SECONDS s"
            Log.w(LOG_TAG, "openSettings($row) failed: $reason")
            return reason
        }
        return failure ?: ""
    }

    /**
     * The settings screens to try for one row, in order: the row's own screen
     * and then this app's OS settings page (the fallback when the row's action
     * is not resolvable). `""` in [openSettings] means the first one started.
     */
    private fun startSettingsScreen(act: Activity, row: String): String {
        var lastFailure = "no settings intent for row $row"
        for (intent in settingsIntents(act, row)) {
            Log.w(LOG_TAG, "openSettings($row) -> ${intent.action} (${act.packageName})")
            try {
                act.startActivity(intent)
                return ""
            } catch (error: ActivityNotFoundException) {
                lastFailure = "${error.javaClass.name}: ${error.message}"
                Log.w(LOG_TAG, "openSettings($row) failed: $lastFailure")
            } catch (error: SecurityException) {
                lastFailure = "${error.javaClass.name}: ${error.message}"
                Log.w(LOG_TAG, "openSettings($row) failed: $lastFailure")
            }
        }
        return lastFailure
    }

    /** The row's own settings screen first, the app-info screen as fallback. */
    private fun settingsIntents(act: Activity, row: String): List<Intent> {
        val appInfo = Intent(
            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.fromParts("package", act.packageName, null),
        )
        val primary = when {
            row == "batteryExemption" ->
                Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
            row == "notifications" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O ->
                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, act.packageName)
            else -> appInfo
        }
        return if (primary.action == appInfo.action) listOf(primary) else listOf(primary, appInfo)
    }

    private fun prefs(context: Context): SharedPreferences =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Hands the running activity to the Rust probe (BE-94). */
    private external fun nativeAttach(activity: Activity)
}
