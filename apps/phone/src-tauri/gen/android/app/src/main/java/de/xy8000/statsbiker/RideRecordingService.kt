package de.xy8000.statsbiker

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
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
import org.json.JSONException
import org.json.JSONObject

/**
 * The app's one background foreground service, with two roles (BE-100,
 * PLT-22, CLU-21, issue #694; D-APK-12 (1), (2), (3), (5), (6)) and the live
 * ride notification surface (PLT-22, CLU-10, issue #699).
 *
 * Role one is the ride: `sb-shell-core` holds it from ride start until the
 * ride ends (`go`, `start_free_ride`, `resume_unfinished_ride`, `pause`,
 * `resume`, `finish_ride`, `start_fresh`). Role two is the cluster: while the
 * phone has at least one paired cluster peer, an open pairing-code window or
 * a running cluster session, the `sb-cluster` lane holds the same service so
 * the cluster's links, discovery and store replication keep running while the
 * app is minimised or in the background.
 *
 * Both roles reach the companion's JNI entry `applyState(rideState,
 * clusterActive)` (0 none / 1 recording / 2 paused and the cluster hold).
 *
 * Issue #699: the notification is rendered in Rust (`sb-app::notifications`)
 * and pushed as one JSON payload through `showLive(payload)`
 * (`{"role","title","text","lines","summary","action","actionLabel"}`);
 * `clearLive(role)` removes it again and `configureChannel(name,
 * description)` creates or renames the one `ride_recording` channel with the
 * Rust-rendered copy — this file holds no ride notification copy. The owner's
 * live content rides on this service's persistent notification (id 4201, the
 * foreground service); a mirrored cluster ride is a plain ongoing notification
 * (id 4202) posted by the same static, without a second service. The one
 * quick action (Pause/Continue) and the tap open the app on the Ride screen
 * (`RideActionReceiver`, `MainActivity`).
 *
 * `onStartCommand` refuses to promote the service unless the `connectedDevice`
 * runtime prerequisite holds — at least one of `BLUETOOTH_CONNECT` /
 * `BLUETOOTH_SCAN` granted on API 31+, the legacy install-time `BLUETOOTH`
 * permission below (API 34+ throws `SecurityException` otherwise) — creates
 * the low-importance notification channels (API 26+), promotes itself with
 * `FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE` on API 30+ (0 below), posts the
 * persistent notification, acquires the `"StatsBiker::background"`
 * `PARTIAL_WAKE_LOCK` while any role is active and returns `START_NOT_STICKY`.
 *
 * `POST_NOTIFICATIONS` is not required to start the service: both roles still
 * run when notifications are denied — the owner's notification then appears
 * only in the Task Manager (`Active apps`), the mirror posts nothing (§8.11).
 */
