package de.xy8000.statsbiker

import android.app.Activity
import android.os.Build
import android.os.Looper
import android.util.Log
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.Locale

/**
 * The Android side of the edge-to-edge safe-area contract (issue 430, issue
 * 457; UI half in `ui/README.md`, "Android edge-to-edge safe area"; UI
 * contract variables `--sb-inset-top` / `--sb-inset-bottom` in
 * `ui/src/theme/base.css`).
 *
 * `MainActivity.onCreate` calls `super.onCreate` and then `enableEdgeToEdge()`
 * (the documented AndroidX order), so targetSdk 37 draws every page under the
 * status bar, the display cutout and the gesture bar. Android WebView before
 * M144 reports `env(safe-area-inset-*)` as 0 px unless it is a fullscreen
 * WebView (M136+), so the web shell cannot read the insets from CSS alone.
 * This object reads the real WindowInsets from the activity's decor view —
 * the view that receives the window insets and dispatches them unchanged
 * while `decorFitsSystemWindows` is false — and writes the Android source
 * variables of the CSS contract inline on `<html>`:
 *
 *   document.documentElement.style.setProperty('--sb-android-inset-top', '<N>px')
 *   document.documentElement.style.setProperty('--sb-android-inset-bottom', '<N>px')
 *
 * on every inset change — `WindowInsetsCompat.Type.systemBars() or
 * WindowInsetsCompat.Type.displayCutout()` — so portrait/landscape, the
 * status bar and the display cutout are all covered. `ui/src/theme/base.css`
 * binds the contract names to `max(env(safe-area-inset-*),
 * var(--sb-android-inset-*))`: max, not sum (no double padding), and a 0 px
 * write never erases a real `env()` value.
 *
 * The listener returns the insets unchanged: it never consumes them, so the
 * WebView keeps its own Chromium inset handling.
 *
 * Issue 457 fix (first-document race): the listener is installed on the decor
 * view in `onCreate`, but the first insets only arrive after the decor is
 * attached, which is after Tauri's first `loadUrl`. Values baked into a
 * document-start script therefore could not exist yet. Instead `onWebViewCreate`
 * — wry calls it on the main thread from `setWebView`, after `setContentView`
 * and before the first `loadUrl` — registers a JS interface
 * (`window.__sbSafeArea`) and one value-independent document-start script
 * that pulls the current insets at document start and at `DOMContentLoaded`.
 * Every later inset change goes in through `evaluateJavascript` for the
 * running document.
 *
 * Diagnostics stay in logcat under the tag `StatsBikerSafeArea` (issue 457;
 * never in the UI): the attach environment (device, SDK, WebView version),
 * every changed inset set (system bars and display cutout separately plus
 * their union) and the WebView arming order.
 */
object SafeArea {
    private const val TAG = "StatsBikerSafeArea"

    /**
     * The Android source variables of the CSS contract: `base.css` binds
     * `--sb-inset-top` / `--sb-inset-bottom` to the maximum of these and
     * `env(safe-area-inset-*)`.
     */
    private const val VAR_TOP = "--sb-android-inset-top"
    private const val VAR_BOTTOM = "--sb-android-inset-bottom"

    /** The JS interface name the page pulls the insets from. */
    private const val JS_NAME = "__sbSafeArea"

    /** The latest insets as CSS lengths ("24.0px"), null before the first dispatch. */
    @Volatile
    private var topPx: String? = null

    @Volatile
    private var bottomPx: String? = null

    /** The WebView Tauri created (`WryActivity.onWebViewCreate`); null until then. */
    @Volatile
    private var webView: WebView? = null

    /** The document-start script registered for the next page load. */
    private var documentScript: ScriptHandler? = null
    private var documentScriptText: String? = null

    /**
     * The bridge exposed as `window.__sbSafeArea` in every document. The
     * class and its methods are public on purpose: the WebView invokes them
     * by JNI reflection, and Kotlin mangles `internal` names.
     */
    class Bridge {
        /** "<top>|<bottom>" in CSS pixels, or "" before the first inset dispatch. */
        @JavascriptInterface
        fun insets(): String = SafeArea.insetsPayload()

        /** One diagnostic line from the page (logged under the safe-area tag). */
        @JavascriptInterface
        fun report(state: String) = SafeArea.logFromPage(state)
    }

    /**
     * Called from `MainActivity.onCreate` after `super.onCreate` and after
     * `enableEdgeToEdge`: installs the WindowInsets listener on the activity's
     * decor view. The listener exists before the decor is attached, so the
     * first traversal in `onResume` delivers the real insets.
     */
    @JvmStatic
    fun attach(activity: Activity) {
        val decor: View = activity.window.decorView
        val density = activity.resources.displayMetrics.density
        logEnvironment(decor)
        ViewCompat.setOnApplyWindowInsetsListener(decor) { _, insets ->
            val systemBars = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            val cutout = insets.getInsets(WindowInsetsCompat.Type.displayCutout())
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val top = cssPixels(density, bars.top)
            val bottom = cssPixels(density, bars.bottom)
            if (publish(top, bottom)) {
                Log.i(
                    TAG,
                    "insets: top=$top bottom=$bottom" +
                        " systemBars=${cssPixels(density, systemBars.top)}/" +
                        "${cssPixels(density, systemBars.bottom)}" +
                        " cutout=${cssPixels(density, cutout.top)}/" +
                        "${cssPixels(density, cutout.bottom)}" +
                        " fitsSystemWindows=${decor.fitsSystemWindows}" +
                        " attached=${decor.isAttachedToWindow}" +
                        " thread=${Thread.currentThread().name}",
                )
            }
            // Returned unchanged (never consumed): the rest of the hierarchy,
            // including the WebView, still sees the real insets.
            insets
        }
        // Ask for a dispatch now that the listener exists. Before the decor is
        // attached this is a no-op; the first traversal delivers the insets.
        ViewCompat.requestApplyInsets(decor)
    }

