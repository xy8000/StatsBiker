"""Constants and path configuration for the Android build gate."""
from __future__ import annotations

from pathlib import Path

# This module lives at scripts/android_build_gate/constants.py, two levels
# below the repo root.
ROOT = Path(__file__).resolve().parent.parent.parent
SRC_TAURI_REL = "apps/phone/src-tauri"
CONF = ROOT / SRC_TAURI_REL / "tauri.conf.json"
GEN_REL = f"{SRC_TAURI_REL}/gen/android"
MANIFEST_REL = f"{GEN_REL}/app/src/main/AndroidManifest.xml"
PROGUARD_REL = f"{GEN_REL}/app/proguard-rules.pro"
# Issue 684: the adaptive launcher icon (API 26+). The launcher clips a
# full-bleed 108 x 108 dp background layer to its own icon shape (circle,
# squircle, rounded square, ...) behind the mark; the legacy
# mipmap-*/ic_launcher*.png renders stay the API 24/25 fallback and the
# recording notification's small icon.
ADAPTIVE_ICON_LAUNCHER_REL = f"{GEN_REL}/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml"
ADAPTIVE_ICON_ROUND_REL = f"{GEN_REL}/app/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml"
ICON_BACKGROUND_REL = f"{GEN_REL}/app/src/main/res/drawable/ic_launcher_background.xml"
ICON_FOREGROUND_REL = f"{GEN_REL}/app/src/main/res/drawable-v24/ic_launcher_foreground.xml"
ICON_BACKGROUND_REF = "@drawable/ic_launcher_background"
ICON_FOREGROUND_REF = "@drawable/ic_launcher_foreground"
ICON_BACKGROUND_PATH = "M0,0 H108 V108 H0 Z"
ICON_LAYER_VIEWPORT = "108"
PLATFORMS = ROOT / ".github" / "workflows" / "platforms.yml"
ARCH = ROOT / ".github" / "workflows" / "architecture.yml"
CI = ROOT / ".github" / "workflows" / "ci.yml"
RELEASE = ROOT / ".github" / "workflows" / "release.yml"
PLAN = ROOT / "docs" / "planning" / "android-apk-plan.md"
GITIGNORE = ROOT / ".gitignore"
# 16 KB page size (Android 15 QPR+ / 16): the link flag lives in the cargo
# config of the Android target and `scripts/apk_launch_test.py` is the gate on
# the packaged APK. The v0.1.18 release APK carried a 4 KB-aligned
# libsb_shell_phone_lib.so and its process died in `dlopen` before the first
# frame on a 16 KB page-size device.
CARGO_CONFIG_REL = ".cargo/config.toml"
LAUNCH_TEST_REL = "scripts/apk_launch_test.py"
LAUNCH_TEST_COMMAND = "python3 scripts/apk_launch_test.py"
PAGE_SIZE_LINK_FLAG = "link-arg=-Wl,-z,max-page-size=16384"
PAGE_SIZE_VALUE = "max-page-size=16384"
# lld pads `.relro_padding` (the GNU_RELRO end, T3) to the common page size, so
# the max-page-size flag alone aligns RELRO only by layout luck.
PAGE_SIZE_RELRO_LINK_FLAG = "link-arg=-Wl,-z,common-page-size=16384"
ANDROID_TARGET = "aarch64-linux-android"

# Q55 = c: the phone identifier and display name (permanent once installed).
APP_IDENTIFIER = "de.xy8000.statsbiker"
PRODUCT_NAME = "StatsBiker"
FRONTEND_DIST = "../../../ui/dist"
DEV_URL = "http://localhost:5173"
UI_DIR_REL = "../../../ui"
MIN_SDK = 24
APK_JOB = "android-apk"
APK_JOB_NAME = "android (apk, aarch64)"

SECRET_BASENAMES = {"keystore.properties"}
SECRET_SUFFIXES = (".jks", ".keystore", ".idsig")

# BE-98 (PLT-01, CAP-07 AC1, D-APK-8, NFR-64): the release workflow's android
# job ships the signed APK as a release asset beside the Linux tarball and
# AppImage. upload-artifact@v4 keeps artifact names unique within a workflow
# run, so the Android asset set has its own artifact name; the release job
# downloads both into dist/.
RELEASE_ANDROID_JOB = "android"
RELEASE_ANDROID_JOB_NAME = "build, sign and verify the android APK (arm64-v8a)"
LAPTOP_ASSET_ARTIFACT = "release-assets"
ANDROID_ASSET_ARTIFACT = "release-assets-android"
RELEASE_APK_ASSET = "statsbiker-${VERSION_NAME}-android-arm64-v8a.apk"