class RideRecordingService : Service() {
    companion object {
        /** The live ride notification channel (API 26+, importance LOW). */
        const val RIDE_CHANNEL_ID = "ride_recording"

        /** The cluster notification channel (API 26+, importance LOW). */
        const val CLUSTER_CHANNEL_ID = "cluster_sync"

        /** The persistent owner notification id — never 0 (`startForeground` refuses 0). */
        const val NOTIFICATION_ID = 4201

        /** The plain mirrored-ride notification id (issue #699, no second service). */
        const val NOTIFICATION_ID_MIRROR = 4202

        /** The ride role words of `applyState`. */
        const val RIDE_NONE = 0
        const val RIDE_RECORDING = 1
        const val RIDE_PAUSED = 2

        /** The partial wake-lock tag held while any role is active (D-APK-12 (3)). */
        const val WAKE_LOCK_TAG = "StatsBiker::background"

        /** The intent action of the live notification's tap (issue #699). */
        const val ACTION_OPEN_RIDE = "de.xy8000.statsbiker.action.OPEN_RIDE"

        private const val CLUSTER_CHANNEL_NAME = "Cluster sync"
        private const val CLUSTER_CHANNEL_DESCRIPTION =
            "Cluster sync runs while the app is minimised; a paired device stays in sync"

        /** The §8.11 sentence the notification carries while the cluster syncs. */
        private const val CLUSTER_SENTENCE =
            "Cluster sync is running while the app is minimised"

        private const val CLUSTER_TITLE = "Cluster sync running"

        /** The live notification content the Rust renderer pushed for one role. */
        private data class LiveContent(
            val title: String,
            val text: String,
            val lines: List<String>,
            val summary: String?,
            val action: String?,
            val actionLabel: String?,
        )

        /** The combined role state the shell last pushed over JNI. */
        @Volatile private var rideState: Int = RIDE_NONE

        @Volatile private var clusterActive: Boolean = false

        /** The live service instance while it runs; cleared in `onDestroy`. */
        @Volatile private var instance: RideRecordingService? = null

        /** The application context attached from `SbApplication.onCreate`. */
        @Volatile private var appContext: Context? = null

        /** The owner role's live content, pushed by the Rust side. */
        @Volatile private var ownerLive: LiveContent? = null

        /** The mirror role's live content, pushed by the Rust side. */
        @Volatile private var mirrorLive: LiveContent? = null

        /** The channel copy `configureChannel` received from the Rust side. */
        @Volatile private var channelName: String? = null
        @Volatile private var channelDescription: String? = null

        /**
         * Attach the application context once from `SbApplication.onCreate`
         * (issue #699): the static notification entry points then work while
         * no activity is attached (`Probe.currentActivity()` is null).
         */
        @JvmStatic
        fun attach(context: Context) {
            appContext = context.applicationContext
        }

        private fun applicationContext(): Context? =
            appContext ?: Probe.currentActivity()?.applicationContext

        /**
         * Create or rename the one `ride_recording` channel with the
         * Rust-rendered copy (issue #699): name and description update on an
         * existing channel, importance stays LOW, visible on the lock screen.
         */
        @JvmStatic
        fun configureChannel(name: String, description: String): Boolean {
            if (name.isEmpty() || description.isEmpty()) {
                return false
            }
            val context = applicationContext() ?: return false
            channelName = name
            channelDescription = description
            return writeRideChannel(context, name, description)
        }

        /**
         * Post or update one role's live notification (issue #699): the owner
         * rides on this service's notification 4201 (stored and refreshed when
         * the service runs), the mirror is a plain ongoing notification 4202
         * posted by this static. `false` means the platform refused (no
         * context, notifications denied for the mirror, bad payload) — the
         * shell retries on its next pass and never fails the ride.
         */
        @JvmStatic
        fun showLive(payload: String): Boolean {
            val json = try {
                JSONObject(payload)
            } catch (_: JSONException) {
                return false
            }
            val content = LiveContent(
                title = json.optString("title", ""),
                text = json.optString("text", ""),
                lines = linesOf(json),
                summary = nullableText(json, "summary"),
                action = nullableText(json, "action"),
                actionLabel = nullableText(json, "actionLabel"),
            )
            return when (json.optString("role", "")) {
                "owner" -> {
                    ownerLive = content
                    instance?.let { running ->
                        Handler(Looper.getMainLooper()).post {
                            running.applyRoles(rideState, clusterActive)
                        }
                    }
                    true
                }
                "mirror" -> {
                    mirrorLive = content
                    val context = applicationContext() ?: return false
                    if (!NotificationManagerCompat.from(context).areNotificationsEnabled()) {
                        return false
                    }
                    if (!ensureRideChannel(context)) {
                        return false
                    }
                    NotificationManagerCompat.from(context)
                        .notify(NOTIFICATION_ID_MIRROR, buildLive(context, RIDE_CHANNEL_ID, content))
                    true
                }
                else -> false
            }
        }

        /**
         * Remove one role's live notification (issue #699). The owner's
         * content is cleared and the running service falls back to the cluster
         * content (or stops); the mirror's notification 4202 is cancelled.
         */
        @JvmStatic
        fun clearLive(role: String): Boolean {
            if (role == "owner") {
                ownerLive = null
                instance?.let { running ->
                    Handler(Looper.getMainLooper()).post {
                        running.applyRoles(rideState, clusterActive)
                    }
                }
                return true
            }
            if (role == "mirror") {
                mirrorLive = null
                val context = applicationContext() ?: return false
                NotificationManagerCompat.from(context).cancel(NOTIFICATION_ID_MIRROR)
                return true
            }
            return false
        }

        private fun nullableText(json: JSONObject, key: String): String? {
            if (!json.has(key) || json.isNull(key)) {
                return null
            }
            return json.optString(key)
        }

        private fun linesOf(json: JSONObject): List<String> {
            val array = json.optJSONArray("lines") ?: return emptyList()
            val lines = ArrayList<String>(array.length())
            for (index in 0 until array.length()) {
                lines.add(array.optString(index, ""))
            }
            return lines
        }

        private fun writeRideChannel(
            context: Context,
            name: String,
            description: String,
        ): Boolean {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
                return true
            }
            val manager =
                context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
                    ?: return false
            return try {
                val channel =
                    NotificationChannel(RIDE_CHANNEL_ID, name, NotificationManager.IMPORTANCE_LOW)
                channel.description = description
                channel.lockscreenVisibility = Notification.VISIBILITY_PUBLIC
                manager.createNotificationChannel(channel)
                true
            } catch (_: RuntimeException) {
                false
            }
        }

