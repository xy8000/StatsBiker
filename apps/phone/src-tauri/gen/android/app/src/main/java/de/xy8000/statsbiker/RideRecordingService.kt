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
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * The app's one background foreground service, with two roles (BE-100,
 * PLT-22, CLU-21, issue #694; D-APK-12 (1), (2), (3), (5), (6)).
 *
 * Role one is the ride: `sb-shell-core` holds it from ride start until the
 * ride ends (`go`, `start_free_ride`, `resume_unfinished_ride`, `pause`,
 * `resume`, `finish_ride`, `start_fresh`), with a paused ride keeping the
 * service running and the notification saying paused. Role two is the
 * cluster: while the phone has at least one paired cluster peer, an open
 * pairing-code window or a running cluster session, the `sb-cluster` lane
 * holds the same service so the cluster's links, discovery and store
 * replication keep running while the app is minimised or in the background;
 * with no paired peer, no pairing window and no session there is no service
 * and no notification.
 *
 * Both roles reach the companion's single JNI entry
 * `applyState(rideState, clusterActive)` (0 none / 1 recording / 2 paused and
 * the cluster hold). A state change while the service runs is delivered to
 * the live instance (never a background `startForegroundService`); a promotion
 * starts the service from the running activity only.
 *
 * `onStartCommand` refuses to promote the service unless the `connectedDevice`
 * runtime prerequisite holds — at least one of `BLUETOOTH_CONNECT` /
 * `BLUETOOTH_SCAN` granted on API 31+, the legacy install-time `BLUETOOTH`
 * permission below (API 34+ throws `SecurityException` otherwise) — creates
 * the two low-importance notification channels (API 26+), promotes itself
 * with `FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE` on API 30+ (0 below), posts
 * the one persistent notification (the `ride_recording` channel while the
 * ride role is active, else `cluster_sync`), acquires the
 * `"StatsBiker::background"` `PARTIAL_WAKE_LOCK` while any role is active and
 * returns `START_NOT_STICKY`: a system-killed service is not recreated; the
 * next launch's first pass holds it again if a paired peer exists, and the
 * unfinished ride is reopened by the app's own startup recovery (BE-27/BE-103).
 *
 * `POST_NOTIFICATIONS` is not required to start the service: both roles still
 * run when notifications are denied — the notification then appears only in
 * the Task Manager (`Active apps`), not in the drawer (§8.11).
 */
class RideRecordingService : Service() {
    companion object {
        /** The ride notification channel (API 26+, importance LOW). */
        const val RIDE_CHANNEL_ID = "ride_recording"

        /** The cluster notification channel (API 26+, importance LOW). */
        const val CLUSTER_CHANNEL_ID = "cluster_sync"

        /** The persistent notification id — never 0 (`startForeground` refuses 0). */
        const val NOTIFICATION_ID = 4201

        /** The ride role words of `applyState`. */
        const val RIDE_NONE = 0
        const val RIDE_RECORDING = 1
        const val RIDE_PAUSED = 2

        /** The partial wake-lock tag held while any role is active (D-APK-12 (3)). */
        const val WAKE_LOCK_TAG = "StatsBiker::background"

        private const val RIDE_CHANNEL_NAME = "Ride recording"
        private const val RIDE_CHANNEL_DESCRIPTION =
            "A ride is running with the screen off; a trainer drop is reported"
        // PLACEHOLDER (issue #699, BE card t_93185f79): the pinned live
        // notification JNI contract (Architect spec section 2.2). The Rust
        // bridge calls these three companion statics and the CI APK test T9
        // requires their symbols in the dex; the implementations (channel
        // configure, owner 4201 / mirror 4202 notification builder, payload
        // parsing, RideActionReceiver) belong to the Android card t_0eb4c660,
        // which replaces these stubs right after this BE PR.
        @JvmStatic
        @Suppress("UNUSED_PARAMETER")
        fun configureChannel(name: String, description: String): Boolean = false

        @JvmStatic
        @Suppress("UNUSED_PARAMETER")
        fun showLive(payload: String): Boolean = false

        @JvmStatic
        @Suppress("UNUSED_PARAMETER")
        fun clearLive(role: String): Boolean = false

        private const val CLUSTER_CHANNEL_NAME = "Cluster sync"
        private const val CLUSTER_CHANNEL_DESCRIPTION =
            "Cluster sync runs while the app is minimised; a paired device stays in sync"

        /** The §8.11 sentence the notification carries while the ride runs. */
        private const val RIDE_SENTENCE =
            "A ride is running; a trainer drop is reported with the screen off"

        /** The §8.11 sentence the notification carries while the cluster syncs. */
        private const val CLUSTER_SENTENCE =
            "Cluster sync is running while the app is minimised"

        private const val CLUSTER_TITLE = "Cluster sync running"

        /** The combined role state the shell last pushed over JNI. */
        @Volatile private var rideState: Int = RIDE_NONE

        @Volatile private var clusterActive: Boolean = false

        /** The live service instance while it runs; cleared in `onDestroy`. */
        @Volatile private var instance: RideRecordingService? = null

        /**
         * Whether the background foreground service can promote on this phone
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

        /**
         * The one JNI entry (issue #694): apply the combined ride and cluster
         * role state. A refused promotion answers `false` (no service, the
         * runtime prerequisite is missing, a background start is not allowed)
         * and the shell retries on its next pass.
         */
        @JvmStatic
        fun applyState(ride: Int, cluster: Boolean): Boolean {
            rideState = ride
            clusterActive = cluster
            val active = ride != RIDE_NONE || cluster
            val running = instance
            if (!active) {
                if (running != null) {
                    Handler(Looper.getMainLooper()).post { running.shutdown() }
                    return true
                }
                val activity = Probe.currentActivity() ?: return false
                return try {
                    activity.stopService(Intent(activity, RideRecordingService::class.java))
                    true
                } catch (error: RuntimeException) {
                    false
                }
            }
            if (running != null) {
                // The service already runs: update the live instance's
                // notification and lock — never startForegroundService from
                // the background (Android 12+ restriction).
                Handler(Looper.getMainLooper()).post {
                    running.applyRoles(rideState, clusterActive)
                }
                return true
            }
            val activity = Probe.currentActivity() ?: return false
            if (!canPromote(activity)) {
                return false
            }
            val intent = Intent(activity, RideRecordingService::class.java)
            return try {
                ContextCompat.startForegroundService(activity, intent)
                true
            } catch (error: RuntimeException) {
                false
            }
        }
    }