# BE-98: the operator's device acceptance at the stop point after order 66 lives
# in §7 step 6 of the plan — the pass on this card is recorded there.
PLAN_DEVICE_CHECKLIST = (
    ("## 7. How to run this plan", "§7 `How to run this plan`"),
    (
        "6. **The operator's device acceptance at the stop point after order 66**",
        "the device-acceptance checklist (§7 step 6)",
    ),
    (
        "Download `statsbiker-<v>-android-arm64-v8a.apk` from the release and check `.sha256`",
        "the checklist's download + `.sha256` step",
    ),
    (
        "Install on the Android 12+ phone (sideload or `adb install`)",
        "the checklist's install step",
    ),
    (
        "`Start workout` → `Choose` → `GO` (three taps)",
        "the checklist's three-taps step",
    ),
    (
        "Install the next version over this one without uninstalling (same signing key)",
        "the checklist's same-signing-key update step",
    ),
)

# BE-97 (D-APK-8, Q53 = a): the release keystore lives in GitHub Secrets only.
# These three secrets are the only `secrets.` references the workflow may
# carry; the signer certificate digest is the public repository variable
# ANDROID_CERT_SHA256.
SIGNING_SECRET_NAMES = ("ANDROID_KEY_BASE64", "ANDROID_KEY_ALIAS", "ANDROID_KEY_PASSWORD")
CERT_VARIABLE = "ANDROID_CERT_SHA256"
GRADLE_REL = f"{GEN_REL}/app/build.gradle.kts"
# text:S8569: Gradle dependency verification metadata (Gradle's
# `--write-verification-metadata sha256`), committed under gen/android so
# Gradle verifies every plugin and library checksum on each build. The
# pinned coordinates below are the classpath/implementation dependencies of
# the committed build.gradle.kts files; the gate fails when one loses its
# sha256 entry.
VERIFICATION_METADATA_REL = f"{GEN_REL}/gradle/verification-metadata.xml"
VERIFICATION_NAMESPACE = "https://schema.gradle.org/dependency-verification"
PINNED_GRADLE_DEPENDENCIES = (
    ("com.android.tools.build", "gradle", "9.5.3"),
    ("org.jetbrains.kotlin", "kotlin-gradle-plugin", "2.5.0"),
    ("androidx.webkit", "webkit", "1.14.0"),
    ("androidx.appcompat", "appcompat", "1.7.1"),
    ("androidx.activity", "activity-ktx", "1.10.1"),
    ("com.google.android.material", "material", "1.12.0"),
    ("androidx.lifecycle", "lifecycle-process", "2.10.0"),
)

ANDROID_NS = "http://schemas.android.com/apk/res/android"
A = f"{{{ANDROID_NS}}}"

