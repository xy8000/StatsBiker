package de.xy8000.statsbiker

import android.content.Intent
import android.os.Bundle
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // PLT-25, DSN-09: `super.onCreate` loads the app's native library (the
    // generated `Rust` object's `System.loadLibrary`). An `UnsatisfiedLinkError`
    // there is only a logcat crash without a report, so a death before the
    // first frame leaves `errors/kotlin-init-<epoch>.txt`. The throwable is
    // rethrown unchanged and the library is never loaded a second time (a
    // double `JNI_OnLoad` risk).
    try {
      super.onCreate(savedInstanceState)
    } catch (error: Throwable) {
      ErrorFiles.kotlinInitReport(applicationContext, error)
      throw error
    }
    // Issue 430, issue 457: edge-to-edge after `super.onCreate` — the
    // documented AndroidX order (on API 35+ `EdgeToEdgeApi35` wraps the
    // decor view's content in its protection layout, which needs the content
    // root AppCompat built in `super.onCreate`). Everything below still draws
    // under the system bars; SafeArea.attach installs the insets listener.
    enableEdgeToEdge()
    // BE-95 (D-APK-6, Q54 = a): btleplug's Java/JNI part is initialised on
    // this Java thread — whose context class loader sees the app's classes —
    // before the Rust worker makes its first radio call. `super.onCreate`
    // has loaded the app's native library (the `Rust` object of the
    // generated project); the `sim` build links no btleplug and answers false.
    Ble.init()
    // BE-94: the Android host probe receives the running activity — the
    // JavaVM and the activity behind the permission rows, ask_permission and
    // the OS-settings route (Probe.kt).
    Probe.attach(this)
    // BE-104 (PLT-22, DEV-06, D-APK-12 (7)): the OS suspension signal — the
    // Bluetooth adapter state broadcast and this activity's stop/resume
    // (Radio.kt) — forwarded to the shell's note_os_suspended /
    // note_os_resumed.
    Radio.attach(applicationContext)
    // Cluster-Sync-MVP (CLU-01, PLT-20): the LAN-cluster discovery — the
    // platform NsdManager bridge (ClusterDiscovery.kt) receives the
    // application context here; the Rust discovery calls it over JNI.
    ClusterDiscovery.attach(applicationContext)
    // Issue 671: the SAF export destination — the save dialog answers a
    // `content://` document URI, which is written through the document
    // provider (Documents.kt) from the application context.
    Documents.attach(applicationContext)
    // BE-96 (Q57 = b, D-APK-7): the Android credential store opens from the
    // application context — the pinned Tauri initialises no `ndk-context`
    // (Secrets.kt).
    Secrets.init(applicationContext)
    // Issue 430, issue 457 (edge-to-edge, targetSdk 37): the WindowInsets
    // bridge — the decor view's system-bar and display-cutout insets become
    // the CSS variables `--sb-android-inset-top` / `--sb-android-inset-bottom`
    // on the WebView page (SafeArea.kt; the UI contract is in `ui/README.md`).
    // WebView before M144 reports `env(safe-area-inset-*)` as 0 px unless it
    // is fullscreen, so the insets come from Android; base.css takes the
    // maximum of both sources.
    SafeArea.attach(this)
    // PLT-22, CLU-10 (issue #699): the live notification's tap starts this
    // activity with ACTION_OPEN_RIDE — the boot read lands on the Ride screen.
    RideOpen.onIntent(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    RideOpen.onNewIntent(intent)
  }

  // Issue 430, issue 457: wry calls this hook on the main thread from
  // `setWebView` (after setContentView, before the first loadUrl) with the
  // WebView it built — the JS interface, the document-start script and the
  // current-document write of SafeArea.kt go to that page.
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    SafeArea.onWebViewCreate(webView)
    RideOpen.onWebViewCreate(webView)
  }

  override fun onRequestPermissionsResult(
    requestCode: Int,
    permissions: Array<out String>,
    grantResults: IntArray,
  ) {
    super.onRequestPermissionsResult(requestCode, permissions, grantResults)
    Probe.onRequestPermissionsResult(requestCode)
  }

  override fun onStop() {
    super.onStop()
    Radio.onStop()
  }

  override fun onResume() {
    super.onResume()
    Radio.onResume()
  }

  override fun onDestroy() {
    Probe.detach(this)
    SafeArea.detach()
    RideOpen.detach()
    super.onDestroy()
  }
}
