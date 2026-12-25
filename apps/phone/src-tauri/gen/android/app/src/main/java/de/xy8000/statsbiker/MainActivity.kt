package de.xy8000.statsbiker

import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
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