# BE-93 (PLT-01, PLT-21, PLT-12; D-APK-6): the exact permission set the phone
# manifest declares, with the maxSdkVersion each one must carry (None = no
# cap). ACCESS_FINE_LOCATION stays uncapped because the scan is unfiltered
# (`ScanFilter::default()`, crates/sb-adapter-ble/src/radio.rs), so
# `neverForLocation` cannot be asserted (§8.11).
BE93_PERMISSIONS: dict[str, str | None] = {
    "android.permission.INTERNET": None,
    "android.permission.BLUETOOTH_SCAN": None,
    "android.permission.BLUETOOTH_CONNECT": None,
    "android.permission.BLUETOOTH": "30",
    "android.permission.BLUETOOTH_ADMIN": "30",
    "android.permission.ACCESS_FINE_LOCATION": None,
}
# BE-99 (PLT-22, PLT-12; D-APK-12 (1), (3), (5)): the recording foreground
# service's four permissions — POST_NOTIFICATIONS (API 33+ runtime permission,
# asked per BE-94/BE-100), FOREGROUND_SERVICE, FOREGROUND_SERVICE_CONNECTED_DEVICE
# (the one type's permission, API 34+) and WAKE_LOCK (the service's partial wake
# lock, BE-100) — beside the BE-93 set and no other.
BE99_PERMISSIONS: dict[str, str | None] = {
    "android.permission.POST_NOTIFICATIONS": None,
    "android.permission.FOREGROUND_SERVICE": None,
    "android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE": None,
    "android.permission.WAKE_LOCK": None,
}
# Cluster-Sync-MVP (CLU-01, PLT-20, plan §5.2/§6.3): the normal install-time
# ACCESS_NETWORK_STATE permission of
# `ConnectivityManager.getNetworkCapabilities(activeNetwork)` in
# `ClusterDiscovery.kt` — the link-class word (`wired` | `wifi` | `unknown`)
# of THIS DEVICE — and, since issue 459, ACCESS_LOCAL_NETWORK: starting with
# Android 17 (API 37) an app targeting API 37 may not register or browse with
# `NsdManager` nor open or accept a LAN socket without it (the NEARBY_DEVICES
# runtime permission the Setup screen's Bluetooth row asks from API 37 on).
# No MulticastLock is held (plan §7.3: built without it first), so no
# CHANGE_WIFI_MULTICAST_STATE and no ACCESS_WIFI_STATE appear.
CLUSTER_PERMISSIONS: dict[str, str | None] = {
    "android.permission.ACCESS_NETWORK_STATE": None,
    "android.permission.ACCESS_LOCAL_NETWORK": None,
}
EXPECTED_PERMISSIONS: dict[str, str | None] = {
    **BE93_PERMISSIONS,
    **BE99_PERMISSIONS,
    **CLUSTER_PERMISSIONS,
}
LAUNCHER_ACTIVITY = ".MainActivity"
# BE-99 (PLT-22; D-APK-12 (1)): the one <service> — one type, connectedDevice,
# not exported. The committed manifest declares the relative android:name
# `.RideRecordingService`; the manifest merger expands it to the fully
# qualified class `de.xy8000.statsbiker.RideRecordingService` in the built APK
# (the name the aapt2 xmltree assertion reads). In aapt2's `dump xmltree` the
# flags attribute prints as a numeric bitmask: Manifest.permission.
# FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE = 16 = 0x00000010; any second type
# (e.g. |dataSync, |health, |location) changes the value.
RIDE_SERVICE_NAME = ".RideRecordingService"
RIDE_SERVICE_CLASS = f"{APP_IDENTIFIER}.RideRecordingService"
RIDE_SERVICE_TYPE = "connectedDevice"
RIDE_SERVICE_TYPE_FLAG = "0x00000010"

# BE-93 (D-APK-6, Q54 = a): the keep rules btleplug's README names for its
# Android Java part (`com.nonpolynomial.**`) and the vendored jni-utils
# (`io.github.gedgygedgy.**`), so the `ble` build (BE-95) survives minification.
# Issue #434: the phone's own Kotlin `Probe` and `RideRecordingService` are
# called by Rust over JNI by class and method name too (`crates/sb-adapter-
# android/src/jni_bridge.rs`); without their keep rules R8 renamed every
# method and the whole Android probe was dead in the release APK of v0.1.20.
REQUIRED_KEEP_RULES = (
    "-keep class com.nonpolynomial.** { *; }",
    "-keep class io.github.gedgygedgy.** { *; }",
    "-keep class de.xy8000.statsbiker.Probe { *; }",
    "-keep class de.xy8000.statsbiker.RideRecordingService { *; }",
    "-keep class de.xy8000.statsbiker.ClusterDiscovery { *; }",
    # Issue #699: the live notification's quick-action receiver and its
    # `nativeAction` external fun (JNI symbol) plus the manifest name.
    "-keep class de.xy8000.statsbiker.RideActionReceiver { *; }",
)

# §8.11 ("the app does not record or use a position"): the app's own sources
# must never name a location API (BE-93).
LOCATION_API_TOKENS = ("LocationManager", "getLastKnownLocation")

