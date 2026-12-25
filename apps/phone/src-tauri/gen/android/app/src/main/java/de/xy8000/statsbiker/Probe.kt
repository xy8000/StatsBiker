package de.xy8000.statsbiker

import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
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
     * answer (or the wait times out). Answers whether the dialog was raised.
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
        try {
            latch.await(DIALOG_TIMEOUT_SECONDS, TimeUnit.SECONDS)
        } catch (error: InterruptedException) {
            latch.countDown()
        }
        pending = null
        return true
    }

    /**
     * Start the OS settings screen for one row word: `batteryExemption` →
     * the battery-optimisation list, `notifications` → the app's notification
     * settings (API 26+), every other row → this app's OS settings page.
     * Answers whether a settings screen was started.
     */
    @JvmStatic
    fun openSettings(row: String): Boolean {
        val act = activity ?: return false
        if (row == "batteryExemption") {
            prefs(act).edit().putBoolean(ASKED_BATTERY, true).apply()
        }
        val intent = when {
            row == "batteryExemption" ->
                Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
            row == "notifications" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O ->
                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, act.packageName)
            else -> Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.fromParts("package", act.packageName, null),
            )
        }
        act.runOnUiThread {
            try {
                act.startActivity(intent)
            } catch (error: RuntimeException) {
                // No settings screen for this row on this device: the state
                // read stays what it was.
            }
        }
        return true
    }

    private fun prefs(context: Context): SharedPreferences =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** Hands the running activity to the Rust probe (BE-94). */
    private external fun nativeAttach(activity: Activity)
}