    /** The one partial wake lock held while any role is active, released on stop. */
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (rideState == RIDE_NONE && !clusterActive) {
            // No role active — a null intent can only be a system restart,
            // which START_NOT_STICKY must never turn into a phantom
            // notification or an empty ride (D-APK-12 (6)).
            shutdown()
            return Service.START_NOT_STICKY
        }
        if (!canPromote(this)) {
            // Refuse to promote: API 34+ would throw SecurityException.
            shutdown()
            return Service.START_NOT_STICKY
        }
        ensureChannels()
        acquireWakeLock()
        val notification = buildNotification(rideState, clusterActive)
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
        if (instance === this) {
            instance = null
        }
        stopForeground(Service.STOP_FOREGROUND_REMOVE)
        releaseWakeLock()
        super.onDestroy()
    }

    /** Rebuild the notification for the four role states; stop when none holds. */
    private fun applyRoles(ride: Int, cluster: Boolean) {
        if (ride == RIDE_NONE && !cluster) {
            shutdown()
            return
        }
        val notification = buildNotification(ride, cluster)
        NotificationManagerCompat.from(this).notify(NOTIFICATION_ID, notification)
    }

    /** Create both low-importance notification channels (API 26+). */
    private fun ensureChannels() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            ?: return
        if (manager.getNotificationChannel(RIDE_CHANNEL_ID) == null) {
            val ride = NotificationChannel(
                RIDE_CHANNEL_ID,
                RIDE_CHANNEL_NAME,
                NotificationManager.IMPORTANCE_LOW,
            )
            ride.description = RIDE_CHANNEL_DESCRIPTION
            manager.createNotificationChannel(ride)
        }
        if (manager.getNotificationChannel(CLUSTER_CHANNEL_ID) == null) {
            val cluster = NotificationChannel(
                CLUSTER_CHANNEL_ID,
                CLUSTER_CHANNEL_NAME,
                NotificationManager.IMPORTANCE_LOW,
            )
            cluster.description = CLUSTER_CHANNEL_DESCRIPTION
            manager.createNotificationChannel(cluster)
        }
    }

    /**
     * The one persistent notification: the ride state when the ride role is
     * active (its channel), else the cluster state (`cluster_sync`); when both
     * roles run, the ride sentence carries the cluster sentence after a dot.
     */
    private fun buildNotification(ride: Int, cluster: Boolean): Notification {
        val rideActive = ride != RIDE_NONE
        val channel = if (rideActive) RIDE_CHANNEL_ID else CLUSTER_CHANNEL_ID
        val title = when {
            ride == RIDE_PAUSED -> "Ride paused"
            rideActive -> "Recording ride"
            else -> CLUSTER_TITLE
        }
        val text = when {
            rideActive && cluster -> "$RIDE_SENTENCE · $CLUSTER_SENTENCE"
            rideActive -> RIDE_SENTENCE
            else -> CLUSTER_SENTENCE
        }
        return NotificationCompat.Builder(this, channel)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()
    }

    /**
     * Hold `PARTIAL_WAKE_LOCK` while any role is active (D-APK-12 (3)): a
     * foreground service does not keep the CPU awake when the screen turns
     * off, and the ride's commits and the cluster's accept / reconnect ticks
     * need it.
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