# BE-95 (D-APK-6, Q54 = a): btleplug's own Android Java part, carried verbatim
# under `gen/android/app/src/main/java` from btleplug 0.13.5's
# `src/droidplug/java/src/main/java` (the pinned version in Cargo.lock): the
# `com.nonpolynomial.**` classes and the vendored `io.github.gedgygedgy.**`
# jni-utils. Gradle compiles them from the app module's default java source
# set; there is no second gradle module.
BTLEPLUG_JAVA_FILES = (
    "com/nonpolynomial/btleplug/android/impl/Adapter.java",
    "com/nonpolynomial/btleplug/android/impl/BluetoothException.java",
    "com/nonpolynomial/btleplug/android/impl/NoBluetoothAdapterException.java",
    "com/nonpolynomial/btleplug/android/impl/NoSuchCharacteristicException.java",
    "com/nonpolynomial/btleplug/android/impl/NotConnectedException.java",
    "com/nonpolynomial/btleplug/android/impl/Peripheral.java",
    "com/nonpolynomial/btleplug/android/impl/PermissionDeniedException.java",
    "com/nonpolynomial/btleplug/android/impl/ScanFilter.java",
    "com/nonpolynomial/btleplug/android/impl/UnexpectedCallbackException.java",
    "com/nonpolynomial/btleplug/android/impl/UnexpectedCharacteristicException.java",
    "io/github/gedgygedgy/rust/future/Future.java",
    "io/github/gedgygedgy/rust/future/FutureException.java",
    "io/github/gedgygedgy/rust/future/SimpleFuture.java",
    "io/github/gedgygedgy/rust/ops/FnAdapter.java",
    "io/github/gedgygedgy/rust/ops/FnBiFunction.java",
    "io/github/gedgygedgy/rust/ops/FnBiFunctionImpl.java",
    "io/github/gedgygedgy/rust/ops/FnFunction.java",
    "io/github/gedgygedgy/rust/ops/FnFunctionImpl.java",
    "io/github/gedgygedgy/rust/ops/FnRunnable.java",
    "io/github/gedgygedgy/rust/ops/FnRunnableImpl.java",
    "io/github/gedgygedgy/rust/panic/PanicException.java",
    "io/github/gedgygedgy/rust/stream/QueueStream.java",
    "io/github/gedgygedgy/rust/stream/Stream.java",
    "io/github/gedgygedgy/rust/stream/StreamPoll.java",
    "io/github/gedgygedgy/rust/task/PollResult.java",
    "io/github/gedgygedgy/rust/task/Waker.java",
    "io/github/gedgygedgy/rust/thread/LocalThreadChecker.java",
    "io/github/gedgygedgy/rust/thread/LocalThreadException.java",
)
JAVA_SOURCE_REL = f"{GEN_REL}/app/src/main/java"
PHONE_KOTLIN_REL = f"{JAVA_SOURCE_REL}/de/xy8000/statsbiker"
BLE_KT_REL = f"{PHONE_KOTLIN_REL}/Ble.kt"
# BE-96 (Q57 = b, D-APK-7): the Android credential store's JNI entry, called
# from `MainActivity.onCreate` with the application context.
SECRETS_KT_REL = f"{PHONE_KOTLIN_REL}/Secrets.kt"
MAIN_ACTIVITY_REL = f"{PHONE_KOTLIN_REL}/MainActivity.kt"
# BE-100 (PLT-22, D-APK-12): the recording foreground service class and the
# host-probe glue it extends (the notification state and the running activity
# the JNI bridge starts/stops the service from).
RIDE_SERVICE_KT_REL = f"{PHONE_KOTLIN_REL}/RideRecordingService.kt"
PROBE_KT_REL = f"{PHONE_KOTLIN_REL}/Probe.kt"
RIDE_SERVICE_DEX_CLASS = f"L{APP_IDENTIFIER.replace('.', '/')}/RideRecordingService;"

# Issue #699 (PLT-22, CLU-10): the live ride notification's Kotlin surface —
# the action receiver, the tap bridge object, the small icon and the
# application-level `attach` hook.
SB_APPLICATION_KT_REL = f"{PHONE_KOTLIN_REL}/SbApplication.kt"
RIDE_ACTION_RECEIVER_KT_REL = f"{PHONE_KOTLIN_REL}/RideActionReceiver.kt"
RIDE_OPEN_KT_REL = f"{PHONE_KOTLIN_REL}/RideOpen.kt"
RIDE_STAT_ICON_REL = f"{GEN_REL}/app/src/main/res/drawable/ic_stat_ride.xml"
RIDE_ACTION_RECEIVER_NAME = ".RideActionReceiver"
RIDE_ACTION_RECEIVER_CLASS = f"{APP_IDENTIFIER}.RideActionReceiver"
RIDE_ACTION_RECEIVER_DEX_CLASS = f"L{APP_IDENTIFIER.replace('.', '/')}/RideActionReceiver;"

