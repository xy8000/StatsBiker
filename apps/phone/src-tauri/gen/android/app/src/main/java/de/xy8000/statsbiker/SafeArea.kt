package de.xy8000.statsbiker

import android.app.Activity
import android.view.View
import android.webkit.WebView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.Locale

/**
 * The Android side of the edge-to-edge safe-area contract (issue 430, UI half
 * in `ui/README.md`, "Android edge-to-edge safe area"; UI contract variables
 * `--sb-inset-top` / `--sb-inset-bottom` in `ui/src/theme/base.css`).
 *
 * `MainActivity.onCreate` calls `enableEdgeToEdge()` and targetSdk 37 draws
 * every page under the status bar and the gesture bar. Android WebView below
 * version 140 reports `env(safe-area-inset-*)` as 0 px even with
 * `viewport-fit=cover` (Chromium issue 441253216; ionic-team/capacitor#8651,
 * tauri-apps/tauri#14240), so the web shell cannot read the insets from CSS.
 * This object reads the real WindowInsets from the activity's root view and
 * writes the UI contract variables inline on `<html>`:
 *
 *   document.documentElement.style.setProperty('--sb-inset-top', '<N>px')
 *   document.documentElement.style.setProperty('--sb-inset-bottom', '<N>px')
 *
 * on every inset change — `WindowInsetsCompat.Type.systemBars() or
 * WindowInsetsCompat.Type.displayCutout()` — and on every page load.
 *
 * The listener runs on the root content view (`android.R.id.content`) and
 * returns the insets unchanged: it never consumes them, so the WebView keeps
 * its own Chromium inset handling (`env()` still works on WebView >= 140) and
 * the shell applies the two variables once — no double padding. The page
 * script is re-armed at document start for the next load because the WebView
 * is created (and its first insets are dispatched) before Tauri loads the
 * page; `evaluateJavascript` covers the document that is already loaded.
 */
object SafeArea {
    private const val VAR_TOP = "--sb-inset-top"
    private const val VAR_BOTTOM = "--sb-inset-bottom"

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
     * Called from `MainActivity.onCreate` after `super.onCreate`: installs the
     * WindowInsets listener on the activity's root content view. That view
     * exists from `super.onCreate` on; the WebView joins it later
     * (`setContentView` from Tauri).
     */
    @JvmStatic
    fun attach(activity: Activity) {
        val root: View =
            activity.findViewById<View>(android.R.id.content) ?: activity.window.decorView
        ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val density = activity.resources.displayMetrics.density
            publish(cssPixels(density, bars.top), cssPixels(density, bars.bottom))
            // Not consumed: the rest of the hierarchy (the WebView) still
            // sees the real insets.
            insets
        }
        // The first dispatch can happen during super.onCreate, before the
        // listener existed; ask for one now so the values arrive without
        // waiting for a rotation or a system-bar change.
        ViewCompat.requestApplyInsets(root)
    }

    /**
     * Called from `MainActivity.onWebViewCreate`. Wry calls that hook from
     * `setWebView`, before `setContentView` and before the page URL is loaded
     * (`wry/src/android/main_pipe.rs`), so the document-start script covers
     * the first page and `evaluateJavascript` covers the current document.
     */
    @JvmStatic
    fun onWebViewCreate(webView: WebView) {
        this.webView = webView
        // The hook arrives over JNI; the WebView API is UI thread only. The
        // post also runs after Tauri's setContentView and before loadUrl
        // (queued behind the same main-thread message).
        webView.post {
            armDocumentScript(webView)
            applyToCurrentPage(webView)
            ViewCompat.requestApplyInsets(webView)
        }
    }

    /** Called from `MainActivity.onDestroy`: drops the destroyed activity's views. */
    @JvmStatic
    fun detach() {
        webView = null
        documentScript = null
        documentScriptText = null
    }

    private fun publish(top: String, bottom: String) {
        if (top == topPx && bottom == bottomPx) {
            return
        }
        topPx = top
        bottomPx = bottom
        val view = webView ?: return
        view.post {
            armDocumentScript(view)
            applyToCurrentPage(view)
        }
    }

    /**
     * Keeps a document-start script registered for the next page load. One
     * handler at a time: the previous registration is removed before the one
     * carrying the new values is added.
     */
    private fun armDocumentScript(webView: WebView) {
        val top = topPx ?: return
        val bottom = bottomPx ?: return
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            return
        }
        val script = documentStartScript(top, bottom)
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

    private fun pageScript(top: String, bottom: String): String =
        "document.documentElement.style.setProperty('$VAR_TOP', '$top');" +
            "document.documentElement.style.setProperty('$VAR_BOTTOM', '$bottom');"

    private fun documentStartScript(top: String, bottom: String): String =
        "(function(){function a(){var e=document.documentElement;if(!e){return;}" +
            "e.style.setProperty('$VAR_TOP','$top');" +
            "e.style.setProperty('$VAR_BOTTOM','$bottom');}" +
            "if(document.documentElement){a();}else{" +
            "document.addEventListener('DOMContentLoaded',a,{once:true});}})();"

    /**
     * WindowInsets are physical pixels; CSS pixels are density-independent
     * pixels (`px / density`), the unit of the `--sb-inset-*` contract.
     */
    private fun cssPixels(density: Float, px: Int): String {
        if (px <= 0 || density <= 0f) {
            return "0px"
        }
        return String.format(Locale.ROOT, "%.1fpx", px / density)
    }
}