        private fun ensureRideChannel(context: Context): Boolean {
            val name =
                channelName
                    ?: context.applicationInfo.loadLabel(context.packageManager).toString()
            return writeRideChannel(context, name, channelDescription ?: "")
        }

        private fun buildLive(
            context: Context,
            channel: String,
            content: LiveContent,
        ): Notification {
            val builder = NotificationCompat.Builder(context, channel)
                .setSmallIcon(R.drawable.ic_stat_ride)
                .setContentTitle(content.title)
                .setContentText(content.text)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setLocalOnly(true)
                .setShowWhen(false)
                .setAutoCancel(false)
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .setPriority(NotificationCompat.PRIORITY_LOW)
                .setCategory(NotificationCompat.CATEGORY_SERVICE)
                .setContentIntent(openRideIntent(context))
            val lines = content.lines.take(4)
            if (lines.isNotEmpty() || content.summary != null) {
                val style = NotificationCompat.InboxStyle()
                for (line in lines) {
                    style.addLine(line)
                }
                content.summary?.let { style.setSummaryText(it) }
                builder.setStyle(style)
            }
            val label = content.actionLabel
            if (label != null) {
                builder.addAction(
                    R.drawable.ic_stat_ride,
                    label,
                    actionIntent(context, content.action),
                )
            }
            return builder.build()
        }

        private fun openRideIntent(context: Context): PendingIntent {
            val intent = Intent(context, MainActivity::class.java).setAction(ACTION_OPEN_RIDE)
            return PendingIntent.getActivity(
                context,
                NOTIFICATION_ID,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

        private fun actionIntent(context: Context, action: String?): PendingIntent {
            val intentAction = when (action) {
                "pause" -> RideActionReceiver.INTENT_PAUSE
                "resume" -> RideActionReceiver.INTENT_RESUME
                else -> RideActionReceiver.INTENT_INERT
            }
            val intent = Intent(context, RideActionReceiver::class.java).setAction(intentAction)
            return PendingIntent.getBroadcast(
                context,
                NOTIFICATION_ID,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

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

    /** Create the low-importance notification channels (API 26+). */
    private fun ensureChannels() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return
        }
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager
            ?: return
        if (manager.getNotificationChannel(RIDE_CHANNEL_ID) == null) {
            ensureRideChannel(this)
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
     * The one persistent notification: the owner's live content on the ride
     * channel while the ride role is active (the shell pushes the owner
     * snapshot before it promotes the service), else the cluster state on
     * `cluster_sync`.
     */
    private fun buildNotification(ride: Int, cluster: Boolean): Notification {
        if (ride != RIDE_NONE) {
            val content = ownerLive ?: fallbackContent()
            return buildLive(this, RIDE_CHANNEL_ID, content)
        }
        val clusterContent = LiveContent(
            title = CLUSTER_TITLE,
            text = CLUSTER_SENTENCE,
            lines = emptyList(),
            summary = null,
            action = null,
            actionLabel = null,
        )
        return buildLive(this, CLUSTER_CHANNEL_ID, clusterContent)
    }

    /**
     * Defensive owner content when the service is promoted before the shell
     * pushed a snapshot: the app's own label, never a stale constant.
     */
    private fun fallbackContent(): LiveContent =
        LiveContent(
            title = applicationInfo.loadLabel(packageManager).toString(),
            text = "",
            lines = emptyList(),
            summary = null,
            action = null,
            actionLabel = null,
        )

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