# The live-notification tokens RideRecordingService.kt must carry (#699): the
# pinned JNI statics, the plain mirror notification id, the InboxStyle /
# visibility / tap / action builder calls and the receiver hook.
LIVE_NOTIFICATION_SERVICE_TOKENS = (
    ("showLive", "the showLive(payload) JNI static (issue #699)"),
    ("clearLive", "the clearLive(role) JNI static (issue #699)"),
    ("configureChannel", "the configureChannel(name, description) JNI static (issue #699)"),
    ("fun attach(context: Context)", "the attach(context) app-context hook (issue #699)"),
    ("NOTIFICATION_ID_MIRROR", "the plain mirror notification id constant (issue #699)"),
    ("4202", "the mirror notification id 4202 (issue #699)"),
    ("RideActionReceiver", "the action receiver the PendingIntents target (issue #699)"),
    ("InboxStyle", "the NotificationCompat.InboxStyle expanded lines (issue #699)"),
    ("setContentIntent", "the content intent tap (issue #699)"),
    ("setVisibility", "the builder visibility (issue #699)"),
    ("VISIBILITY_PUBLIC", "lock-screen VISIBILITY_PUBLIC (issue #699)"),
    ("ic_stat_ride", "the monochrome small icon ic_stat_ride (issue #699)"),
    ("ACTION_OPEN_RIDE", "the OPEN_RIDE tap action (issue #699)"),
    ("RideActionReceiver.INTENT_PAUSE", "the Pause broadcast intent (issue #699)"),
    ("RideActionReceiver.INTENT_RESUME", "the Resume broadcast intent (issue #699)"),
)
# The old inline ride copy is gone: the Rust renderer owns every string (#699).
LIVE_NOTIFICATION_SERVICE_FORBIDDEN = (
    "RIDE_SENTENCE",
    "Recording ride",
    "Ride paused",
    "Ride recording",
)
RIDE_ACTION_RECEIVER_TOKENS = (
    ("RideActionReceiver", "the RideActionReceiver class (issue #699)"),
    ("BroadcastReceiver", "the BroadcastReceiver base (issue #699)"),
    ("onReceive", "the onReceive entry (issue #699)"),
    ("nativeAction", "the nativeAction(action) external fun (issue #699)"),
    ("INTENT_PAUSE", "the Pause intent action (issue #699)"),
    ("INTENT_RESUME", "the Resume intent action (issue #699)"),
    ("de.xy8000.statsbiker.action.PAUSE", "the action.PAUSE intent action word (issue #699)"),
    ("de.xy8000.statsbiker.action.RESUME", "the action.RESUME intent action word (issue #699)"),
)
RIDE_OPEN_KT_TOKENS = (
    ("sb-open-ride", "the warm-tap DOM event sb-open-ride (issue #699)"),
    ("ACTION_OPEN_RIDE", "the OPEN_RIDE tap action read (issue #699)"),
    ("JavascriptInterface", "the @JavascriptInterface boot read (issue #699)"),
    ("addJavascriptInterface", "the __sbRideOpen JS interface registration (issue #699)"),
    ("__sbRideOpen", "the window.__sbRideOpen interface name (issue #699)"),
)
LIVE_NOTIFICATION_ACTIVITY_TOKENS = (
    ("RideOpen.onIntent(intent)", "RideOpen.onIntent(intent) in onCreate (issue #699)"),
    ("override fun onNewIntent(intent: Intent)", "the onNewIntent override (issue #699)"),
    ("RideOpen.onNewIntent(intent)", "RideOpen.onNewIntent(intent) in onNewIntent (issue #699)"),
    ("RideOpen.onWebViewCreate(webView)", "RideOpen.onWebViewCreate(webView) (issue #699)"),
    ("RideOpen.detach()", "RideOpen.detach() in onDestroy (issue #699)"),
)
LIVE_NOTIFICATION_APP_TOKENS = (
    ("RideRecordingService.attach(applicationContext)", "RideRecordingService.attach(applicationContext) in SbApplication.onCreate (issue #699)"),
)
RIDE_OPEN_BRIDGE_KEEP = "-keepclassmembers class de.xy8000.statsbiker.RideOpen$Bridge"
# The service source contract of BE-100 (the mechanism tokens of D-APK-12):
# the ServiceCompat promotion with the connectedDevice type, the low-importance
# channel and persistent ride-state notification, the partial wake lock with
# its tag, START_NOT_STICKY and the Bluetooth prerequisite.
RIDE_SERVICE_TOKENS = (
    ("ServiceCompat.startForeground", "the ServiceCompat.startForeground promotion (BE-100)"),
    (
        "FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE",
        "the connectedDevice foreground service type (BE-100, D-APK-12 (1))",
    ),
    ("NotificationChannel", "the notification channel (BE-100, API 26+)"),
    ("IMPORTANCE_LOW", "the notification channel importance LOW (BE-100)"),
    ("PRIORITY_LOW", "the notification priority LOW (BE-100)"),
    ("setOngoing(true)", "the persistent notification (BE-100)"),
    ("PARTIAL_WAKE_LOCK", "the partial wake lock (BE-100, D-APK-12 (3))"),
    (
        '"StatsBiker::background"',
        "the wake-lock tag StatsBiker::background (BE-100, issue #694)",
    ),
    ("START_NOT_STICKY", "START_NOT_STICKY (BE-100, D-APK-12 (6))"),
    ("BLUETOOTH_CONNECT", "the BLUETOOTH_CONNECT runtime prerequisite (BE-100)"),
    ("BLUETOOTH_SCAN", "the BLUETOOTH_SCAN runtime prerequisite (BE-100)"),
    ("canPromote", "the connectedDevice prerequisite refusal (BE-100, D-APK-12 (2))"),
    ("stopForeground", "the notification removal on stop (BE-100)"),
    ("applyState", "the one JNI role entry applyState(ride, cluster) (BE-100, issue #694)"),
    ("cluster_sync", "the cluster_sync notification channel (issue #694, CLU-21)"),
    ("Cluster sync running", "the cluster notification title (issue #694, CLU-21)"),
    (
        "Cluster sync is running while the app is minimised",
        "the cluster notification sentence (issue #694, CLU-21, §8.11)",
    ),
    ("Probe.currentActivity", "the running-activity accessor the promotion starts from (BE-100)"),
    (
        "startForegroundService",
        "the foreground-service promotion from the running activity (BE-100, issue #694)",
    ),
)
# The probe glue BE-100 extends: NotificationManagerCompat.areNotificationsEnabled
# is the notifications state the probe reports, and the service bridge starts
# from the running activity.
PROBE_KT_TOKENS = (
    ("notificationsEnabled", "Probe.notificationsEnabled() (BE-100)"),
    ("NotificationManagerCompat", "NotificationManagerCompat (BE-100, §8.11)"),
    ("areNotificationsEnabled", "areNotificationsEnabled() (BE-100, §8.11)"),
    ("currentActivity", "Probe.currentActivity() (BE-100)"),
)
# BE-101 (PLT-22, D-APK-12 (4)): the screen-awake flag on the running
# activity's window — Probe.setScreenAwake(awake) sets or clears
# WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON (never in a service; nothing
# cleared on background).
SCREEN_AWAKE_KT_TOKENS = (
    ("setScreenAwake", "Probe.setScreenAwake(awake) (BE-101)"),
    (
        "FLAG_KEEP_SCREEN_ON",
        "WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON (BE-101, D-APK-12 (4))",
    ),
    ("WindowManager.LayoutParams", "WindowManager.LayoutParams (BE-101)"),
    ("addFlags", "window.addFlags (BE-101)"),
    ("clearFlags", "window.clearFlags (BE-101)"),
)
# BE-103 (DATA-01, DEV-06, PLT-22, D-APK-12 (6)): the recording service is
# never restarted by the system — it returns START_NOT_STICKY (BE-100's token)
# and must never carry START_STICKY: a system-restarted service would post a
# phantom notification and start an empty ride; the killed ride is reopened by
# the app's own startup recovery (`recover_unfinished_ride`,
# `GapCause::AppRestart`, BE-27).
RIDE_SERVICE_STICKY_FORBIDDEN = "START_STICKY"

