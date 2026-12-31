package de.xy8000.statsbiker

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * The live ride notification's one quick action (PLT-22, CLU-10; issue #699):
 * a non-exported receiver the notification's action PendingIntent targets.
 *
 * The press is mapped onto the pinned JNI action word (0 pause, 1 resume) and
 * forwarded to the shell's notification-action sink; the in-app pause/resume
 * lane core then runs the same path the WebView command uses. An unknown
 * action is ignored, and a press in a fresh process whose native library is
 * not loaded yet drops instead of crashing.
 */
class RideActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context?, intent: Intent?) {
        val word = when (intent?.action) {
            INTENT_PAUSE -> WORD_PAUSE
            INTENT_RESUME -> WORD_RESUME
            else -> return
        }
        try {
            nativeAction(word)
        } catch (_: Throwable) {
            // The native library is not loaded yet (fresh process): drop the
            // press instead of crashing; the live shell holds it loaded.
        }
    }

    private external fun nativeAction(action: Int): Boolean

    companion object {
        /** The action PendingIntent of the Pause button (issue #699). */
        const val INTENT_PAUSE = "de.xy8000.statsbiker.action.PAUSE"

        /** The action PendingIntent of the Continue button (issue #699). */
        const val INTENT_RESUME = "de.xy8000.statsbiker.action.RESUME"

        /** The inert action of a pending label — the receiver ignores it. */
        const val INTENT_INERT = "de.xy8000.statsbiker.action.INERT"

        /** The pinned JNI action words (Architect spec section 2.2). */
        private const val WORD_PAUSE = 0
        private const val WORD_RESUME = 1
    }
}
