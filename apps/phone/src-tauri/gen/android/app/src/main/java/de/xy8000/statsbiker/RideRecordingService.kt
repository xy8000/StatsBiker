package de.xy8000.statsbiker

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * The recording foreground service (BE-100, PLT-22, D-APK-12 (1), (2), (3),
 * (5), (6)).
 *
 * `sb-shell-core` starts it through the static methods of the companion object
 * (JNI from `sb-adapter-android::AndroidRecording`, the bridge choice of
 * BE-100) when a ride starts (`go`, `start_free_ride`,
 * `resume_unfinished_ride`), updates its ride state when the ride pauses or
 * resumes, and stops it when the ride ends (`finish_ride`, `start_fresh`). A
 * paused ride keeps the service running and the notification says paused.
 *
 * `onStartCommand` refuses to promote the service unless the `connectedDevice`
 * runtime prerequisite holds — at least one of `BLUETOOTH_CONNECT` /
 * `BLUETOOTH_SCAN` granted on API 31+, the legacy install-time `BLUETOOTH`
 * permission below (API 34+ throws `SecurityException` otherwise) — creates
 * the low-importance notification channel (API 26+) and promotes itself with
 * `FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE` on API 30+ (0 below), posts the
 * persistent ride-state notification, acquires the `"StatsBiker::ride"`
 * `PARTIAL_WAKE_LOCK` and returns `START_NOT_STICKY`: a system-killed service
 * is not recreated without a live session; the unfinished ride is reopened by
 * the app's own startup recovery (BE-27/BE-103).
 *
 * `POST_NOTIFICATIONS` is not required to start the service: the ride still
 * records when notifications are denied — the notification then appears only
 * in the Task Manager (`Active apps`), not in the drawer (§8.11).
 */
class RideRecordingService : Service() {
    companion object {
        /** The notification channel (API 26+, importance LOW). */
        const val CHANNEL_ID = "ride_recording"

        /** The persistent notification id — never 0 (`startForeground` refuses 0). */
        const val NOTIFICATION_ID = 4201

        const val ACTION_START = "de.xy8000.statsbiker.action.START_RECORDING"
        const val ACTION_STATE = "de.xy8000.statsbiker.action.RIDE_STATE"
        const val EXTRA_PAUSED = "paused"

        /** The partial wake-lock tag (D-APK-12 (3)). */
        const val WAKE_LOCK_TAG = "StatsBiker::ride"

        private const val CHANNEL_NAME = "Ride recording"
        private const val CHANNEL_DESCRIPTION =
            "A ride is running with the screen off; a trainer drop is reported"

        /** The §8.11 sentence the notification carries while the ride runs. */
        private const val RIDE_SENTENCE =
            "A ride is running; a trainer drop is reported with the screen off"

        /**
         * Whether the recording foreground service can promote on this phone
         * (BE-100, D-APK-12 (2)): API 26+ (`startForegroundService` and the
         * notification channel exist) and the `connectedDevice` runtime
         * prerequisite — at least one of `BLUETOOTH_CONNECT` / `BLUETOOTH_SCAN`
         * granted on API 31+, the legacy `BLUETOOTH` permission below.
         */
        fun canPromote(context: Context): Boolean {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
                return false
            }
            return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                granted(context, Manifest.permission.BLUETOOTH_CONNECT) ||
                    granted(context, Manifest.permission.BLUETOOTH_SCAN)
            } else {
                granted(context, Manifest.permission.BLUETOOTH)
            }
        }

        private fun granted(context: Context, permission: String): Boolean =
            ContextCompat.checkSelfPermission(context, permission) ==
                PackageManager.PERMISSION_GRANTED

        /** A ride started: promote the service in the recording state. */
        @JvmStatic
        fun startRecording(): Boolean {
            val activity = Probe.currentActivity() ?: return false
            if (!canPromote(activity)) {
                return false
            }
            val intent = Intent(activity, RideRecordingService::class.java)
                .setAction(ACTION_START)
                .putExtra(EXTRA_PAUSED, false)
            return try {
                ContextCompat.startForegroundService(activity, intent)
                true
            } catch (error: RuntimeException) {
                false
            }
        }

        /** The ride paused or resumed: the service stays and the notification follows. */
        @JvmStatic
        fun setRecordingState(paused: Boolean): Boolean {
            val activity = Probe.currentActivity() ?: return false
            val intent = Intent(activity, RideRecordingService::class.java)
                .setAction(ACTION_STATE)
                .putExtra(EXTRA_PAUSED, paused)
            return try {
                ContextCompat.startForegroundService(activity, intent)
                true
            } catch (error: RuntimeException) {
                false
            }
        }

        /** The ride ended: stop the service, remove the notification and release the lock. */
        @JvmStatic
        fun stopRecording(): Boolean {
            val activity = Probe.currentActivity() ?: return false
            return try {
                activity.stopService(Intent(activity, RideRecordingService::class.java))
                true
            } catch (error: RuntimeException) {
                false
            }
        }
    }

    /** True while the ride is paused: the notification says paused, the service keeps running. */
    private var paused: Boolean = false

    /** The one partial wake lock held while the ride records, released on stop. */
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action
        if (action != ACTION_START && action != ACTION_STATE) {
            // No explicit ride start/state — a null intent can only be a
            // system restart, which START_NOT_STICKY must never turn into a
            // phantom notification or an empty ride (D-APK-12 (6)).
            shutdown()
            return Service.START_NOT_STICKY
        }
        if (!canPromote(this)) {
            // Refuse to promote: API 34+ would throw SecurityException.
            shutdown()
            return Service.START_NOT_STICKY
        }
        ensureChannel()
        if (intent.hasExtra(EXTRA_PAUSED)) {
            paused = intent.getBooleanExtra(EXTRA_PAUSED, paused)
        }
        acquireWakeLock()
        val notification = buildNotification()
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
        } else {
            0
        }
        return try {
            ServiceCompat.startForeground(this, NOTIFICATION_ID, notification, type)
            Service.START_NOT_STICKY
        } catch (error: SecurityException) {
            shutdown()
            Service.START_NOT_STICKY
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        stopForeground(Service.STOP_FOREGROUND_REMOVE)
        releaseWakeLock()
        super.onDestroy()
    }

    /** Create the low-importance notification channel (API 26+). */
    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            ?: return
        if (manager.getNotificationChannel(CHANNEL_ID) != null) {
            return
        }
        val channel = NotificationChannel(CHANNEL_ID, CHANNEL_NAME, NotificationManager.IMPORTANCE_LOW)
        channel.description = CHANNEL_DESCRIPTION
        manager.createNotificationChannel(channel)
    }

    /** The persistent notification: ride state (recording / paused) + the §8.11 sentence. */
    private fun buildNotification(): Notification {
        val state = if (paused) "Ride paused" else "Recording ride"
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(state)
            .setContentText(RIDE_SENTENCE)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()
    }

    /**
     * Hold `PARTIAL_WAKE_LOCK` while the ride records (D-APK-12 (3)): a
     * foreground service does not keep the CPU awake when the screen turns
     * off, and the ride's at-least-once-per-second commits need it.
     */
    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) {
            return
        }
        val power = getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return
        val lock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, WAKE_LOCK_TAG)
        lock.setReferenceCounted(false)
        lock.acquire()
        wakeLock = lock
    }

    private fun releaseWakeLock() {
        val lock = wakeLock
        wakeLock = null
        if (lock != null && lock.isHeld) {
            lock.release()
        }
    }

    /** Release the lock, remove the notification and stop the service. */
    private fun shutdown() {
        releaseWakeLock()
        stopForeground(Service.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }
}