# BE-104 (PLT-22, DEV-06, D-APK-12 (7)): the OS suspension signal the Kotlin
# `Radio` object reports over JNI (`nativeSignal(signal, awayMs)`) and the
# activity forwards to it.
RADIO_KT_REL = f"{PHONE_KOTLIN_REL}/Radio.kt"
# The adapter-state and lifecycle tokens of `Radio.kt`: the Bluetooth state
# broadcast (`ACTION_STATE_CHANGED`, `EXTRA_STATE`, `STATE_OFF`,
# `STATE_TURNING_OFF`, `STATE_ON`), the activity lifecycle (`onStop`,
# `onResume`, `elapsedRealtime` for the away window) and the JNI entry.
RADIO_KT_TOKENS = (
    ("ACTION_STATE_CHANGED", "the BluetoothAdapter.ACTION_STATE_CHANGED receiver (BE-104)"),
    ("EXTRA_STATE", "BluetoothAdapter.EXTRA_STATE (BE-104)"),
    ("STATE_OFF", "BluetoothAdapter.STATE_OFF → suspended (BE-104, PLT-22)"),
    (
        "STATE_TURNING_OFF",
        "BluetoothAdapter.STATE_TURNING_OFF → suspended (BE-104, PLT-22)",
    ),
    ("STATE_ON", "BluetoothAdapter.STATE_ON → resumed (BE-104, PLT-22)"),
    ("onStop", "the activity onStop lifecycle hook (BE-104)"),
    ("onResume", "the activity onResume lifecycle hook (BE-104)"),
    ("elapsedRealtime", "SystemClock.elapsedRealtime for the away window (BE-104)"),
    ("nativeSignal", "Radio.nativeSignal(signal, awayMs) (BE-104)"),
)
# The MainActivity hook points that wire the signal into the activity: the
# receiver registration on the application context and the lifecycle
# forwarders.
RADIO_ACTIVITY_TOKENS = (
    ("Radio.attach(applicationContext)", "Radio.attach(applicationContext) in MainActivity.onCreate (BE-104)"),
    ("Radio.onStop()", "Radio.onStop() in MainActivity.onStop (BE-104)"),
    ("Radio.onResume()", "Radio.onResume() in MainActivity.onResume (BE-104)"),
)

