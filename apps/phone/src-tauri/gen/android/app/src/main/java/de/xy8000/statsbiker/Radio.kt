package de.xy8000.statsbiker

import android.bluetooth.BluetoothAdapter
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.SystemClock
import androidx.core.content.ContextCompat

/**
 * The OS suspension signal (BE-104, PLT-22, DEV-06, D-APK-12 (7)).
 *
 * Reports the two OS facts the suspended-radio statement is made of to the
 * shell over JNI (`Radio.nativeSignal(signal, awayMs)` in
 * `crates/sb-adapter-android`, forwarded to the core's
 * `note_os_suspended` / `note_os_resumed`):
 *
 * * `BluetoothAdapter.ACTION_STATE_CHANGED` with `STATE_OFF` /
 *   `STATE_TURNING_OFF` → suspended, `STATE_ON` → resumed;
 * * the activity's `onStop` / `onResume` with the time spent in the
 *   background — the shell decides from the ride's samples whether the
 *   sources went silent through that window (a suspended stack) and the
 *   first sample arriving again resumes it.
 *
 * This object only reports the OS signal; the mapping and the statement live
 * in `sb-adapter-android` and the shell. A device without the adapter state
 * broadcast simply never reports a Bluetooth suspension.
 */
object Radio {
    /** `sb_ports::OsRadioSignal::Suspended` — Bluetooth off / turning off. */
    private const val SIGNAL_SUSPENDED = 0

    /** `sb_ports::OsRadioSignal::Resumed` — Bluetooth on again. */
    private const val SIGNAL_RESUMED = 1

    /** `sb_ports::OsRadioSignal::Background` — the activity left the foreground. */
    private const val SIGNAL_BACKGROUND = 2

    /** `sb_ports::OsRadioSignal::Foreground { away_ms }` — the activity came back. */
    private const val SIGNAL_FOREGROUND = 3

    @Volatile
    private var registered = false

    @Volatile
    private var away = false

    @Volatile
    private var stoppedAtMs = 0L

    /** The adapter state broadcast: `EXTRA_STATE` names the new state. */
    private val stateReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action != BluetoothAdapter.ACTION_STATE_CHANGED) {
                return
            }
            when (intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR)) {
                BluetoothAdapter.STATE_OFF, BluetoothAdapter.STATE_TURNING_OFF ->
                    Radio.nativeSignal(SIGNAL_SUSPENDED, 0L)
                BluetoothAdapter.STATE_ON -> Radio.nativeSignal(SIGNAL_RESUMED, 0L)
            }
        }
    }

    /**
     * Called from `MainActivity.onCreate`: registers the Bluetooth adapter
     * state receiver on the application context once. `RECEIVER_EXPORTED` is
     * what Android 14+ requires to receive a broadcast sent by the privileged
     * Bluetooth app (it does not run under the system UID); the action is a
     * protected broadcast, so no other app can send it.
     */
    @JvmStatic
    fun attach(context: Context) {
        if (registered) {
            return
        }
        try {
            ContextCompat.registerReceiver(
                context.applicationContext,
                stateReceiver,
                IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED),
                ContextCompat.RECEIVER_EXPORTED,
            )
            registered = true
        } catch (error: RuntimeException) {
            // No adapter state signal on this device: the ride simply never
            // notes a Bluetooth suspension.
        }
    }

    /** Called from `MainActivity.onStop`: the activity left the foreground. */
    @JvmStatic
    fun onStop() {
        away = true
        stoppedAtMs = SystemClock.elapsedRealtime()
        nativeSignal(SIGNAL_BACKGROUND, 0L)
    }

    /** Called from `MainActivity.onResume`: back after `awayMs` in the background. */
    @JvmStatic
    fun onResume() {
        if (!away) {
            return
        }
        away = false
        val awayMs = SystemClock.elapsedRealtime() - stoppedAtMs
        nativeSignal(SIGNAL_FOREGROUND, awayMs)
    }

    /** Reports one OS signal to the shell (`sb-adapter-android`). */
    private external fun nativeSignal(signal: Int, awayMs: Long)
}
