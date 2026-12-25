package de.xy8000.statsbiker

import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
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
  }

  override fun onRequestPermissionsResult(
    requestCode: Int,
    permissions: Array<out String>,
    grantResults: IntArray,
  ) {
    super.onRequestPermissionsResult(requestCode, permissions, grantResults)
    Probe.onRequestPermissionsResult(requestCode)
  }

  override fun onDestroy() {
    Probe.detach(this)
    super.onDestroy()
  }
}