# Cluster-Sync-MVP (CLU-01, PLT-20, plan §5.2): the Android NSD discovery
# bridge — the platform `NsdManager` behind the same `ClusterDiscoveryPort` as
# the desktop `mdns-sd` (`sb-adapter-android/src/cluster.rs` +
# `ClusterDiscovery.kt`). No hand-written mDNS parser (PLT-20).
CLUSTER_KT_REL = f"{PHONE_KOTLIN_REL}/ClusterDiscovery.kt"
CLUSTER_DEX_CLASS = f"L{APP_IDENTIFIER.replace('.', '/')}/ClusterDiscovery;"
CLUSTER_KT_TOKENS = (
    ("android.net.nsd.NsdManager", "the platform NsdManager (PLT-20)"),
    ("registerService", "registerService of the advert (CLU-01)"),
    ("discoverServices", "discoverServices on the same service type (CLU-01)"),
    ("resolveService", "resolveService of a found service (CLU-01)"),
    ("_statsbiker._tcp.", "the _statsbiker._tcp. service type (plan §5.2)"),
    ("setAttribute", "the TXT attributes id/name/platform/proto/data/transport (plan §5.2)"),
    ("onServiceFound", "the onServiceFound callback (CLU-01)"),
    ("onServiceLost", "the onServiceLost callback (CLU-01: <= 3 s disappear)"),
    ("ConnectivityManager", "the link-class read of THIS DEVICE (CLU-01)"),
    ("TRANSPORT_WIFI", "the wifi link-class word (CLU-01)"),
    ("TRANSPORT_ETHERNET", "the wired link-class word (CLU-01)"),
    ("Build.MODEL", "the device model as the initial device name (plan §2 item 1)"),
    (
        "ACCESS_LOCAL_NETWORK",
        "the local-network permission gate of Android 17 / API 37 (issue 459)",
    ),
    (
        "ContextCompat.getMainExecutor",
        "the API 34+ Executor overloads of registerService/discoverServices (issue 459)",
    ),
    (
        "onRegistrationFailed",
        "the asynchronous registration refusal whose error code the answer carries (issue 459)",
    ),
)
CLUSTER_ACTIVITY_TOKENS = (
    (
        "ClusterDiscovery.attach(applicationContext)",
        "ClusterDiscovery.attach(applicationContext) in MainActivity.onCreate (CLU-01)",
    ),
)