    /**
     * Called from `MainActivity.onWebViewCreate`. Wry calls that hook on the
     * main thread from `setWebView` (`wry/src/android/main_pipe.rs`), after
     * `setContentView` and before the first `loadUrl`, so the JS interface and
     * the document-start script are in place before the first document exists.
     */
    @JvmStatic
    fun onWebViewCreate(webView: WebView) {
        this.webView = webView
        arm(webView)
    }

    /** Called from `MainActivity.onDestroy`: drops the destroyed activity's views. */
    @JvmStatic
    fun detach() {
        val view = webView
        view?.removeJavascriptInterface(JS_NAME)
        webView = null
        documentScript = null
        documentScriptText = null
        topPx = null
        bottomPx = null
    }

    private fun arm(webView: WebView) {
        webView.addJavascriptInterface(Bridge(), JS_NAME)
        armDocumentScript(webView)
        applyToCurrentPage(webView)
        ViewCompat.requestApplyInsets(webView)
        Log.i(
            TAG,
            "webView armed: attached=${webView.isAttachedToWindow}" +
                " insetsKnown=${topPx != null && bottomPx != null}" +
                " documentStart=${WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)}" +
                " thread=${Thread.currentThread().name}",
        )
    }

    private fun publish(top: String, bottom: String): Boolean {
        if (top == topPx && bottom == bottomPx) {
            return false
        }
        topPx = top
        bottomPx = bottom
        val view = webView ?: return true
        if (Looper.myLooper() == Looper.getMainLooper()) {
            applyToCurrentPage(view)
        } else {
            view.post { applyToCurrentPage(view) }
        }
        return true
    }

    /**
     * Registers the value-independent document-start script for the next page
     * load: the page pulls the current insets through the JS interface, so the
     * script never needs to be re-registered when an inset changes (issue 457).
     */
    private fun armDocumentScript(webView: WebView) {
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            return
        }
        val script = documentStartScript()
        if (script == documentScriptText) {
            return
        }
        documentScript?.remove()
        documentScript = WebViewCompat.addDocumentStartJavaScript(webView, script, setOf("*"))
        documentScriptText = script
    }

    private fun applyToCurrentPage(webView: WebView) {
        val top = topPx ?: return
        val bottom = bottomPx ?: return
        webView.evaluateJavascript(pageScript(top, bottom), null)
    }

    /**
     * Sets the two source variables on the running document and re-defines
     * `window.__sbApplyInsets`. It does not depend on the document-start
     * script, so a WebView without that feature still gets the values.
     */
    private fun pageScript(top: String, bottom: String): String =
        "(function(){var e=document.documentElement;if(!e){return;}" +
            "function a(t,b){e.style.setProperty('$VAR_TOP',t);" +
            "e.style.setProperty('$VAR_BOTTOM',b);}" +
            "window.__sbApplyInsets=a;a('$top','$bottom');})();"

    /**
     * Runs at document start and at `DOMContentLoaded`: pulls the current
     * values through `window.__sbSafeArea.insets()` (no values baked in) and
     * exposes `window.__sbApplyInsets` for the later inset changes. Wrapped in
     * try/catch so a missing bridge can never break the app's own scripts.
     */
    private fun documentStartScript(): String =
        "(function(){" +
            "function apply(t,b){var e=document.documentElement;if(!e){return;}" +
            "e.style.setProperty('$VAR_TOP',t);e.style.setProperty('$VAR_BOTTOM',b);}" +
            "window.__sbApplyInsets=apply;" +
            "function pull(){try{var b=window.$JS_NAME;" +
            "if(!b||typeof b.insets!=='function'){return;}" +
            "var v=String(b.insets()||'');var i=v.indexOf('|');if(i<=0){return;}" +
            "apply(v.substring(0,i),v.substring(i+1));}catch(err){}}" +
            "pull();" +
            "if(document.readyState==='loading'){" +
            "document.addEventListener('DOMContentLoaded',pull,{once:true});}" +
            "})();"

    /** "<top>|<bottom>" for the page's `window.__sbSafeArea.insets()` call. */
    internal fun insetsPayload(): String {
        val top = topPx ?: return ""
        val bottom = bottomPx ?: return ""
        return "$top|$bottom"
    }

    internal fun logFromPage(state: String) {
        Log.i(TAG, "page: $state")
    }

    private fun logEnvironment(decor: View) {
        val webViewVersion =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                WebView.getCurrentWebViewPackage()?.versionName
            } else {
                null
            }
        Log.i(
            TAG,
            "attach: model=${Build.MODEL} sdk=${Build.VERSION.SDK_INT}" +
                " release=${Build.VERSION.RELEASE} webview=$webViewVersion" +
                " fitsSystemWindows=${decor.fitsSystemWindows}" +
                " attached=${decor.isAttachedToWindow}" +
                " thread=${Thread.currentThread().name}",
        )
    }

    /**
     * WindowInsets are physical pixels; CSS pixels are density-independent
     * pixels (`px / density`), the unit of the `--sb-*inset-*` contract.
     */
    private fun cssPixels(density: Float, px: Int): String {
        if (px <= 0 || density <= 0f) {
            return "0px"
        }
        return String.format(Locale.ROOT, "%.1fpx", px / density)
    }
}
