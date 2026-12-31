package de.xy8000.statsbiker

import android.content.Intent
import android.webkit.JavascriptInterface
import android.webkit.WebView
import java.util.concurrent.atomic.AtomicBoolean

/**
 * The live notification's tap route into the Ride screen (PLT-22, CLU-10;
 * issue #699).
 *
 * The notification's content intent starts (or brings forward) `MainActivity`
 * with [RideRecordingService.ACTION_OPEN_RIDE]. On a cold start the action
 * sets [pending]; the page reads it once at boot through the synchronous
 * `window.__sbRideOpen.pending()` JS interface. On a warm tap
 * (`onNewIntent`) the page is already there, so the event `sb-open-ride` is
 * dispatched and the shell navigates to the workout route.
 */
object RideOpen {
    private val pending = AtomicBoolean(false)

    @Volatile private var webView: WebView? = null

    /** Read the launching intent in `MainActivity.onCreate`. */
    fun onIntent(intent: Intent?) {
        if (intent?.action == RideRecordingService.ACTION_OPEN_RIDE) {
            pending.set(true)
        }
    }

    /** A warm tap in `MainActivity.onNewIntent`: notify the live page. */
    fun onNewIntent(intent: Intent?) {
        if (intent?.action != RideRecordingService.ACTION_OPEN_RIDE) {
            return
        }
        val view = webView
        if (view == null) {
            pending.set(true)
            return
        }
        view.post {
            view.evaluateJavascript("window.dispatchEvent(new Event('sb-open-ride'))", null)
        }
    }

    /** Hook the WebView: register the boot read and remember it for warm taps. */
    fun onWebViewCreate(webView: WebView) {
        this.webView = webView
        webView.addJavascriptInterface(Bridge(), "__sbRideOpen")
    }

    /** Drop the WebView reference when the activity goes away. */
    fun detach() {
        webView = null
    }

    /** The synchronous boot read: true once, then cleared. */
    class Bridge {
        @JavascriptInterface
        fun pending(): Boolean = pending.getAndSet(false)
    }
}