# Issue 430 (card t_395e53df) + issue 457 (card t_fd19118f): the edge-to-edge
# WindowInsets bridge — the decor view's system-bar and display-cutout insets
# become the Android source variables `--sb-android-inset-top` /
# `--sb-android-inset-bottom` of the UI contract (`ui/README.md`,
# `ui/src/theme/base.css`, which binds `--sb-inset-top` / `--sb-inset-bottom`
# to `max(env(), var(--sb-android-inset-*))`). Android WebView before M144
# reports `env(safe-area-inset-*)` as 0 px unless fullscreen
# (ionic-team/capacitor#8651, tauri-apps/tauri#14240), so the insets come from
# Android — pulled through a JS interface + value-independent document-start
# script (issue 457: the first document raced the value-baked script) and
# pushed on every later inset change.
SAFE_AREA_KT_REL = f"{PHONE_KOTLIN_REL}/SafeArea.kt"
# The bridge tokens of `SafeArea.kt`: the insets listener on the decor view,
# both inset types, the two Android source variable names, the inline
# setProperty writes through evaluateJavascript, the JS interface and the
# document-start registration (issue 430, issue 457).
SAFE_AREA_KT_TOKENS = (
    (
        "setOnApplyWindowInsetsListener",
        "ViewCompat.setOnApplyWindowInsetsListener on the decor view (issue 430)",
    ),
    (
        "activity.window.decorView",
        "the insets listener target — activity.window.decorView (issue 457)",
    ),
    (
        "WindowInsetsCompat.Type.systemBars()",
        "WindowInsetsCompat.Type.systemBars() (issue 430)",
    ),
    (
        "WindowInsetsCompat.Type.displayCutout()",
        "WindowInsetsCompat.Type.displayCutout() (issue 430)",
    ),
    (
        "--sb-android-inset-top",
        "the --sb-android-inset-top CSS variable of the UI contract (issue 457)",
    ),
    (
        "--sb-android-inset-bottom",
        "the --sb-android-inset-bottom CSS variable of the UI contract (issue 457)",
    ),
    (
        "style.setProperty",
        "the inline custom property write on <html> (issue 430)",
    ),
    ("evaluateJavascript", "WebView.evaluateJavascript (issue 430)"),
    (
        "addDocumentStartJavaScript",
        "WebViewCompat.addDocumentStartJavaScript for the next page load (issue 430)",
    ),
    (
        "@JavascriptInterface",
        "the @JavascriptInterface bridge methods (issue 457)",
    ),
    (
        "addJavascriptInterface",
        "WebView.addJavascriptInterface — window.__sbSafeArea (issue 457)",
    ),
    (
        "removeJavascriptInterface",
        "WebView.removeJavascriptInterface in detach (issue 457)",
    ),
    (
        "StatsBikerSafeArea",
        "the StatsBikerSafeArea logcat diagnostics tag (issue 457)",
    ),
)
# The MainActivity hook points that wire the bridge into the activity: the
# listener attachment, the WebView hook and the onDestroy cleanup.
SAFE_AREA_ACTIVITY_TOKENS = (
    ("SafeArea.attach(this)", "SafeArea.attach(this) in MainActivity.onCreate (issue 430)"),
    (
        "enableEdgeToEdge()",
        "enableEdgeToEdge() in MainActivity.onCreate after super.onCreate (issue 430, issue 457)",
    ),
    (
        "override fun onWebViewCreate(webView: WebView)",
        "MainActivity.onWebViewCreate(webView) overriding the wry hook (issue 430)",
    ),
    (
        "SafeArea.onWebViewCreate(webView)",
        "SafeArea.onWebViewCreate(webView) in MainActivity.onWebViewCreate (issue 430)",
    ),
    ("SafeArea.detach()", "SafeArea.detach() in MainActivity.onDestroy (issue 430)"),
)

BLE_CHECK_COMMAND = (
    "cargo check -p sb-shell-phone --features ble "
    "--target aarch64-linux-android --locked"
)

# BE-95: the deterministic assertions on the built APK's bytes (dex string pool
# and archive listing) — not a log line.
BTLEPLUG_DEX_CLASSES = (
    "Lcom/nonpolynomial/btleplug/android/impl/Adapter;",
    "Lcom/nonpolynomial/btleplug/android/impl/Peripheral;",
    "Lio/github/gedgygedgy/rust/ops/FnAdapter;",
    "Lio/github/gedgygedgy/rust/stream/Stream;",
)
NATIVE_LIBRARY = "lib/arm64-v8a/libsb_shell_phone_lib.so"


