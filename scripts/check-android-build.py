#!/usr/bin/env python3
"""Android build gate for the phone shell (PLT-01, BE-91/BE-92, D-APK-4, D-APK-5, Q55 = c).

The container has no Android SDK/NDK/JDK and cannot build an APK; this gate
reads the phone configuration, the workflows and the git tree as text and
fails when:

  1. `apps/phone/src-tauri/tauri.conf.json` no longer points `frontendDist`
     at `ui/dist`, or `devUrl` / `beforeDevCommand` / `beforeBuildCommand`
     drift from the `ui/` dev server and build;
  2. the phone config loses the Q55 = c identifier `de.xy8000.statsbiker`
     (`StatsBiker`), `app.withGlobalTauri: true`, `bundle.active: false`,
     `bundle.android.minSdkVersion: 24`, `bundle.android.autoIncrementVersionCode:
     false`, `build.features: ["shell"]` or gains a `version` of its own
     (D-APK-5: the one version source is Cargo.toml);
  3. the `android (apk, aarch64)` job of `platforms.yml` drops a required
     step: JDK 17 (Temurin), the Android SDK command-line tools + sdkmanager
     with `platform-tools`, the `platforms;android-...` and `build-tools;...`
     packages, NDK r27d with `NDK_HOME`, the `aarch64-linux-android` Rust
     target, node 24 + `ui/dist`, `cargo install --locked tauri-cli --version
     '^2'`, the assertion of the committed `gen/android` tree, `scripts/
     android-version.py --write .../gen/android/app/tauri.properties` before
     the build, the release-signing step (BE-97, D-APK-8: the keystore
     decoded from `ANDROID_KEY_BASE64` into `$RUNNER_TEMP/keystore.jks`,
     `gen/android/keystore.properties` written with `keyAlias`, `password`,
     `storeFile` from `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD`, the tag
     guard, the unsigned PR/main notice), `tauri android build --apk --target
     aarch64 --features shell,ble --ci` (the radio APK, BE-95 — never
     `shell,sim`), the `aapt2 dump badging` assertions (package name,
     versionName, versionCode, minSdkVersion 24), the `aapt2 dump
     permissions`/badging permission and optional-BLE-feature assertions
     (BE-93), the `aapt2 dump xmltree --file AndroidManifest.xml` assertion that
     the built APK carries exactly one `<service>` (`.RideRecordingService`,
     `foregroundServiceType` connectedDevice, `exported="false"`) and the four
     recording foreground-service permissions (BE-99), the deterministic dex assertion that the btleplug Java classes
     (`com.nonpolynomial.**`, `io.github.gedgygedgy.**`) are in the APK and
     the native library `lib/arm64-v8a/libsb_shell_phone_lib.so` is packaged
     (BE-95), the `apksigner verify --print-certs --verbose` signer assertion
     against the repository variable `ANDROID_CERT_SHA256` (BE-97), the
     cleanup of `keystore.properties` and the decoded keystore, and the APK
     artifact upload (`statsbiker-<v>-android-arm64-v8a.apk`); the job **never
     generates** the project (no `cargo tauri android init`, no
     `android-generated-project` artifact — BE-92); the workflow references
     `secrets.` for exactly the three signing secrets and no other secret
     (`ANDROID_CERT_SHA256` is a repository **variable**);
  4. the phone drops out of the `shell` matrix of `architecture.yml` or the
     `android (check)` job of `platforms.yml`, or the `design` job of
     `ci.yml` stops running `scripts/android-version.py --self-test` and
     `scripts/check-android-build.py` (+ `--self-test`);
  5. `gen/android` is not tracked (requirements §15: the generated project is
     source, committed from the BE-91 run's `android-generated-project`
     artifact — BE-92) or loses one of the project files (manifest,
     `build.gradle.kts`, the gradle wrapper, `MainActivity.kt`, resources,
     `buildSrc`), or tracked files under it include build outputs (`build/`,
     `.gradle/`, `jniLibs`, `local.properties`, `tauri.properties`, generated
     Gradle scripts, `proguard-tauri.pro`, the CLI-generated Kotlin glue);
  6. the root `.gitignore` or `gen/android/.gitignore` shadows `gen/android`
     (requirements §15: the generated project is source) or stops ignoring
     its build outputs (`app/build/`, `buildSrc/build/`, `.gradle/`,
     `local.properties`, `tauri.properties`), or stops ignoring signing key
     material (`keystore.properties`, `*.jks`, `*.keystore`, `*.idsig` —
     BE-97, plan §2.3 item 12);
  7. a signing key material file is tracked anywhere: `*.jks`, `*.keystore`,
     `keystore.properties`, `*.idsig` (plan §2.3 item 12 — no secret anywhere);
  8. the Android manifest of `gen/android` drops a permission BE-93/BE-99
     declares (BE-93's Bluetooth/location set — `BLUETOOTH_SCAN`,
     `BLUETOOTH_CONNECT`, the uncapped `ACCESS_FINE_LOCATION`, the legacy
     `BLUETOOTH`/`BLUETOOTH_ADMIN` capped at API 30, alongside `INTERNET` —
     and BE-99's recording foreground-service set — `POST_NOTIFICATIONS`,
     `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_CONNECTED_DEVICE`,
     `WAKE_LOCK`), declares any other permission, drops the optional
     `android.hardware.bluetooth_le` feature (`required="false"` — the app
     stays installable on a device without a radio, PLT-12), asserts
     `usesPermissionFlags` such as `neverForLocation` (the scan is unfiltered:
     `ScanFilter::default()`), loses or alters the one
     `<service android:name=".RideRecordingService"
     android:foregroundServiceType="connectedDevice"
     android:exported="false" />` (BE-99, PLT-22, D-APK-12 (1): one type
     `connectedDevice`, the `health`/`dataSync`/`location` types rejected),
     declares a second `<service>` or a `<receiver>`, or exports any component
     other than the generated launcher activity;
  9. `gen/android/app/proguard-rules.pro` loses one of its keep rules — the two
     btleplug rules the crate's README names (`com.nonpolynomial.**`,
     `io.github.gedgygedgy.**` — D-APK-6, Q54 = a) or the phone's own
     JNI-reached classes (`de.xy8000.statsbiker.Probe`,
     `de.xy8000.statsbiker.RideRecordingService` — #434: R8 renamed all eleven
     JNI method names in the release APK of v0.1.20) — or the phone app's own
     sources name a location API (`LocationManager`, `getLastKnownLocation` —
     the app records no position, §8.11);
 10. the `android (apk)` job stops asserting the permissions and the optional
     BLE feature with `aapt2 dump permissions`/`dump badging` on the built APK;
 11. BE-95 (D-APK-6, Q54 = a): `gen/android` loses btleplug's carried Java
     sources (`com.nonpolynomial.btleplug.android.impl.*` and the vendored
     `io.github.gedgygedgy.rust.*` at the pinned btleplug 0.13.5) or `Ble.kt`,
     `MainActivity.onCreate` stops calling `Ble.init()` after
     `super.onCreate` (on the Java thread whose context class loader sees the
     app's classes) before `Probe.attach`, `Ble.kt` loses the `nativeInit`
     external or the class-loader line, or the `android (check)` job loses
     `cargo check -p sb-shell-phone --features ble --target
     aarch64-linux-android --locked`;
 12. BE-96 (Q57 = b, D-APK-7): `gen/android` loses `Secrets.kt` (the JNI
     entry of the Android credential store: `external fun
     nativeInit(context: Context)`, application context hand-over) or
     `MainActivity.onCreate` stops calling
     `Secrets.init(applicationContext)` after `super.onCreate`, or the
     `android (apk)` job drops the `test -f` assertion of `Secrets.kt`;
 13. BE-97 (D-APK-8, Q53 = a): `gen/android/app/build.gradle.kts` loses the
     release signing config (Tauri "Android Code Signing": `signingConfigs {
     create("release") { … } }` loading `rootProject.file("keystore.properties")`
     with `keyAlias`, `keyPassword`, `storeFile`, `storePassword`, and
     `buildTypes { getByName("release") { signingConfig = … } }`) or makes it
     unconditional (a PR/main run without the secrets must build unsigned);
     the workflow's `secrets.` references are anything but the three signing
     secrets; the signer assertion is missing or a secret is echoed;
 14. BE-98 (PLT-01, CAP-07 AC1, D-APK-8, NFR-64): `release.yml` loses the
     `android` job (needs `version`, the run condition of `build` at the tag,
     `release-version.py check --tag` + `export-version.py --check`, python
     3.12, JDK 17 + Android SDK + NDK r27d + the `aarch64-linux-android` rust
     target, node 24 + `ui/dist`, `cargo install --locked tauri-cli --version
     '^2'`, the committed `gen/android` tree assertion, `scripts/
     android-version.py --write`, the keystore from the three GitHub Secrets —
     required, never unsigned — `cargo tauri android build --apk --target
     aarch64 --features shell,ble --ci`, the `aapt2 dump badging` assertions
     with the TAG's versionName, the `apksigner verify --print-certs` signer
     assertion against `ANDROID_CERT_SHA256`, the
     `dist/statsbiker-<v>-android-arm64-v8a.apk` + `.sha256` packaging and the
     `release-assets-android` upload, all verified before the upload), or the
     `release` job drops the android dependency / the android asset download /
     `dist/*.apk` in the published file list, or the laptop's release path
     (`build`: the plain-cargo laptop build, the AppImage step, the
     tarball/AppImage checksums and the `release-assets` upload) was changed;
     or `docs/planning/android-apk-plan.md` §7 loses the operator's device
     acceptance checklist (step 6);
 15. BE-99 (PLT-22, PLT-12, D-APK-12 (1)/(3)/(5)): the `android (apk, aarch64)`
     job stops asserting the four recording foreground-service permissions with
     `aapt2 dump permissions` (`POST_NOTIFICATIONS`, `FOREGROUND_SERVICE`,
     `FOREGROUND_SERVICE_CONNECTED_DEVICE`, `WAKE_LOCK`) or loses the
     `aapt2 dump xmltree --file AndroidManifest.xml` assertions: exactly one
     `<service>`, `.RideRecordingService`, `foregroundServiceType` =
     connectedDevice (the flags bitmask 0x00000010), `android:exported` = false;
 16. BE-100 (PLT-22, PLT-21, PLT-12, §8.11, D-APK-12): `gen/android` loses
     `RideRecordingService.kt` (the recording foreground service class) or its
     contract tokens — `ServiceCompat.startForeground`,
     `FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE`, `NotificationChannel`,
     `IMPORTANCE_LOW`, `PRIORITY_LOW`, `setOngoing(true)`, `PARTIAL_WAKE_LOCK`,
     the `"StatsBiker::ride"` wake-lock tag, `START_NOT_STICKY`,
     `BLUETOOTH_CONNECT`/`BLUETOOTH_SCAN` prerequisite, `canPromote`,
     `stopForeground` — or `Probe.kt` loses the notifications probe
     (`NotificationManagerCompat.areNotificationsEnabled()`,
     `notificationsEnabled`) or the running-activity accessor
     (`currentActivity`) the JNI bridge uses; or the `android (apk, aarch64)`
     job drops the `RideRecordingService.kt` committed-tree assertion or the
     built APK's dex assertion `Lde/xy8000/statsbiker/RideRecordingService;`;
 17. BE-101 (PLT-22, D-APK-12 (4)): `Probe.kt` loses the screen-awake JNI
     glue — `setScreenAwake`, `FLAG_KEEP_SCREEN_ON`,
     `WindowManager.LayoutParams`, `addFlags`, `clearFlags` — the window flag
     that keeps the display awake while the workout screen is visible (set in
     the activity, never in a service; nothing cleared on background);
 18. BE-103 (DATA-01, DEV-06, PLT-22, D-APK-12 (6)): `RideRecordingService.kt`
     carries `START_STICKY` — the service must return `START_NOT_STICKY` so a
     system-initiated kill neither leaves a zombie service that posts a
     phantom notification nor starts an empty ride; the killed ride is
     reopened by the app's own startup recovery (`recover_unfinished_ride`,
     `GapCause::AppRestart`, BE-27); `--self-test` plants `START_STICKY` in
     place of `START_NOT_STICKY`;
 19. BE-104 (PLT-22, DEV-06, D-APK-12 (7)): `gen/android` loses `Radio.kt`
     (the OS suspension signal — the `BluetoothAdapter.ACTION_STATE_CHANGED`
     receiver with `EXTRA_STATE` and `STATE_OFF`/`STATE_TURNING_OFF` →
     suspended, `STATE_ON` → resumed, and the `onStop`/`onResume` activity
     lifecycle with `elapsedRealtime` → `awayMs`, all through `nativeSignal`)
     or its contract tokens, or `MainActivity.kt` stops calling
     `Radio.attach(applicationContext)` / forwarding `onStop` → `Radio.onStop()`
     and `onResume` → `Radio.onResume()`; or the `android (apk, aarch64)` job
     drops the committed-tree assertion of `Radio.kt`;
 20. Issue 430 + issue 457 (edge-to-edge safe area, targetSdk 37): `gen/android`
     loses `SafeArea.kt` (the WindowInsets bridge — `ViewCompat.setOnApplyWindowInsetsListener`
     on `activity.window.decorView`, `WindowInsetsCompat.Type.systemBars()` and
     `displayCutout()`, the Android source variables `--sb-android-inset-top` /
     `--sb-android-inset-bottom` written with `style.setProperty(...)` through
     `evaluateJavascript`, the `@JavascriptInterface` insets bridge
     (`addJavascriptInterface` / `removeJavascriptInterface`) and the
     value-independent `addDocumentStartJavaScript` pull, the `StatsBikerSafeArea`
     diagnostics tag), binds the listener back to `android.R.id.content`, or its
     contract tokens, or `MainActivity.kt` stops calling `SafeArea.attach(this)`
     after `enableEdgeToEdge()`, calls `enableEdgeToEdge()` before
     `super.onCreate(...)`, stops overriding `onWebViewCreate(webView: WebView)`
     to forward `SafeArea.onWebViewCreate(webView)`, or calls `SafeArea.detach()`
     in `onDestroy()`; or the `android (apk, aarch64)` job drops the
     committed-tree assertion of `SafeArea.kt`;
 21. 16 KB page size (Android 15 QPR+ / 16): `scripts/apk_launch_test.py` is
     gone, or `.cargo/config.toml` loses the
     `[target.aarch64-linux-android]` table with
     `rustflags` with `-Wl,-z,max-page-size=16384` and
     `-Wl,-z,common-page-size=16384` (NDK r27d links
     4 KB-aligned by default; a 4 KB `PT_LOAD` does not load on a 16 KB device
     — the v0.1.18 APK died in `dlopen` before the first frame), or the
     `android (apk, aarch64)` job of `platforms.yml` drops the launch-invariant
     step on `$RUNNER_TEMP/$APK_ASSET` (after the build and the signer
     assertion, before the artifact upload), or `release.yml`'s `android` job
     drops it on the packaged `dist/statsbiker-<v>-android-arm64-v8a.apk`
     (after packaging, before the upload), or the `design` job of `ci.yml`
     stops running `scripts/apk_launch_test.py --self-test`;
 22. text:S8569 (SonarCloud VULNERABILITY, predictable dependency versions):
     `apps/phone/src-tauri/gen/android/gradle/verification-metadata.xml` is
     missing or untracked, is not well-formed Gradle dependency-verification
     XML, carries no `<components>` entries, has a component without a
     64-hex `<sha256>` checksum, trusts every artifact through a blanket
     `<trusted-artifacts>` list, or loses the pinned AGP (9.5.2), Kotlin
     plugin (2.2.10) or AndroidX/Material component the
     `gen/android/app/build.gradle.kts` declares; the file was produced by a
     real Gradle run (`--write-verification-metadata sha256
     assembleUniversalRelease` inside the `android (apk, aarch64)` job) so
     Gradle verifies every dependency's checksum on the next build; or the
     `android (apk, aarch64)` job of `platforms.yml` or the `android` job of
     `release.yml` drops the `test -f` assertion of the metadata file;

    python3 scripts/check-android-build.py
    python3 scripts/check-android-build.py --self-test
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
SRC_TAURI_REL = "apps/phone/src-tauri"
CONF = ROOT / SRC_TAURI_REL / "tauri.conf.json"
GEN_REL = f"{SRC_TAURI_REL}/gen/android"
MANIFEST_REL = f"{GEN_REL}/app/src/main/AndroidManifest.xml"
PROGUARD_REL = f"{GEN_REL}/app/proguard-rules.pro"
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
    ("com.android.tools.build", "gradle", "9.5.2"),
    ("org.jetbrains.kotlin", "kotlin-gradle-plugin", "2.2.10"),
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
    ('"StatsBiker::ride"', "the wake-lock tag StatsBiker::ride (BE-100)"),
    ("START_NOT_STICKY", "START_NOT_STICKY (BE-100, D-APK-12 (6))"),
    ("BLUETOOTH_CONNECT", "the BLUETOOTH_CONNECT runtime prerequisite (BE-100)"),
    ("BLUETOOTH_SCAN", "the BLUETOOTH_SCAN runtime prerequisite (BE-100)"),
    ("canPromote", "the connectedDevice prerequisite refusal (BE-100, D-APK-12 (2))"),
    ("stopForeground", "the notification removal on stop (BE-100)"),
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


def job_block(workflow: str, job: str) -> str | None:
    """Return the indented body of one top-level job in a GitHub workflow."""
    match = re.search(rf"(?m)^  {re.escape(job)}:\s*$", workflow)
    if match is None:
        return None
    rest = workflow[match.end() :]
    nxt = re.search(r"(?m)^  [A-Za-z0-9_-]+:\s*$", rest)
    return rest[: nxt.start()] if nxt else rest


def resolve_from_src_tauri(rel: str) -> str:
    """Resolve a path relative to `apps/phone/src-tauri` against the repo root."""
    joined = os.path.normpath(os.path.join(SRC_TAURI_REL, rel))
    return joined.replace(os.sep, "/")


def hook(value: Any, name: str, errors: list[str]) -> tuple[str, str | None]:
    if isinstance(value, str):
        return value, None
    if isinstance(value, dict) and isinstance(value.get("script"), str):
        cwd = value.get("cwd")
        if cwd is not None and not isinstance(cwd, str):
            errors.append(f"tauri.conf.json: build.{name}.cwd must be a string")
            cwd = None
        return value["script"], cwd
    errors.append(f"tauri.conf.json: build.{name} must be a script string or {{script, cwd}}")
    return "", None


def check_config(conf: dict[str, Any], errors: list[str]) -> None:
    build = conf.get("build")
    if not isinstance(build, dict):
        errors.append("tauri.conf.json: missing build object")
        return

    frontend_dist = build.get("frontendDist")
    if frontend_dist != FRONTEND_DIST:
        errors.append(
            f"tauri.conf.json: build.frontendDist must be {FRONTEND_DIST!r} "
            f"(the one ui/dist bundle), got {frontend_dist!r}"
        )
    if isinstance(frontend_dist, str) and resolve_from_src_tauri(frontend_dist) != "ui/dist":
        errors.append(
            f"tauri.conf.json: build.frontendDist {frontend_dist!r} does not resolve "
            "to ui/dist from apps/phone/src-tauri"
        )

    if build.get("devUrl") != DEV_URL:
        errors.append(
            f"tauri.conf.json: build.devUrl must be {DEV_URL!r}, got {build.get('devUrl')!r}"
        )

    dev_script, dev_cwd = hook(build.get("beforeDevCommand"), "beforeDevCommand", errors)
    if "npm run dev" not in dev_script:
        errors.append("tauri.conf.json: build.beforeDevCommand must run `npm run dev`")
    if dev_cwd is None or resolve_from_src_tauri(dev_cwd) != "ui":
        errors.append(
            "tauri.conf.json: build.beforeDevCommand.cwd must resolve to ui from "
            f"apps/phone/src-tauri, got {dev_cwd!r}"
        )

    build_script, build_cwd = hook(build.get("beforeBuildCommand"), "beforeBuildCommand", errors)
    if "npm ci" not in build_script or "npm run build" not in build_script:
        errors.append(
            "tauri.conf.json: build.beforeBuildCommand must run `npm ci && npm run build`"
        )
    if build_cwd is None or resolve_from_src_tauri(build_cwd) != "ui":
        errors.append(
            "tauri.conf.json: build.beforeBuildCommand.cwd must resolve to ui from "
            f"apps/phone/src-tauri, got {build_cwd!r}"
        )

    features = build.get("features")
    if features != ["shell"]:
        errors.append(
            'tauri.conf.json: build.features must be exactly ["shell"] — the window is always '
            "built and `sim` / `ble` are opted in per command (they are mutually exclusive)"
        )

    if conf.get("identifier") != APP_IDENTIFIER:
        errors.append(
            f"tauri.conf.json: identifier must stay {APP_IDENTIFIER!r} "
            "(Q55 = c, the operator's phone identifier; permanent once installed)"
        )
    if conf.get("productName") != PRODUCT_NAME:
        errors.append(
            f"tauri.conf.json: productName must stay {PRODUCT_NAME!r} (Q55 = c display name)"
        )
    if "version" in conf:
        errors.append(
            "tauri.conf.json: must carry no `version` — the one version source is Cargo.toml "
            "and Android's versionName/versionCode come from scripts/android-version.py "
            "(D-APK-5); a `version` here would make tauri-cli overwrite tauri.properties"
        )

    app = conf.get("app")
    if not isinstance(app, dict) or app.get("withGlobalTauri") is not True:
        errors.append(
            "tauri.conf.json: app.withGlobalTauri must be true — ui/src/ipc.ts reads "
            "window.__TAURI__, which Tauri v2 injects only with withGlobalTauri (default "
            "false); without it the phone starts into the \"Could not reach the app shell\" "
            "error state (issue #157)"
        )

    bundle = conf.get("bundle")
    if not isinstance(bundle, dict) or bundle.get("active") is not False:
        errors.append(
            "tauri.conf.json: bundle.active must stay false — the runnable binary is the "
            "artifact, packages are the operator's later decision"
        )
    android = bundle.get("android") if isinstance(bundle, dict) else None
    if not isinstance(android, dict) or android.get("minSdkVersion") != MIN_SDK:
        errors.append(
            f"tauri.conf.json: bundle.android.minSdkVersion must be {MIN_SDK} "
            "(Tauri v2 minSdk; the aapt2 assertion expects minSdkVersion 24)"
        )
    if (
        not isinstance(android, dict)
        or android.get("autoIncrementVersionCode") is not False
    ):
        errors.append(
            "tauri.conf.json: bundle.android.autoIncrementVersionCode must be false "
            "(D-APK-5: tauri.properties is derived per build by scripts/android-version.py; "
            "auto-increment would make it a committed source file instead)"
        )


def check_apk_job(platforms: str, errors: list[str]) -> None:
    job = job_block(platforms, APK_JOB)
    if job is None:
        errors.append(
            f"platforms.yml: job `{APK_JOB}` ({APK_JOB_NAME}) not found (BE-91, D-APK-9)"
        )
        return
    if not re.search(rf"(?m)^\s+name:\s*{re.escape(APK_JOB_NAME)}\s*$", job):
        errors.append(f"platforms.yml: {APK_JOB} must be named `{APK_JOB_NAME}`")

    required = [
        ("actions/setup-java@v4", "JDK setup action"),
        ("distribution: temurin", "Temurin JDK distribution"),
        ("android-actions/setup-android@v3", "Android SDK command-line tools setup"),
        ("platform-tools", "sdkmanager platform-tools"),
        ("platforms;android-", "sdkmanager platforms;android-<compileSdk>"),
        ("build-tools;", "sdkmanager build-tools;<version>"),
        ("nttld/setup-ndk@v1", "NDK setup action"),
        ("ndk-version: r27d", "pinned NDK r27d"),
        ("NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}", "NDK_HOME exported from the NDK step"),
        ("dtolnay/rust-toolchain@stable", "Rust toolchain"),
        ("targets: aarch64-linux-android", "aarch64-linux-android Rust target"),
        ("actions/setup-node@v4", "node setup action"),
        ("node-version: 24", "node 24"),
        ("working-directory: ui", "the ui/ build steps"),
        ("npm ci", "ui npm ci"),
        ("npm run build", "ui npm run build"),
        ("test -s ui/dist/index.html", "the built ui/dist check"),
        ("cargo install --locked tauri-cli --version '^2'", "the tauri-cli install"),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml",
            "the assertion of the committed AndroidManifest.xml (BE-92, requirements §15)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/build.gradle.kts",
            "the assertion of the committed app/build.gradle.kts (BE-92, requirements §15)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/gradlew",
            "the assertion of the committed gradle wrapper (BE-92)",
        ),
        (
            f"test -f {VERIFICATION_METADATA_REL}",
            "the assertion of the committed Gradle dependency verification metadata "
            "(text:S8569)",
        ),
        (
            "app/src/main/java/de/xy8000/statsbiker/MainActivity.kt",
            "the assertion of the committed MainActivity.kt (BE-92)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Ble.kt",
            "the assertion of the committed Ble.kt — the JNI init hook (BE-95)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Secrets.kt",
            "the assertion of the committed Secrets.kt — the Android credential store's JNI init hook (BE-96)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/RideRecordingService.kt",
            "the assertion of the committed RideRecordingService.kt — the recording foreground service (BE-100)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Radio.kt",
            "the assertion of the committed Radio.kt — the OS suspension signal (BE-104)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/SafeArea.kt",
            "the assertion of the committed SafeArea.kt — the WindowInsets bridge (issue 430)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/ClusterDiscovery.kt",
            "the assertion of the committed ClusterDiscovery.kt — the Android NSD bridge (CLU-01, PLT-20)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
            "com/nonpolynomial/btleplug/android/impl/Adapter.java",
            "the assertion of the carried btleplug Java source (BE-95)",
        ),
        (
            "python3 scripts/android-version.py --write "
            "apps/phone/src-tauri/gen/android/app/tauri.properties",
            "scripts/android-version.py --write of gen/android/app/tauri.properties (D-APK-5)",
        ),
        (
            "cargo tauri android build --apk --target aarch64 --features shell,ble --ci",
            "the one-ABI ble (radio) APK build (BE-95, D-APK-4, D-APK-6)",
        ),
        ("dump badging", "aapt2 dump badging"),
        ("aapt2", "aapt2"),
        ("package: name='de.xy8000.statsbiker'", "the aapt2 package name assertion (Q55 = c)"),
        ("versionCode='${VERSION_CODE}'", "the aapt2 versionCode assertion (derived)"),
        ("versionName='${VERSION_NAME}'", "the aapt2 versionName assertion (Cargo.toml)"),
        ("minSdkVersion:'24'", "the aapt2 minSdkVersion 24 assertion"),
        ("dump permissions", "aapt2 dump permissions (BE-93)"),
        (
            "uses-permission: name='android.permission.BLUETOOTH_SCAN'",
            "the aapt2 BLUETOOTH_SCAN permission assertion (BE-93, PLT-01)",
        ),
        (
            "uses-permission: name='android.permission.BLUETOOTH_CONNECT'",
            "the aapt2 BLUETOOTH_CONNECT permission assertion (BE-93, PLT-01)",
        ),
        (
            "uses-permission: name='android.permission.ACCESS_FINE_LOCATION'",
            "the aapt2 ACCESS_FINE_LOCATION permission assertion (BE-93, §8.11)",
        ),
        (
            "uses-feature-not-required: name='android.hardware.bluetooth_le'",
            "the aapt2 optional bluetooth_le feature assertion (BE-93, PLT-12)",
        ),
        (
            "! grep -q \"^[[:space:]]*uses-feature: name='android.hardware.bluetooth_le'\"",
            "the negative bluetooth_le `required=true` assertion (BE-93, PLT-12)",
        ),
        (
            "uses-permission: name='android.permission.POST_NOTIFICATIONS'",
            "the aapt2 POST_NOTIFICATIONS permission assertion (BE-99, PLT-22)",
        ),
        (
            "uses-permission: name='android.permission.FOREGROUND_SERVICE'",
            "the aapt2 FOREGROUND_SERVICE permission assertion (BE-99, PLT-22)",
        ),
        (
            "uses-permission: name='android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE'",
            "the aapt2 FOREGROUND_SERVICE_CONNECTED_DEVICE permission assertion "
            "(BE-99, D-APK-12 (1))",
        ),
        (
            "uses-permission: name='android.permission.WAKE_LOCK'",
            "the aapt2 WAKE_LOCK permission assertion (BE-99, D-APK-12 (3))",
        ),
        (
            "uses-permission: name='android.permission.ACCESS_NETWORK_STATE'",
            "the aapt2 ACCESS_NETWORK_STATE permission assertion (CLU-01: the link-class read)",
        ),
        (
            "dump xmltree --file AndroidManifest.xml",
            "the aapt2 manifest xmltree assertion (BE-99)",
        ),
        (
            "grep -cE '^[[:space:]]*E: service( |$)'",
            "the exactly-one <service> assertion (BE-99)",
        ),
        (
            f':name\\(0x01010003\\)="{re.escape(RIDE_SERVICE_CLASS)}"',
            "the RideRecordingService name assertion (BE-99)",
        ),
        (
            f":foregroundServiceType\\(0x01010599\\)={RIDE_SERVICE_TYPE_FLAG}$",
            "the connectedDevice foregroundServiceType assertion (BE-99, D-APK-12 (1))",
        ),
        (
            ":exported\\(0x01010010\\)=false$",
            "the service exported=false assertion (BE-99)",
        ),
        (
            "unzip -p \"$APK\" 'classes*.dex' | strings -a",
            "the deterministic dex string dump of the built APK (BE-95)",
        ),
        (
            RIDE_SERVICE_DEX_CLASS,
            "the built APK's dex assertion of RideRecordingService (BE-100)",
        ),
        (
            CLUSTER_DEX_CLASS,
            "the built APK's dex assertion of ClusterDiscovery (CLU-01)",
        ),
        (
            NATIVE_LIBRARY,
            "the packaged arm64 phone native library assertion (BE-95)",
        ),
        ("actions/upload-artifact@v4", "artifact upload"),
        (
            "statsbiker-${VERSION_NAME}-android-arm64-v8a.apk",
            "the APK asset name carrying the ABI and the version (D-APK-4)",
        ),
        (
            f'{LAUNCH_TEST_COMMAND} "$RUNNER_TEMP/$APK_ASSET"',
            "the APK launch-invariant gate (16 KB page size, JNI symbols, embedded "
            "frontend, signature) on the packaged APK — the v0.1.18 APK carried a 4 KB "
            "PT_LOAD alignment and did not start on a 16 KB page-size device",
        ),
    ]
    for token, label in required:
        if token not in job:
            errors.append(f"platforms.yml: {APK_JOB} lost {label} (`{token}`)")

    # BE-92 (requirements §15): gen/android is committed source — the job
    # asserts the tree and must never generate it or upload it again.
    forbidden = [
        ("cargo tauri android init", "calling `cargo tauri android init`"),
        ("android init --ci", "an init branch"),
        ("if [ -d gen/android ]", "the init-if-absent branch"),
        ("TAURI_ANDROID_INIT_RAN", "a run-condition for an init call"),
        ("name: android-generated-project", "the android-generated-project upload"),
    ]
    for token, label in forbidden:
        if token in job:
            errors.append(
                f"platforms.yml: {APK_JOB} must not carry {label} (`{token}`) — "
                "gen/android is committed source (BE-92, requirements §15); the job "
                "asserts the committed tree"
            )

    if not re.search(r"(?m)^\s+java-version:\s*['\"]?17['\"]?\s*$", job):
        errors.append(f"platforms.yml: {APK_JOB} must set up JDK 17 (`java-version: '17'`)")
    if not re.search(r"compileSdk", job):
        errors.append(
            f"platforms.yml: {APK_JOB} must derive compileSdk from the committed "
            "gen/android/app/build.gradle.kts"
        )

    # BE-95: the radio variant is built — the apk job never builds the sim APK.
    if "--features shell,sim" in job:
        errors.append(
            f"platforms.yml: {APK_JOB} must not build the sim variant (`--features "
            "shell,sim`): BE-95 makes the apk job the radio (shell,ble) build (D-APK-4, "
            "D-APK-6)"
        )
    for dex_class in BTLEPLUG_DEX_CLASSES:
        if f"grep -qF '{dex_class}' \"$DEX_STRINGS\"" not in job:
            errors.append(
                f"platforms.yml: {APK_JOB} lost the dex assertion for `{dex_class}` — "
                "the radio APK must carry btleplug's Java classes (BE-95, D-APK-6, "
                "Q54 = a)"
            )
    if f"grep -qF '{NATIVE_LIBRARY}' \"$APK_LISTING\"" not in job:
        errors.append(
            f"platforms.yml: {APK_JOB} lost the `unzip -l` assertion that `{NATIVE_LIBRARY}` "
            "is packaged in the APK (BE-95)"
        )

    # Order: committed-tree assertion -> tauri.properties -> signing step ->
    # build -> aapt2 -> dex/native assertions -> apksigner -> upload.
    policy = [
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml",
            "the committed-tree assertion",
        ),
        ("scripts/android-version.py --write", "android-version.py --write"),
        ("Configure release signing from GitHub Secrets", "the signing step"),
        ("cargo tauri android build --apk", "tauri android build --apk"),
        ("dump badging", "aapt2 dump badging"),
        ("dump permissions", "aapt2 dump permissions"),
        ("dump xmltree --file AndroidManifest.xml", "the aapt2 manifest xmltree assertion"),
        ("unzip -p \"$APK\" 'classes*.dex'", "the btleplug dex assertion"),
        ("unzip -l \"$APK\"", "the native library assertion"),
        ("verify --print-certs --verbose", "the apksigner signer assertion"),
        (
            f'{LAUNCH_TEST_COMMAND} "$RUNNER_TEMP/$APK_ASSET"',
            "the APK launch-invariant gate",
        ),
        ("uses: actions/upload-artifact@v4", "the APK artifact upload"),
    ]
    positions = [(label, job.find(token)) for token, label in policy]
    found = [(label, pos) for label, pos in positions if pos != -1]
    for (label_a, pos_a), (label_b, pos_b) in zip(found, found[1:]):
        if pos_a > pos_b:
            errors.append(
                f"platforms.yml: {APK_JOB} must run {label_a} before {label_b}"
            )

    # BE-97 (D-APK-8, Q53 = a): the release keystore comes from GitHub Secrets
    # only (ANDROID_KEY_BASE64 / ANDROID_KEY_ALIAS / ANDROID_KEY_PASSWORD), is
    # written into gen/android/keystore.properties with storeFile under
    # $RUNNER_TEMP, signs the APK when all three are present, and is asserted
    # with apksigner verify --print-certs --verbose against the repository
    # variable ANDROID_CERT_SHA256. Without the secrets a PR/main run builds
    # unsigned and says so; a tag run fails loudly.
    signing_required = [
        ("Configure release signing from GitHub Secrets", "the signing step (BE-97)"),
        (
            "ANDROID_KEY_BASE64: ${{ secrets.ANDROID_KEY_BASE64 }}",
            "the ANDROID_KEY_BASE64 secret",
        ),
        (
            "ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}",
            "the ANDROID_KEY_ALIAS secret",
        ),
        (
            "ANDROID_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}",
            "the ANDROID_KEY_PASSWORD secret",
        ),
        (
            f"ANDROID_CERT_SHA256: ${{{{ vars.{CERT_VARIABLE} }}}}",
            "the ANDROID_CERT_SHA256 repository variable",
        ),
        (
            'PROPERTIES="apps/phone/src-tauri/gen/android/keystore.properties"',
            "the gen/android/keystore.properties write",
        ),
        ("base64 -d", "the base64 keystore decode"),
        ("$RUNNER_TEMP/keystore.jks", "the $RUNNER_TEMP/keystore.jks storeFile"),
        ("keyAlias=%s", "keyAlias in keystore.properties"),
        ("password=%s", "password in keystore.properties"),
        ("storeFile=%s", "storeFile in keystore.properties"),
        ("APK_SIGNED=1", "the APK_SIGNED=1 signed state"),
        ("APK_SIGNED=0", "the APK_SIGNED=0 unsigned state"),
        (
            "ANDROID_SIGNING_REQUIRED: ${{ github.ref_type == 'tag' }}",
            "the tag-run guard (a tag run without the signing secrets fails loudly)",
        ),
        (
            '[ "${ANDROID_SIGNING_REQUIRED:-false}" = "true" ]',
            "the signing-required guard (a tag/release run without the signing secrets fails loudly)",
        ),
        (
            "PR/main run without the secrets builds unsigned and says so",
            "the unsigned-build log line (a PR/main run without the secrets builds unsigned and says so)",
        ),
        ("apksigner", "the apksigner tool"),
        ("verify --print-certs --verbose", "apksigner verify --print-certs --verbose"),
        (
            "Signer #1 certificate SHA-256 digest",
            "the signer certificate SHA-256 line of apksigner",
        ),
        ("-unsigned.apk", "the unsigned APK filename assertion"),
        (
            "rm -f apps/phone/src-tauri/gen/android/keystore.properties",
            "the keystore.properties cleanup",
        ),
    ]
    for token, label in signing_required:
        if token not in job:
            errors.append(f"platforms.yml: {APK_JOB} lost {label} (`{token}`)")

    # The whole workflow may reference `secrets.` only for the three signing
    # secrets (plan §2.3 item 12); the certificate digest is a repository
    # variable, never a secret.
    referenced_secrets = set(re.findall(r"\bsecrets\.([A-Za-z0-9_]+)", platforms))
    for name in sorted(referenced_secrets - set(SIGNING_SECRET_NAMES)):
        errors.append(
            f"platforms.yml: references secrets.{name} — only the three signing "
            "secrets ANDROID_KEY_BASE64, ANDROID_KEY_ALIAS and ANDROID_KEY_PASSWORD "
            "may be referenced (BE-97, plan §2.3 item 12); the certificate digest is "
            f"the repository variable {CERT_VARIABLE}, never a secret"
        )
    for name in SIGNING_SECRET_NAMES:
        if name not in referenced_secrets:
            errors.append(
                f"platforms.yml: the signing secret {name} is not referenced — "
                "BE-97 reads the release keystore from GitHub Secrets only "
                "(D-APK-8, Q53 = a)"
            )

    # No secret value may be echoed or printed (NFR-20's shape for the key).
    for bad, label in (
        ('echo "$ANDROID_KEY', "echoes a signing secret"),
        ("echo '${ANDROID_KEY", "echoes a signing secret"),
        ('cat "$PROPERTIES"', "prints keystore.properties"),
        ('cat "${PROPERTIES}"', "prints keystore.properties"),
        ("cat apps/phone/src-tauri/gen/android/keystore.properties", "prints keystore.properties"),
        ("echo ${{ secrets.", "echoes a signing secret"),
    ):
        if bad in job:
            errors.append(
                f"platforms.yml: {APK_JOB} {label} (`{bad}`) — no secret value may "
                "appear in a log, an artifact, a test or the repo (plan §2.3 item 12)"
            )


def check_other_workflows(platforms: str, arch: str, ci: str, errors: list[str]) -> None:
    check_job = job_block(platforms, "android")
    if check_job is None:
        errors.append("platforms.yml: android (check) job not found")
    else:
        for features in ("shell", "shell,sim", "ble"):
            needle = (
                f"cargo check -p sb-shell-phone --features {features} "
                "--target aarch64-linux-android --locked"
            )
            if needle not in check_job:
                errors.append(
                    f"platforms.yml: android (check) lost `{needle}` "
                    "(BE-90's phone cross-check, BE-95's ble check)"
                )

    shell = job_block(arch, "shell")
    if shell is None:
        errors.append("architecture.yml: shell job not found")
    else:
        for package in ("sb-shell-laptop", "sb-shell-phone"):
            if package not in shell:
                errors.append(
                    f"architecture.yml: shell matrix lost {package} (one entry per shell root)"
                )

    design = job_block(ci, "design")
    if design is None:
        errors.append("ci.yml: design job not found")
    else:
        for command in (
            "python3 scripts/android-version.py --self-test",
            "python3 scripts/check-android-build.py",
            "python3 scripts/check-android-build.py --self-test",
            "python3 scripts/apk_launch_test.py --self-test",
        ):
            if command not in design:
                errors.append(
                    f"ci.yml: design job lost `{command}` (BE-91 gates, 16 KB page-size "
                    "launch gate)"
                )


def check_page_size_gate(sources: dict[str, Any], errors: list[str]) -> None:
    """16 KB page size (Android 15 QPR+ / 16): the link flag and the gate.

    NDK r27d links aarch64 shared libraries with 4 KB segment alignment; the
    v0.1.18 release APK shipped such a library (PT_LOAD p_align=0x1000, the
    GNU_RELRO end 4096 past the page) and bionic refused to map it out of the
    APK on a 16 KB device — the process died before the first frame. The flag
    `-Wl,-z,max-page-size=16384` lives in `.cargo/config.toml` under
    `[target.aarch64-linux-android]`, and `scripts/apk_launch_test.py` is the
    gate that proves the packaged APK carries it.
    """
    cargo_config = sources.get("cargo_config") or ""
    table = re.search(
        rf"(?m)^\[target\.{re.escape(ANDROID_TARGET)}\]\s*$", cargo_config
    )
    if table is None:
        errors.append(
            f"{CARGO_CONFIG_REL}: missing the `[target.{ANDROID_TARGET}]` table — the 16 KB "
            "page-size link flag lives there (NDK r27d links 4 KB-aligned by default; a "
            "4 KB APK does not start on a 16 KB page-size device)"
        )
    else:
        rest = cargo_config[table.end() :]
        nxt = re.search(r"(?m)^\[", rest)
        block = rest[: nxt.start()] if nxt else rest
        if "rustflags" not in block:
            errors.append(
                f"{CARGO_CONFIG_REL}: [target.{ANDROID_TARGET}] carries no `rustflags` — "
                "the 16 KB page-size link flag is passed as "
                f'`rustflags = ["-C", "link-arg=-Wl,-z,{PAGE_SIZE_VALUE}"]`'
            )
        if PAGE_SIZE_LINK_FLAG not in block:
            errors.append(
                f"{CARGO_CONFIG_REL}: [target.{ANDROID_TARGET}] lost the 16 KB page-size "
                f"link flag `{PAGE_SIZE_LINK_FLAG}` — without it NDK r27d links PT_LOAD "
                "segments with p_align=0x1000 and the APK dies in dlopen on a 16 KB "
                "page-size device (v0.1.18)"
            )
        if PAGE_SIZE_RELRO_LINK_FLAG not in block:
            errors.append(
                f"{CARGO_CONFIG_REL}: [target.{ANDROID_TARGET}] lost the RELRO page-size "
                f"flag `{PAGE_SIZE_RELRO_LINK_FLAG}` — lld pads `.relro_padding` to the "
                "common page size (4 KB), so without it the GNU_RELRO end (T3) is 16 KB "
                "aligned only by luck"
            )

    launch_test = sources.get("launch_test")
    if launch_test is None:
        errors.append(
            f"{LAUNCH_TEST_REL} is missing — it is the launch gate of the APK "
            "(T1 stored/16 KB-aligned .so, T2 PT_LOAD p_align >= 0x4000, T3 GNU_RELRO end "
            "16 KB aligned, T4 JNI symbols, T5 embedded frontend, T6 signing block)"
        )
    else:
        for token, label in (
            ("APK Sig Block 42", "the APK Signing Block check (T6)"),
            ("--self-test", "the --self-test fixture mode"),
            ("max-page-size=16384", "the 16 KB page-size explanation and check"),
            ("0x4000", "the PT_LOAD p_align >= 0x4000 check (T2)"),
        ):
            if token not in launch_test:
                errors.append(
                    f"{LAUNCH_TEST_REL}: lost {label} (`{token}`) — the launch gate must "
                    "stay able to fail the 4 KB APK shape"
                )


def check_release_job(release: str, plan: str, errors: list[str]) -> None:
    """BE-98 (PLT-01, CAP-07 AC1, D-APK-8, NFR-64): release.yml's android job.

    The signed APK is a release asset beside the Linux tarball and AppImage:
    the `android` job runs for a tag (or rebuild_tag) like `build`, asserts the
    tag with `release-version.py check --tag` + `export-version.py --check`,
    builds the signed radio APK for aarch64 from the operator's keystore in the
    three GitHub Secrets, asserts it with `aapt2 dump badging` (the TAG's
    version) and `apksigner verify --print-certs` (`ANDROID_CERT_SHA256`)
    BEFORE packaging, packages `dist/statsbiker-<v>-android-arm64-v8a.apk` and
    its `.sha256`, uploads them, and the `release` job downloads both asset
    sets into dist/ and publishes `dist/*.apk` beside the laptop's files. The
    laptop's release path stays untouched; §7 carries the operator's device
    acceptance checklist.
    """
    job = job_block(release, RELEASE_ANDROID_JOB)
    if job is None:
        errors.append(
            "release.yml: job `android` not found — BE-98 ships the APK as a release "
            "asset beside the tarball and the AppImage (PLT-01, D-APK-8)"
        )
    else:
        if not re.search(rf"(?m)^\s+name:\s*{re.escape(RELEASE_ANDROID_JOB_NAME)}\s*$", job):
            errors.append(
                f"release.yml: {RELEASE_ANDROID_JOB} must be named `{RELEASE_ANDROID_JOB_NAME}`"
            )
        required = [
            (
                "needs: version",
                "the version dependency (`needs: version`) like build — a bump dispatch "
                "stops after the release PR",
            ),
            (
                "if: ${{ !cancelled() && needs.version.result == 'skipped' }}",
                "the run condition of build (`!cancelled() && needs.version.result == 'skipped'`)",
            ),
            (
                "ref: ${{ needs.version.outputs.tag || inputs.rebuild_tag || github.ref_name }}",
                "the checkout at the tag (`needs.version.outputs.tag || inputs.rebuild_tag "
                "|| github.ref_name`)",
            ),
            (
                'python3 scripts/release-version.py check --tag "$TAG"',
                "release-version.py check --tag",
            ),
            ("python3 scripts/export-version.py --check", "export-version.py --check"),
            ("actions/setup-python@v5", "the python setup action"),
            ("python-version: '3.12'", "python 3.12"),
            ("actions/setup-java@v4", "JDK setup action"),
            ("distribution: temurin", "Temurin JDK distribution"),
            ("android-actions/setup-android@v3", "Android SDK command-line tools setup"),
            ("platform-tools", "sdkmanager platform-tools"),
            ("platforms;android-", "sdkmanager platforms;android-<compileSdk>"),
            ("build-tools;", "sdkmanager build-tools;<version>"),
            ("nttld/setup-ndk@v1", "NDK setup action"),
            ("ndk-version: r27d", "pinned NDK r27d"),
            (
                "NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}",
                "NDK_HOME exported from the NDK step",
            ),
            ("dtolnay/rust-toolchain@stable", "Rust toolchain"),
            ("targets: aarch64-linux-android", "aarch64-linux-android Rust target"),
            ("actions/setup-node@v4", "node setup action"),
            ("node-version: 24", "node 24"),
            ("working-directory: ui", "the ui/ build steps"),
            ("npm ci", "ui npm ci"),
            ("npm run build", "ui npm run build"),
            ("test -s ui/dist/index.html", "the built ui/dist check"),
            ("cargo install --locked tauri-cli --version '^2'", "the tauri-cli install"),
            (
                "test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml",
                "the assertion of the committed gen/android tree (BE-92, requirements §15)",
            ),
            (
                "test -f apps/phone/src-tauri/gen/android/app/build.gradle.kts",
                "the assertion of the committed app/build.gradle.kts (BE-92)",
            ),
            (
                f"test -f {VERIFICATION_METADATA_REL}",
                "the assertion of the committed Gradle dependency verification metadata "
                "(text:S8569)",
            ),
            (
                "python3 scripts/android-version.py --write "
                "apps/phone/src-tauri/gen/android/app/tauri.properties",
                "scripts/android-version.py --write of gen/android/app/tauri.properties (D-APK-5)",
            ),
            (
                "ANDROID_KEY_BASE64: ${{ secrets.ANDROID_KEY_BASE64 }}",
                "the ANDROID_KEY_BASE64 secret",
            ),
            (
                "ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}",
                "the ANDROID_KEY_ALIAS secret",
            ),
            (
                "ANDROID_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}",
                "the ANDROID_KEY_PASSWORD secret",
            ),
            (
                'PROPERTIES="apps/phone/src-tauri/gen/android/keystore.properties"',
                "the gen/android/keystore.properties write",
            ),
            ("base64 -d", "the base64 keystore decode"),
            ("$RUNNER_TEMP/keystore.jks", "the $RUNNER_TEMP/keystore.jks storeFile"),
            ("keyAlias=%s", "keyAlias in keystore.properties"),
            ("password=%s", "password in keystore.properties"),
            ("storeFile=%s", "storeFile in keystore.properties"),
            (
                "cargo tauri android build --apk --target aarch64 --features shell,ble --ci",
                "the one-ABI radio APK build (BE-95, D-APK-4, D-APK-6)",
            ),
            ("dump badging", "aapt2 dump badging"),
            ("aapt2", "aapt2"),
            ("package: name='de.xy8000.statsbiker'", "the aapt2 package name assertion (Q55 = c)"),
            ("versionCode='${VERSION_CODE}'", "the aapt2 versionCode assertion (derived)"),
            (
                "versionName='${VERSION_NAME}'",
                "the aapt2 versionName assertion (the tag's version)",
            ),
            (
                'VERSION_NAME="$TAG_VERSION"',
                "the aapt2 versionName coming from the tag (`VERSION_NAME=\"$TAG_VERSION\"`, "
                "checked against Cargo.toml)",
            ),
            ("minSdkVersion:'24'", "the aapt2 minSdkVersion 24 assertion"),
            ("dump permissions", "aapt2 dump permissions (BE-93)"),
            (
                "uses-permission: name='android.permission.BLUETOOTH_SCAN'",
                "the aapt2 BLUETOOTH_SCAN permission assertion (BE-93, PLT-01)",
            ),
            (
                "uses-permission: name='android.permission.BLUETOOTH_CONNECT'",
                "the aapt2 BLUETOOTH_CONNECT permission assertion (BE-93, PLT-01)",
            ),
            (
                "uses-permission: name='android.permission.ACCESS_FINE_LOCATION'",
                "the aapt2 ACCESS_FINE_LOCATION permission assertion (BE-93, §8.11)",
            ),
            (
                "uses-feature-not-required: name='android.hardware.bluetooth_le'",
                "the aapt2 optional bluetooth_le feature assertion (BE-93, PLT-12)",
            ),
            ("apksigner", "the apksigner tool"),
            ("verify --print-certs --verbose", "apksigner verify --print-certs --verbose"),
            (
                "Signer #1 certificate SHA-256 digest",
                "the signer certificate SHA-256 line of apksigner",
            ),
            (
                f"ANDROID_CERT_SHA256: ${{{{ vars.{CERT_VARIABLE} }}}}",
                "the ANDROID_CERT_SHA256 repository variable",
            ),
            (
                f'ASSET="{RELEASE_APK_ASSET}"',
                "the asset naming pattern `statsbiker-<v>-android-arm64-v8a.apk`",
            ),
            (
                f'{LAUNCH_TEST_COMMAND} "dist/$APK_ASSET"',
                "the APK launch-invariant gate (16 KB page size, JNI symbols, embedded "
                "frontend, signature) on the packaged release APK — a 4 KB release APK "
                "does not start on a 16 KB page-size device",
            ),
            (
                'sha256sum "$APK_ASSET" > "$APK_ASSET.sha256"',
                "the `.sha256` packaging of the APK",
            ),
            (
                'sha256sum -c "$APK_ASSET.sha256"',
                "the checksum verification of the packaged APK",
            ),
            ("dist/$APK_ASSET", "the dist/ packaging of the APK"),
            ("name: release-assets-android", "the Android release-asset artifact upload"),
            ("path: dist/*", "the dist/ artifact path"),
            (
                "rm -f apps/phone/src-tauri/gen/android/keystore.properties",
                "the keystore.properties cleanup",
            ),
        ]
        for token, label in required:
            if token not in job:
                errors.append(f"release.yml: {RELEASE_ANDROID_JOB} lost {label} (`{token}`)")

        forbidden = [
            (
                "cargo tauri android init",
                "calling `cargo tauri android init`",
            ),
            ("android init --ci", "an init branch"),
            (
                "name: android-generated-project",
                "the android-generated-project upload",
            ),
            (
                "--features shell,sim",
                "the sim variant (`--features shell,sim`) — the release APK is the radio "
                "build (D-APK-4, D-APK-6, BE-95)",
            ),
            (
                "APK_SIGNED=0",
                "the unsigned PR/main path (`APK_SIGNED=0`) — a release build is always "
                "signed (D-APK-8); the unsigned fallback lives in platforms.yml only",
            ),
            (
                "ANDROID_SIGNING_REQUIRED",
                "the `github.ref_type` signing guard (`ANDROID_SIGNING_REQUIRED`) — a "
                "rebuild_tag dispatch has ref_type branch and the release build must still "
                "be signed (D-APK-8)",
            ),
        ]
        for token, label in forbidden:
            if token in job:
                errors.append(
                    f"release.yml: {RELEASE_ANDROID_JOB} must not carry {label} (`{token}`)"
                )

        if not re.search(r"(?m)^\s+java-version:\s*['\"]?17['\"]?\s*$", job):
            errors.append(
                f"release.yml: {RELEASE_ANDROID_JOB} must set up JDK 17 "
                "(`java-version: '17'`)"
            )

        # Before the upload: tauri.properties -> signing -> build -> aapt2 ->
        # apksigner -> package (sha256) -> upload (BE-98).
        policy = [
            ("scripts/android-version.py --write", "android-version.py --write"),
            ("Require the release keystore from GitHub Secrets", "the signing step"),
            ("cargo tauri android build --apk", "the signed APK build"),
            ("dump badging", "aapt2 dump badging"),
            ("verify --print-certs --verbose", "the apksigner signer assertion"),
            (
                'sha256sum "$APK_ASSET" > "$APK_ASSET.sha256"',
                "the .sha256 packaging",
            ),
            (
                f'{LAUNCH_TEST_COMMAND} "dist/$APK_ASSET"',
                "the APK launch-invariant gate",
            ),
            ("uses: actions/upload-artifact@v4", "the Android release-asset upload"),
        ]
        positions = [(label, job.find(token)) for token, label in policy]
        found = [(label, pos) for label, pos in positions if pos != -1]
        for (label_a, pos_a), (label_b, pos_b) in zip(found, found[1:]):
            if pos_a > pos_b:
                errors.append(
                    f"release.yml: {RELEASE_ANDROID_JOB} must run {label_a} before {label_b}"
                )

        # The signing step must fail without the three secrets: it refuses the
        # build instead of falling back to an unsigned APK.
        if "refusing to build an unsigned release APK" not in job:
            errors.append(
                f"release.yml: {RELEASE_ANDROID_JOB} lost the loud refusal of an unsigned "
                "release APK (`refusing to build an unsigned release APK`) — D-APK-8"
            )

        for bad, label in (
            ('echo "$ANDROID_KEY', "echoes a signing secret"),
            ("echo '${ANDROID_KEY", "echoes a signing secret"),
            ('cat "$PROPERTIES"', "prints keystore.properties"),
            ('cat "${PROPERTIES}"', "prints keystore.properties"),
            ("cat apps/phone/src-tauri/gen/android/keystore.properties", "prints keystore.properties"),
            ("echo ${{ secrets.", "echoes a signing secret"),
        ):
            if bad in job:
                errors.append(
                    f"release.yml: {RELEASE_ANDROID_JOB} {label} (`{bad}`) — no secret value "
                    "may appear in a log, an artifact, a test or the repo (plan §2.3 item 12)"
                )

    # The release workflow references `secrets.` only for the three signing
    # secrets (plan §2.3 item 12); the certificate digest is a repository
    # variable, never a secret.
    referenced_secrets = set(re.findall(r"\bsecrets\.([A-Za-z0-9_]+)", release))
    for name in sorted(referenced_secrets - set(SIGNING_SECRET_NAMES)):
        errors.append(
            f"release.yml: references secrets.{name} — only the three signing secrets "
            "ANDROID_KEY_BASE64, ANDROID_KEY_ALIAS and ANDROID_KEY_PASSWORD may be "
            "referenced (BE-97/BE-98, plan §2.3 item 12); the certificate digest is the "
            f"repository variable {CERT_VARIABLE}, never a secret"
        )
    for name in SIGNING_SECRET_NAMES:
        if name not in referenced_secrets:
            errors.append(
                f"release.yml: the signing secret {name} is not referenced — the release "
                "android job signs with the operator's keystore from GitHub Secrets only "
                "(D-APK-8, Q53 = a)"
            )

    # The release job publishes the APK beside the laptop's files only when the
    # android job is green (NFR-64).
    release_job = job_block(release, "release")
    if release_job is None:
        errors.append("release.yml: release job not found")
    else:
        for token, label in (
            (
                "needs: [version, build, android]",
                "the android dependency in `needs: [version, build, android]` — BE-98: a "
                "red android job blocks the release (NFR-64)",
            ),
            (
                "needs.android.result == 'success'",
                "the android result condition (`needs.android.result == 'success'`) — a "
                "red android job blocks the release (NFR-64)",
            ),
            (
                'name="statsbiker-${VERSION}-android-arm64-v8a.apk"',
                "the APK asset name in the release job (`statsbiker-<v>-android-arm64-v8a.apk`)",
            ),
            (
                'sha256sum -c "$name.sha256"',
                "the downloaded APK's checksum verification (`sha256sum -c $name.sha256`)",
            ),
            ("tag_name: ${{ needs.build.outputs.tag }}", "the release tag (`needs.build.outputs.tag`)"),
            ("dist/*.tar.gz", "dist/*.tar.gz in the published file list"),
            ("dist/*.AppImage", "dist/*.AppImage in the published file list"),
            ("dist/*.apk", "dist/*.apk in the published file list"),
            ("dist/*.sha256", "dist/*.sha256 in the published file list"),
            ("fail_on_unmatched_files: true", "fail_on_unmatched_files: true"),
        ):
            if token not in release_job:
                errors.append(f"release.yml: release job lost {label} (`{token}`)")
        if not re.search(
            rf"name:\s*{re.escape(LAPTOP_ASSET_ARTIFACT)}\s*\n\s*path:\s*dist\s*$",
            release_job,
            re.M,
        ):
            errors.append(
                "release.yml: release job lost the download of the laptop's "
                f"`{LAPTOP_ASSET_ARTIFACT}` artifact into dist/ (`name: {LAPTOP_ASSET_ARTIFACT}` "
                "+ `path: dist`)"
            )
        if not re.search(
            rf"name:\s*{re.escape(ANDROID_ASSET_ARTIFACT)}\s*\n\s*path:\s*dist\s*$",
            release_job,
            re.M,
        ):
            errors.append(
                "release.yml: release job must download the release-assets-android artifact "
                "into dist/ beside the laptop's set (`name: release-assets-android` + "
                "`path: dist`) — BE-98"
            )

    # The laptop's release path stays untouched (BE-98).
    build_job = job_block(release, "build")
    if build_job is None:
        errors.append("release.yml: build job not found — the laptop's release path")
    else:
        for token, label in (
            (
                "cargo build --release --locked -p sb-shell-laptop --features shell,ble,custom-protocol",
                "the laptop release build (`cargo build --release --locked -p sb-shell-laptop "
                "--features shell,ble,custom-protocol`)",
            ),
            ("--bundles appimage", "the AppImage bundle step (`--bundles appimage`)"),
            (
                'install -m 0755 "${built[0]}" "dist/${name}.AppImage"',
                "the AppImage packaging into dist/",
            ),
            (
                'sha256sum "${name}.AppImage" > "${name}.AppImage.sha256"',
                "the AppImage checksum",
            ),
            (
                'sha256sum "${name}.tar.gz" > "${name}.tar.gz.sha256"',
                "the tarball checksum",
            ),
            (
                f"name: {LAPTOP_ASSET_ARTIFACT}\n",
                f"the laptop's `{LAPTOP_ASSET_ARTIFACT}` artifact upload",
            ),
            (
                'python3 scripts/release-notes.py --tag "$TAG" --out release-notes.md',
                "the release notes step",
            ),
        ):
            if token not in build_job:
                errors.append(
                    f"release.yml: build job lost {label} (`{token}`) — the laptop's "
                    "release path must stay untouched (BE-98)"
                )

    # BE-98: §7 step 6 carries the operator's device-acceptance checklist; the
    # pass on the signed release APK is recorded on the card at the stop point
    # after order 66.
    for needle, label in PLAN_DEVICE_CHECKLIST:
        if needle not in plan:
            errors.append(
                f"docs/planning/android-apk-plan.md: {label} is missing (`{needle}`) — "
                "BE-98's device acceptance checklist lives in §7 step 6"
            )


def check_gen_android(tracked: list[str], errors: list[str]) -> None:
    """gen/android is source (requirements §15, BE-92): tracked, complete, no build outputs."""
    if not tracked:
        errors.append(
            "apps/phone/src-tauri/gen/android is not tracked — requirements §15: the "
            "generated gen/ project is source (BE-92 commits it from the BE-91 run's "
            "android-generated-project artifact)"
        )
        return
    required = [
        f"{GEN_REL}/build.gradle.kts",
        f"{GEN_REL}/settings.gradle",
        f"{GEN_REL}/gradle.properties",
        f"{GEN_REL}/gradlew",
        f"{GEN_REL}/gradlew.bat",
        f"{GEN_REL}/gradle/wrapper/gradle-wrapper.jar",
        f"{GEN_REL}/gradle/wrapper/gradle-wrapper.properties",
        VERIFICATION_METADATA_REL,
        f"{GEN_REL}/app/build.gradle.kts",
        f"{GEN_REL}/app/src/main/AndroidManifest.xml",
        f"{GEN_REL}/app/proguard-rules.pro",
        f"{GEN_REL}/app/src/main/java/{APP_IDENTIFIER.replace('.', '/')}/MainActivity.kt",
        BLE_KT_REL,
        SECRETS_KT_REL,
        RIDE_SERVICE_KT_REL,
        RADIO_KT_REL,
        SAFE_AREA_KT_REL,
        CLUSTER_KT_REL,
        f"{GEN_REL}/app/src/main/res/values/strings.xml",
        f"{GEN_REL}/buildSrc/build.gradle.kts",
        f"{GEN_REL}/.gitignore",
        f"{GEN_REL}/app/.gitignore",
    ]
    for path in required:
        if path not in tracked:
            errors.append(f"gen/android is tracked but {path} is missing")
    for rel in BTLEPLUG_JAVA_FILES:
        path = f"{JAVA_SOURCE_REL}/{rel}"
        if path not in tracked:
            errors.append(
                f"gen/android is tracked but {path} is missing — btleplug's own Android "
                "Java part is carried under gen/android/app/src/main/java (BE-95, "
                "D-APK-6, Q54 = a)"
            )
    for path in tracked:
        rel = path[len(GEN_REL) + 1 :] if path.startswith(GEN_REL + "/") else path
        name = rel.rsplit("/", 1)[-1]
        forbidden = (
            "/build/" in f"/{rel}/"
            or "/.gradle/" in f"/{rel}/"
            or "/.cxx/" in f"/{rel}/"
            or "/.tauri/" in f"/{rel}/"
            or "/jniLibs/" in f"/{rel}/"
            or "/generated/" in f"/{rel}/"
            or name in ("local.properties", "tauri.properties", "keystore.properties",
                        "key.properties", "tauri.build.gradle.kts", "tauri.settings.gradle",
                        "proguard-tauri.pro")
            or name.endswith(".so")
            or rel.endswith("app/src/main/assets/tauri.conf.json")
        )
        if forbidden:
            errors.append(
                f"gen/android tracked file is a build output (must stay ignored): {path}"
            )


def check_signing_gradle(gradle: str, errors: list[str]) -> None:
    """BE-97 (D-APK-8, Q53 = a): the release signing config in app/build.gradle.kts."""
    required = [
        (
            'rootProject.file("keystore.properties")',
            "the keystore.properties lookup (Tauri Android Code Signing)",
        ),
        (
            "keystorePropertiesFile.exists()",
            "the keystore.properties existence check",
        ),
        ("signingConfigs", "the signingConfigs block"),
        (
            'create("release")',
            'the release signing config (`signingConfigs { create("release") { … } }`)',
        ),
        ("keyAlias", "keyAlias from keystore.properties"),
        ("keyPassword", "keyPassword from keystore.properties"),
        ("storeFile", "storeFile from keystore.properties"),
        ("storePassword", "storePassword from keystore.properties"),
        (
            'signingConfig = signingConfigs.getByName("release")',
            "the release buildType's signingConfig",
        ),
    ]
    for token, label in required:
        if token not in gradle:
            errors.append(
                f"gen/android/app/build.gradle.kts lost {label} (`{token}`) — "
                "D-APK-8: the release signing config reads gen/android/keystore.properties"
            )
    # The signing config must be conditional on keystore.properties existing:
    # a PR/main run without the signing secrets has no keystore.properties and
    # must still build an unsigned APK (BE-97).
    conditional = gradle.count("if (hasReleaseKeystore)")
    if conditional < 2:
        errors.append(
            "gen/android/app/build.gradle.kts: the release signing config must be "
            "conditional on keystore.properties existing (`if (hasReleaseKeystore)` in "
            "both signingConfigs and the release buildType) — a PR/main run without the "
            "signing secrets builds unsigned (BE-97)"
        )


def check_gitignore(
    gitignore: str, ignore: dict[str, bool], errors: list[str]
) -> None:
    lines = [
        line.strip()
        for line in gitignore.splitlines()
        if line.strip() and not line.strip().startswith("#")
    ]
    if "build/" not in lines:
        errors.append(".gitignore: build/ is not ignored — generated build outputs must stay out")
    for pattern in ("keystore.properties", "*.jks", "*.keystore", "*.idsig"):
        if pattern not in lines:
            errors.append(
                f".gitignore: {pattern} is not ignored — signing key material must "
                "never enter the repo (BE-97, plan §2.3 item 12)"
            )
    for key, label in (
        ("gen_android", "apps/phone/src-tauri/gen/android"),
        ("gen_source", f"{GEN_REL}/app/src/main/AndroidManifest.xml"),
        ("gen_activity", f"{GEN_REL}/app/src/main/java/{APP_IDENTIFIER.replace('.', '/')}/MainActivity.kt"),
        ("gen_wrapper", f"{GEN_REL}/gradle/wrapper/gradle-wrapper.properties"),
    ):
        if ignore.get(key):
            errors.append(
                f".gitignore: {label} is ignored — requirements §15: gen/android is source "
                "(only build outputs are ignored)"
            )
    for key, label in (
        ("gen_build", "app/build/"),
        ("gen_buildsrc_build", "buildSrc/build/"),
        ("gen_gradle_cache", "buildSrc/.gradle/"),
        ("gen_local_properties", "local.properties"),
        ("gen_tauri_properties", "app/tauri.properties"),
    ):
        if not ignore.get(key):
            errors.append(
                f".gitignore: build outputs under gen/android ({label}) are not ignored — "
                "aapt2, Gradle and scripts/android-version.py write them per build (D-APK-5)"
            )
    for key, label in (
        ("keystore_properties", "keystore.properties"),
        ("keystore_jks", "*.jks"),
        ("keystore_keystore", "*.keystore"),
        ("keystore_idsig", "*.idsig"),
    ):
        if not ignore.get(key):
            errors.append(
                f".gitignore: a signing key file ({label}) is not ignored — the release "
                "keystore lives only in GitHub Secrets and keystore.properties is written "
                "per run by the android job (BE-97, plan §2.3 item 12)"
            )


def check_tracked_secrets(secret_files: list[str], errors: list[str]) -> None:
    if secret_files:
        shown = ", ".join(secret_files[:5])
        errors.append(
            "a signing key material file is tracked in git (plan §2.3 item 12 — no secret "
            f"anywhere; the keystore lives only in GitHub Secrets): {shown}"
        )


def check_manifest(manifest: str, errors: list[str]) -> None:
    """BE-93 (PLT-01, PLT-21, PLT-12, §8.11; D-APK-6): the Android manifest."""
    try:
        root = ET.fromstring(manifest)
    except ET.ParseError as exc:
        errors.append(f"AndroidManifest.xml: not well-formed XML ({exc})")
        return
    if root.tag != "manifest":
        errors.append("AndroidManifest.xml: the root element must be <manifest>")
        return

    declared: dict[str, ET.Element] = {}
    for element in root.findall("uses-permission"):
        name = element.get(A + "name")
        if name is None:
            errors.append("AndroidManifest.xml: a <uses-permission> carries no android:name")
            continue
        if name in declared:
            errors.append(f"AndroidManifest.xml: {name} is declared twice")
        declared[name] = element
    remaining = dict(declared)
    for name, max_sdk in EXPECTED_PERMISSIONS.items():
        element = remaining.pop(name, None)
        short = name.rsplit(".", 1)[-1]
        is_be99 = name in BE99_PERMISSIONS
        is_cluster = name in CLUSTER_PERMISSIONS
        is_local_network = name == "android.permission.ACCESS_LOCAL_NETWORK"
        if element is None:
            if is_local_network:
                errors.append(
                    f"AndroidManifest.xml: missing <uses-permission android:name=\"{name}\" /> "
                    "(issue 459: an app targeting API 37 needs ACCESS_LOCAL_NETWORK for "
                    "NsdManager and LAN access — Android 17 blocks the local network by "
                    "default)"
                )
            elif is_cluster:
                errors.append(
                    f"AndroidManifest.xml: missing <uses-permission android:name=\"{name}\" /> "
                    "(CLU-01: the link-class read via ConnectivityManager needs "
                    "ACCESS_NETWORK_STATE)"
                )
            elif is_be99:
                errors.append(
                    f"AndroidManifest.xml: missing <uses-permission android:name=\"{name}\" /> "
                    "(BE-99: the recording foreground service's permission set — "
                    "POST_NOTIFICATIONS, FOREGROUND_SERVICE, "
                    "FOREGROUND_SERVICE_CONNECTED_DEVICE, WAKE_LOCK)"
                )
            else:
                errors.append(
                    f"AndroidManifest.xml: missing <uses-permission android:name=\"{name}\" /> "
                    "(BE-93: the phone's Bluetooth/location permission set)"
                )
            continue
        got_max = element.get(A + "maxSdkVersion")
        if max_sdk is None and got_max is not None:
            if is_local_network:
                errors.append(
                    f"AndroidManifest.xml: android.permission.{short} must carry no "
                    f"android:maxSdkVersion (got {got_max!r}) — issue 459: Android 17 "
                    "blocks the local network for an app targeting API 37, so the "
                    "permission stays declared on every API level"
                )
            elif is_cluster:
                errors.append(
                    f"AndroidManifest.xml: android.permission.{short} must carry no "
                    f"android:maxSdkVersion (got {got_max!r}) — the link-class read "
                    "applies on every API level the app supports (CLU-01)"
                )
            elif is_be99:
                errors.append(
                    f"AndroidManifest.xml: android.permission.{short} must carry no "
                    f"android:maxSdkVersion (got {got_max!r}) — the recording foreground "
                    "service's permission applies on every API level the app supports "
                    "(BE-99, D-APK-12 (1), (3), (5))"
                )
            else:
                errors.append(
                    f"AndroidManifest.xml: android.permission.{short} must carry no "
                    f"android:maxSdkVersion (got {got_max!r}) — the scan is unfiltered "
                    "(ScanFilter::default()), so the permission stays declared on every API "
                    "level (§8.11, BE-93)"
                )
        if max_sdk is not None and got_max != max_sdk:
            errors.append(
                f"AndroidManifest.xml: android.permission.{short} must declare "
                f"android:maxSdkVersion=\"{max_sdk}\" (got {got_max!r}) — the legacy "
                "Bluetooth permissions apply below API 31 only (BE-93)"
            )
        flags = element.get(A + "usesPermissionFlags")
        if flags is not None:
            if is_local_network:
                errors.append(
                    f"AndroidManifest.xml: {name} must not carry "
                    f"android:usesPermissionFlags={flags!r} — issue 459: the local-network "
                    "permission is a plain runtime permission of the NEARBY_DEVICES group"
                )
            elif is_cluster:
                errors.append(
                    f"AndroidManifest.xml: {name} must not carry "
                    f"android:usesPermissionFlags={flags!r} — ACCESS_NETWORK_STATE is a "
                    "normal install-time permission with no flags (CLU-01)"
                )
            elif is_be99:
                errors.append(
                    f"AndroidManifest.xml: {name} must not carry "
                    f"android:usesPermissionFlags={flags!r} — the recording foreground "
                    "service's permission set declares no permission flags (BE-99)"
                )
            else:
                errors.append(
                    f"AndroidManifest.xml: {name} must not carry "
                    f"android:usesPermissionFlags={flags!r} — the scan is unfiltered "
                    "(ScanFilter::default()), so neverForLocation cannot be asserted (BE-93)"
                )
    for name in sorted(remaining):
        errors.append(
            f"AndroidManifest.xml: unexpected permission {name} — BE-93/BE-99 fix the "
            "manifest's permission set (INTERNET, BLUETOOTH_SCAN, BLUETOOTH_CONNECT, "
            "BLUETOOTH/BLUETOOTH_ADMIN at maxSdkVersion 30, ACCESS_FINE_LOCATION, "
            "POST_NOTIFICATIONS, FOREGROUND_SERVICE, FOREGROUND_SERVICE_CONNECTED_DEVICE, "
            "WAKE_LOCK, ACCESS_NETWORK_STATE, ACCESS_LOCAL_NETWORK); a change belongs in "
            "the gate first"
        )

    features: dict[str, str | None] = {}
    for element in root.findall("uses-feature"):
        name = element.get(A + "name")
        if name is not None:
            features[name] = element.get(A + "required")
    for name in ("android.hardware.bluetooth_le", "android.software.leanback"):
        if name not in features:
            errors.append(
                f"AndroidManifest.xml: missing <uses-feature android:name=\"{name}\" "
                "android:required=\"false\" /> (BE-93, PLT-12: the app stays installable "
                "without the hardware)"
            )
        elif features[name] != "false":
            if name == "android.hardware.bluetooth_le":
                errors.append(
                    "AndroidManifest.xml: android.hardware.bluetooth_le must be "
                    f"android:required=\"false\" (got {features[name]!r}) — required=\"true\" "
                    "would block the install on a device without a radio (BE-93, PLT-12)"
                )
            else:
                errors.append(
                    f"AndroidManifest.xml: {name} must be android:required=\"false\" "
                    f"(got {features[name]!r})"
                )

    application = root.find("application")
    if application is None:
        errors.append("AndroidManifest.xml: missing <application>")
        return
    # BE-99 (PLT-22; D-APK-12 (1)): exactly one <service> — .RideRecordingService,
    # android:foregroundServiceType="connectedDevice" (one type only), not
    # exported. No second <service>, no <receiver>.
    services = application.findall("service")
    if not services:
        errors.append(
            "AndroidManifest.xml: missing the one <service "
            f'android:name="{RIDE_SERVICE_NAME}" '
            f'android:foregroundServiceType="{RIDE_SERVICE_TYPE}" '
            'android:exported="false" /> — the recording foreground service '
            "(BE-99, PLT-22, D-APK-12 (1))"
        )
    elif len(services) > 1:
        names = ", ".join(s.get(A + "name") or "?" for s in services)
        errors.append(
            "AndroidManifest.xml: exactly one <service> may be declared — the recording "
            f"foreground service {RIDE_SERVICE_NAME}; found {len(services)}: {names} "
            "(BE-99: no second service)"
        )
    for service in services:
        service_name = service.get(A + "name")
        if len(services) == 1 and service_name != RIDE_SERVICE_NAME:
            errors.append(
                "AndroidManifest.xml: the one <service> must be "
                f'android:name="{RIDE_SERVICE_NAME}" (got {service_name!r}) — the '
                "recording foreground service (BE-99, D-APK-12 (1))"
            )
        service_type = service.get(A + "foregroundServiceType")
        if service_type != RIDE_SERVICE_TYPE:
            errors.append(
                f"AndroidManifest.xml: {service_name or '<service>'} must declare "
                f'android:foregroundServiceType="{RIDE_SERVICE_TYPE}" and one type only '
                f"(got {service_type!r}) — D-APK-12 (1): connectedDevice is the one "
                "type; health, dataSync and location are rejected (BE-99, PLT-22)"
            )
        service_exported = service.get(A + "exported")
        if service_exported != "false":
            errors.append(
                f"AndroidManifest.xml: {service_name or '<service>'} must declare "
                f'android:exported="false" (got {service_exported!r}) — the recording '
                "foreground service is not an exported component (BE-99)"
            )
    for element in application.findall("receiver"):
        errors.append(
            "AndroidManifest.xml: no <receiver> may be declared — BE-99 fixes the "
            "component set to the launcher activity, the FileProvider and the one "
            f"service {RIDE_SERVICE_NAME} (got {element.get(A + 'name') or '?'})"
        )
    exported: list[tuple[str, str]] = []
    for tag in ("activity", "activity-alias", "service", "receiver", "provider"):
        for element in application.findall(tag):
            if element.get(A + "exported") == "true":
                exported.append((tag, element.get(A + "name") or "?"))
    if exported != [("activity", LAUNCHER_ACTIVITY)]:
        shown = ", ".join(f"{tag} {name}" for tag, name in exported) or "none"
        errors.append(
            "AndroidManifest.xml: only the generated launcher activity .MainActivity may be "
            f"exported — exported components: {shown} (BE-93)"
        )
    launcher = application.find("activity")
    if launcher is not None:
        intents = launcher.findall("intent-filter")
        has_main = any(
            any(a.get(A + "name") == "android.intent.action.MAIN" for a in intent.findall("action"))
            and any(
                c.get(A + "name") == "android.intent.category.LAUNCHER"
                for c in intent.findall("category")
            )
            for intent in intents
        )
        if not has_main:
            errors.append(
                "AndroidManifest.xml: .MainActivity lost its MAIN/LAUNCHER intent filter "
                "(the generated launcher activity must stay the one exported component)"
            )


def check_proguard(proguard: str, errors: list[str]) -> None:
    """BE-93 (D-APK-6, Q54 = a) and issue #434: every JNI-reached class keeps
    its name — btleplug's Java part and the phone's own `Probe` /
    `RideRecordingService` (R8 renames every method the Rust side looks up by
    name; the release APK of v0.1.20 lost all eleven names that way)."""
    rules = {line.strip() for line in proguard.splitlines()}
    for rule in REQUIRED_KEEP_RULES:
        if rule not in rules:
            errors.append(
                f"proguard-rules.pro: missing the keep rule `{rule}` — the class it "
                "names is reached over JNI by class and method name and must survive "
                "minification (BE-93, D-APK-6, Q54 = a; #434: the R8-minified release "
                "APK of v0.1.20 lost every JNI method of Probe/RideRecordingService)"
            )


def check_no_location_api(app_sources: dict[str, str], errors: list[str]) -> None:
    """§8.11: the app's own sources never name a location API (BE-93)."""
    for path in sorted(app_sources):
        text = app_sources[path]
        for token in LOCATION_API_TOKENS:
            if token in text:
                errors.append(
                    f"app source {path} names the location API token `{token}` — the app "
                    "records no position and uses no location API (§8.11, BE-93)"
                )


def check_ble_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """BE-95 (D-APK-6, Q54 = a): btleplug's init runs from the activity."""
    ble = app_sources.get(BLE_KT_REL)
    if ble is None:
        errors.append(
            f"{BLE_KT_REL} is missing — Ble.kt is the Android side of btleplug's "
            "platform init (BE-95, D-APK-6, Q54 = a)"
        )
    else:
        if "external fun nativeInit" not in ble:
            errors.append(
                f"{BLE_KT_REL}: missing `external fun nativeInit` — the JNI entry of "
                "btleplug's platform init (BE-95)"
            )
        if "contextClassLoader" not in ble:
            errors.append(
                f"{BLE_KT_REL}: missing the contextClassLoader assignment — btleplug "
                "looks its Java classes up through the thread's context class loader "
                "(BE-95, D-APK-6)"
            )
    activity = app_sources.get(MAIN_ACTIVITY_REL)
    if activity is None:
        errors.append(
            f"{MAIN_ACTIVITY_REL} is missing — MainActivity calls Ble.init() "
            "(BE-95)"
        )
    else:
        call = activity.find("Ble.init()")
        if call == -1:
            errors.append(
                f"{MAIN_ACTIVITY_REL}: missing `Ble.init()` — btleplug::platform::init "
                "runs on the activity's Java thread in MainActivity.onCreate (BE-95, "
                "D-APK-6, Q54 = a)"
            )
        else:
            after = activity.find("super.onCreate(savedInstanceState)")
            if after != -1 and call < after:
                errors.append(
                    f"{MAIN_ACTIVITY_REL}: `Ble.init()` must run after "
                    "`super.onCreate(savedInstanceState)` — the app's native library is "
                    "loaded in super.onCreate (BE-95)"
                )


def check_secret_store_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """BE-96 (Q57 = b, D-APK-7): the Android credential store opens from the
    application context the activity hands over."""
    secrets = app_sources.get(SECRETS_KT_REL)
    if secrets is None:
        errors.append(
            f"{SECRETS_KT_REL} is missing — Secrets.kt is the JNI entry the Android "
            "credential store opens its vault from (BE-96, Q57 = b, D-APK-7)"
        )
    else:
        if "external fun nativeInit(context: Context)" not in secrets:
            errors.append(
                f"{SECRETS_KT_REL}: missing `external fun nativeInit(context: Context)` — "
                "the JNI entry of the Android credential store (BE-96)"
            )
        if "applicationContext" not in secrets:
            errors.append(
                f"{SECRETS_KT_REL}: missing the applicationContext hand-over — the store "
                "keeps the context for the process's life (BE-96)"
            )
    activity = app_sources.get(MAIN_ACTIVITY_REL)
    if activity is None:
        errors.append(
            f"{MAIN_ACTIVITY_REL} is missing — MainActivity calls Secrets.init "
            "(BE-96)"
        )
    else:
        call = activity.find("Secrets.init(applicationContext)")
        if call == -1:
            errors.append(
                f"{MAIN_ACTIVITY_REL}: missing `Secrets.init(applicationContext)` — the "
                "Android credential store opens from the app context in "
                "MainActivity.onCreate (BE-96, Q57 = b, D-APK-7)"
            )
        else:
            after = activity.find("super.onCreate(savedInstanceState)")
            if after != -1 and call < after:
                errors.append(
                    f"{MAIN_ACTIVITY_REL}: `Secrets.init(applicationContext)` must run "
                    "after `super.onCreate(savedInstanceState)` (BE-96)"
                )


def check_ride_recording_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """BE-100 (PLT-22, PLT-21, PLT-12, §8.11, D-APK-12): the recording
    foreground service class and the probe glue it extends."""
    service = app_sources.get(RIDE_SERVICE_KT_REL)
    if service is None:
        errors.append(
            f"{RIDE_SERVICE_KT_REL} is missing — RideRecordingService.kt is the recording "
            "foreground service class (BE-100, PLT-22, D-APK-12)"
        )
    else:
        for token, label in RIDE_SERVICE_TOKENS:
            if token not in service:
                errors.append(
                    f"{RIDE_SERVICE_KT_REL}: missing {label} (`{token}`) — BE-100 fixes the "
                    "recording foreground service mechanism"
                )
        if RIDE_SERVICE_STICKY_FORBIDDEN in service:
            errors.append(
                f"{RIDE_SERVICE_KT_REL}: carries `{RIDE_SERVICE_STICKY_FORBIDDEN}` — the "
                "recording foreground service must return START_NOT_STICKY (BE-103, "
                "D-APK-12 (6)): a system-restarted service would post a phantom notification "
                "and start an empty ride; the killed ride is reopened by the app's own "
                "startup recovery (`recover_unfinished_ride`, GapCause::AppRestart)"
            )
    probe = app_sources.get(PROBE_KT_REL)
    if probe is None:
        errors.append(
            f"{PROBE_KT_REL} is missing — the host probe glue carries the notifications "
            "state and the running activity the service bridge starts from (BE-100)"
        )
    else:
        for token, label in PROBE_KT_TOKENS:
            if token not in probe:
                errors.append(
                    f"{PROBE_KT_REL}: missing {label} (`{token}`) — BE-100 extends the host "
                    "probe glue"
                )


def check_screen_awake_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """BE-101 (PLT-22, D-APK-12 (4)): the screen-awake glue in the Kotlin
    bridge — `Probe.setScreenAwake(awake)` sets or clears
    `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON` on the running activity's
    window (never in a service; nothing cleared on background)."""
    probe = app_sources.get(PROBE_KT_REL)
    if probe is None:
        errors.append(
            f"{PROBE_KT_REL} is missing — the host probe glue carries the "
            "screen-awake window flag (BE-101, PLT-22)"
        )
    else:
        for token, label in SCREEN_AWAKE_KT_TOKENS:
            if token not in probe:
                errors.append(
                    f"{PROBE_KT_REL}: missing {label} (`{token}`) — BE-101 fixes the "
                    "screen-awake window flag mechanism"
                )


def check_radio_signal_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """BE-104 (PLT-22, DEV-06, D-APK-12 (7)): the OS suspension signal in the
    Kotlin `Radio` object — the Bluetooth adapter state broadcast and the
    activity lifecycle — and its MainActivity hooks."""
    radio = app_sources.get(RADIO_KT_REL)
    if radio is None:
        errors.append(
            f"{RADIO_KT_REL} is missing — Radio.kt is the OS suspension signal "
            "the shell forwards to note_os_suspended / note_os_resumed (BE-104, "
            "PLT-22, D-APK-12 (7))"
        )
    else:
        for token, label in RADIO_KT_TOKENS:
            if token not in radio:
                errors.append(
                    f"{RADIO_KT_REL}: missing {label} (`{token}`) — BE-104 fixes the "
                    "adapter-state and lifecycle tokens of the suspended-radio signal"
                )
    activity = app_sources.get(MAIN_ACTIVITY_REL)
    if activity is None:
        errors.append(
            f"{MAIN_ACTIVITY_REL} is missing — MainActivity wires the radio signal "
            "into the activity (BE-104)"
        )
    else:
        for token, label in RADIO_ACTIVITY_TOKENS:
            if token not in activity:
                errors.append(
                    f"{MAIN_ACTIVITY_REL}: missing {label} (`{token}`) — BE-104 wires "
                    "the adapter state broadcast and the activity's stop/resume to "
                    "the shell"
                )


def check_cluster_discovery_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """Cluster-Sync-MVP (CLU-01, PLT-20): the Android NSD bridge in the Kotlin
    `ClusterDiscovery` object — the platform NsdManager, the service type, the
    TXT attributes, the resolve/lost callbacks and the link-class read — and
    its MainActivity hook."""
    cluster = app_sources.get(CLUSTER_KT_REL)
    if cluster is None:
        errors.append(
            f"{CLUSTER_KT_REL} is missing — ClusterDiscovery.kt is the Android NSD "
            "bridge behind the cluster discovery port (CLU-01, PLT-20)"
        )
    else:
        for token, label in CLUSTER_KT_TOKENS:
            if token not in cluster:
                errors.append(
                    f"{CLUSTER_KT_REL}: missing {label} (`{token}`) — CLU-01/PLT-20 fix "
                    "the platform NSD discovery mechanism"
                )
    activity = app_sources.get(MAIN_ACTIVITY_REL)
    if activity is None:
        errors.append(
            f"{MAIN_ACTIVITY_REL} is missing — MainActivity attaches the cluster NSD "
            "bridge (CLU-01)"
        )
    else:
        for token, label in CLUSTER_ACTIVITY_TOKENS:
            if token not in activity:
                errors.append(
                    f"{MAIN_ACTIVITY_REL}: missing {label} (`{token}`) — CLU-01 attaches "
                    "the Android NSD bridge with the application context"
                )


def check_safe_area_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """Issue 430 (card t_395e53df): the edge-to-edge WindowInsets bridge in
    the Kotlin `SafeArea` object and its MainActivity hooks."""
    bridge = app_sources.get(SAFE_AREA_KT_REL)
    if bridge is None:
        errors.append(
            f"{SAFE_AREA_KT_REL} is missing — SafeArea.kt is the WindowInsets bridge "
            "into the WebView page (issue 430)"
        )
    else:
        for token, label in SAFE_AREA_KT_TOKENS:
            if token not in bridge:
                errors.append(
                    f"{SAFE_AREA_KT_REL}: missing {label} (`{token}`) — issue 430/457 "
                    "fixed the WindowInsets bridge mechanism"
                )
        if "android.R.id.content" in bridge:
            errors.append(
                f"{SAFE_AREA_KT_REL}: binds the WindowInsets listener to "
                "`android.R.id.content` — issue 457 moved it to "
                "activity.window.decorView (AppCompat declares a second content id; "
                "the decor view is the view that receives the window insets)"
            )
    activity = app_sources.get(MAIN_ACTIVITY_REL)
    if activity is None:
        errors.append(
            f"{MAIN_ACTIVITY_REL} is missing — MainActivity wires the insets bridge "
            "into the activity (issue 430)"
        )
    else:
        for token, label in SAFE_AREA_ACTIVITY_TOKENS:
            if token not in activity:
                errors.append(
                    f"{MAIN_ACTIVITY_REL}: missing {label} (`{token}`) — issue 430 wires "
                    "the decor view's insets and the WebView hook into the page"
                )
        super_at = activity.find("super.onCreate(savedInstanceState)")
        edge_at = activity.find("enableEdgeToEdge()")
        attach_at = activity.find("SafeArea.attach(this)")
        if super_at < 0 or edge_at < 0 or edge_at < super_at:
            errors.append(
                f"{MAIN_ACTIVITY_REL}: enableEdgeToEdge() must run after "
                "super.onCreate(savedInstanceState) — issue 457: the documented AndroidX "
                "order (the content root AppCompat builds in super.onCreate must exist "
                "before edge-to-edge wraps the decor view)"
            )
        if edge_at >= 0 and attach_at >= 0 and attach_at < edge_at:
            errors.append(
                f"{MAIN_ACTIVITY_REL}: SafeArea.attach(this) must run after "
                "enableEdgeToEdge() — issue 457 keeps the onCreate order "
                "super.onCreate -> enableEdgeToEdge -> ... -> SafeArea.attach"
            )


def check_dependency_verification(metadata: str | None, errors: list[str]) -> None:
    """text:S8569: the committed Gradle dependency verification metadata.

    SonarCloud's `text:S8569` (VULNERABILITY, MAJOR) on
    `gen/android/build.gradle.kts`: "Dependency versions are not predictable if
    the lock file (gradle.lockfile or gradle/verification-metadata.xml) is
    missing". The file is produced by a real Gradle run inside the
    `android (apk, aarch64)` job (`--write-verification-metadata sha256
    assembleUniversalRelease`), never hand-written — a guessed checksum fails
    that job with a checksum mismatch. Gradle reads the file automatically on
    every build, so the pinned AGP, Kotlin plugin and AndroidX/Material
    artifacts are verified by their sha256 checksum.
    """
    if metadata is None:
        errors.append(
            f"{VERIFICATION_METADATA_REL} is missing — text:S8569: the Gradle "
            "dependency versions are only predictable with a committed lock or "
            "verification file, produced by `--write-verification-metadata sha256`"
        )
        return
    try:
        root = ET.fromstring(metadata)
    except ET.ParseError as exc:
        errors.append(
            f"{VERIFICATION_METADATA_REL}: not well-formed XML ({exc}) — it must be "
            "the file Gradle's `--write-verification-metadata sha256` wrote"
        )
        return
    ns = f"{{{VERIFICATION_NAMESPACE}}}"
    if root.tag != f"{ns}verification-metadata":
        errors.append(
            f"{VERIFICATION_METADATA_REL}: root element must be "
            f"<verification-metadata xmlns=\"{VERIFICATION_NAMESPACE}\">, got {root.tag!r}"
        )
        return
    if root.find(f"{ns}trusted-artifacts") is not None:
        errors.append(
            f"{VERIFICATION_METADATA_REL}: carries a <trusted-artifacts> list — a "
            "blanket trust skips the checksum check and defeats text:S8569"
        )
    components = root.findall(f"{ns}components/{ns}component")
    if not components:
        errors.append(
            f"{VERIFICATION_METADATA_REL}: carries no <component> entries — the "
            "metadata file must pin the resolved dependencies (text:S8569)"
        )
        return
    verified: set[tuple[str, str, str]] = set()
    bad_checksums: list[str] = []
    without_artifact: list[str] = []
    for component in components:
        group = component.get("group") or ""
        name = component.get("name") or ""
        version = component.get("version") or ""
        coordinate = f"{group}:{name}:{version}"
        artifacts = component.findall(f"{ns}artifact")
        if not artifacts:
            without_artifact.append(coordinate)
            continue
        component_ok = True
        for artifact in artifacts:
            digest = artifact.find(f"{ns}sha256")
            value = digest.get("value") if digest is not None else None
            if value is None or re.fullmatch(r"[0-9a-f]{64}", value) is None:
                component_ok = False
                bad_checksums.append(f"{coordinate} ({artifact.get('name')})")
        if component_ok:
            verified.add((group, name, version))
    if without_artifact:
        errors.append(
            f"{VERIFICATION_METADATA_REL}: {len(without_artifact)} component(s) carry no "
            f"<artifact> checksum (e.g. {without_artifact[0]}) — every component must "
            "pin its artifacts by sha256 (text:S8569)"
        )
    if bad_checksums:
        errors.append(
            f"{VERIFICATION_METADATA_REL}: {len(bad_checksums)} artifact checksum(s) are "
            f"not a 64-hex sha256 value (e.g. {bad_checksums[0]}) — the file must be "
            "produced by Gradle's `--write-verification-metadata sha256` (text:S8569)"
        )
    for group, name, version in PINNED_GRADLE_DEPENDENCIES:
        if (group, name, version) not in verified:
            errors.append(
                f"{VERIFICATION_METADATA_REL}: {group}:{name}:{version} has no sha256 "
                "checksum entry — the build.gradle.kts dependency must stay pinned by "
                "the verification metadata (text:S8569)"
            )


def check_all(sources: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    check_config(sources["conf"], errors)
    check_apk_job(sources["platforms"], errors)
    check_other_workflows(sources["platforms"], sources["arch"], sources["ci"], errors)
    check_release_job(sources["release"], sources["plan"], errors)
    check_gen_android(sources["tracked_android"], errors)
    check_signing_gradle(sources["gradle"], errors)
    check_dependency_verification(sources["verification_metadata"], errors)
    check_gitignore(sources["gitignore"], sources["git_ignore"], errors)
    check_tracked_secrets(sources["tracked_secret_files"], errors)
    check_manifest(sources["manifest"], errors)
    check_proguard(sources["proguard"], errors)
    check_no_location_api(sources["app_sources"], errors)
    check_ble_wiring(sources["app_sources"], errors)
    check_secret_store_wiring(sources["app_sources"], errors)
    check_ride_recording_wiring(sources["app_sources"], errors)
    check_screen_awake_wiring(sources["app_sources"], errors)
    check_radio_signal_wiring(sources["app_sources"], errors)
    check_cluster_discovery_wiring(sources["app_sources"], errors)
    check_safe_area_wiring(sources["app_sources"], errors)
    check_page_size_gate(sources, errors)
    return errors


APK_JOB_FIXTURE = """  android-apk:
    name: android (apk, aarch64)
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: '17'
      - uses: android-actions/setup-android@v3
        with:
          packages: platform-tools
      - uses: nttld/setup-ndk@v1
        id: ndk
        with:
          ndk-version: r27d
      - name: Install SDK packages
        run: |
          COMPILE_SDK=37
          BUILD_TOOLS=36.0.0
          if [ -f "$GEN_GRADLE" ]; then
            COMPILE_SDK="$(sed -n 's/^[[:space:]]*compileSdk[[:space:]]*=[[:space:]]*\\([0-9][0-9.]*\\).*/\\1/p' "$GEN_GRADLE" | head -n 1)"
          fi
          sdkmanager "platform-tools" "platforms;android-37.0" "build-tools;${BUILD_TOOLS}"
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-linux-android
      - uses: actions/setup-node@v4
        with:
          node-version: 24
      - name: Build ui
        working-directory: ui
        run: |
          npm ci
          npm run build
      - run: test -s ui/dist/index.html
      - run: cargo install --locked tauri-cli --version '^2'
      - name: Assert the committed gen/android tree
        run: |
          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml
          test -f apps/phone/src-tauri/gen/android/app/build.gradle.kts
          test -f apps/phone/src-tauri/gen/android/gradlew
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/MainActivity.kt
          test -f apps/phone/src-tauri/gen/android/gradle/verification-metadata.xml
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Ble.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Secrets.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/RideRecordingService.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Radio.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/SafeArea.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/ClusterDiscovery.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/com/nonpolynomial/btleplug/android/impl/Adapter.java
      - run: python3 scripts/android-version.py --write apps/phone/src-tauri/gen/android/app/tauri.properties
      - name: Configure release signing from GitHub Secrets (BE-97, D-APK-8)
        env:
          ANDROID_KEY_BASE64: ${{ secrets.ANDROID_KEY_BASE64 }}
          ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}
          ANDROID_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}
          ANDROID_SIGNING_REQUIRED: ${{ github.ref_type == 'tag' }}
        run: |
          set -euo pipefail
          PROPERTIES="apps/phone/src-tauri/gen/android/keystore.properties"
          rm -f "$PROPERTIES" "$RUNNER_TEMP/keystore.jks"
          missing=0
          for name in ANDROID_KEY_BASE64 ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
            if [ -z "${!name:-}" ]; then
              missing=$((missing + 1))
            fi
          done
          if [ "$missing" -eq 0 ]; then
            umask 077
            printf '%s' "$ANDROID_KEY_BASE64" | base64 -d > "$RUNNER_TEMP/keystore.jks"
            test -s "$RUNNER_TEMP/keystore.jks"
            printf 'keyAlias=%s\\npassword=%s\\nstoreFile=%s\\n' "$ANDROID_KEY_ALIAS" "$ANDROID_KEY_PASSWORD" "$RUNNER_TEMP/keystore.jks" > "$PROPERTIES"
            echo "APK_SIGNED=1" >> "$GITHUB_ENV"
            echo "Signing secrets present"
          elif [ "$missing" -eq 3 ]; then
            if [ "${ANDROID_SIGNING_REQUIRED:-false}" = "true" ]; then
              echo "::error::this run requires the release signing secrets (D-APK-8)"
              exit 1
            fi
            echo "APK_SIGNED=0" >> "$GITHUB_ENV"
            echo "No signing secrets configured — building an UNSIGNED APK (BE-97: a PR/main run without the secrets builds unsigned and says so)."
          else
            echo "::error::partial signing configuration"
            exit 1
          fi
      - name: Build APK
        env:
          NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}
        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci
      - name: Assert
        run: |
          aapt2 dump badging "$APK" | tee "$BADGING"
          grep -q "^package: name='de.xy8000.statsbiker' versionCode='${VERSION_CODE}' versionName='${VERSION_NAME}'" "$BADGING"
          grep -q "^minSdkVersion:'24'$" "$BADGING"
          aapt2 dump permissions "$APK" | tee "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.BLUETOOTH_SCAN'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.BLUETOOTH_CONNECT'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.ACCESS_FINE_LOCATION'" "$PERMISSIONS"
          grep -q "^[[:space:]]*uses-feature-not-required: name='android.hardware.bluetooth_le'" "$BADGING"
          ! grep -q "^[[:space:]]*uses-feature: name='android.hardware.bluetooth_le'" "$BADGING"
          grep -q "^uses-permission: name='android.permission.POST_NOTIFICATIONS'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.FOREGROUND_SERVICE'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.WAKE_LOCK'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.ACCESS_NETWORK_STATE'" "$PERMISSIONS"
          "$AAPT2" dump xmltree --file AndroidManifest.xml "$APK" | tee "$XMLTREE"
          SERVICE_COUNT="$(grep -cE '^[[:space:]]*E: service( |$)' "$XMLTREE" || true)"
          test "$SERVICE_COUNT" = "1"
          awk '/^[[:space:]]*E: service( |$)/ { capture = 1; next } capture && /^[[:space:]]*E: / { exit } capture { print }' "$XMLTREE" > "$SERVICE_XML"
          grep -qE '^[[:space:]]*A: [^ ]*:name\\(0x01010003\\)="de\\.xy8000\\.statsbiker\\.RideRecordingService"' "$SERVICE_XML"
          grep -qE '^[[:space:]]*A: [^ ]*:exported\\(0x01010010\\)=false$' "$SERVICE_XML"
          grep -qE '^[[:space:]]*A: [^ ]*:foregroundServiceType\\(0x01010599\\)=0x00000010$' "$SERVICE_XML"
          unzip -p "$APK" 'classes*.dex' | strings -a > "$DEX_STRINGS"
          grep -qF 'Lcom/nonpolynomial/btleplug/android/impl/Adapter;' "$DEX_STRINGS"
          grep -qF 'Lcom/nonpolynomial/btleplug/android/impl/Peripheral;' "$DEX_STRINGS"
          grep -qF 'Lio/github/gedgygedgy/rust/ops/FnAdapter;' "$DEX_STRINGS"
          grep -qF 'Lio/github/gedgygedgy/rust/stream/Stream;' "$DEX_STRINGS"
          grep -qF 'Lde/xy8000/statsbiker/RideRecordingService;' "$DEX_STRINGS"
          grep -qF 'Lde/xy8000/statsbiker/ClusterDiscovery;' "$DEX_STRINGS"
          unzip -l "$APK" > "$APK_LISTING"
          grep -qF 'lib/arm64-v8a/libsb_shell_phone_lib.so' "$APK_LISTING"
      - name: Assert the release signer with apksigner (BE-97, D-APK-8)
        env:
          ANDROID_CERT_SHA256: ${{ vars.ANDROID_CERT_SHA256 }}
        run: |
          set -euo pipefail
          if [ "${APK_SIGNED:-0}" = "1" ]; then
            "$APKSIGNER" verify --print-certs --verbose "$APK" | tee "$SIGNER_OUT"
            grep -qx 'Verifies' "$SIGNER_OUT"
            case "$APK" in *-unsigned.apk) exit 1 ;; esac
            ACTUAL="$(sed -n 's/^Signer #1 certificate SHA-256 digest: *//p' "$SIGNER_OUT")"
            if [ "$ACTUAL" != "$ANDROID_CERT_SHA256" ]; then exit 1; fi
          else
            case "$APK" in *-unsigned.apk) echo "APK is UNSIGNED" ;; *) exit 1 ;; esac
          fi
      - name: Assert the APK launch invariants (16 KB page size, JNI symbols, embedded frontend, signature)
        run: python3 scripts/apk_launch_test.py "$RUNNER_TEMP/$APK_ASSET"
      - uses: actions/upload-artifact@v4
        with:
          name: statsbiker-${{ env.VERSION_NAME }}-android-arm64-v8a
          path: statsbiker-${VERSION_NAME}-android-arm64-v8a.apk
      - name: Remove the decoded keystore and keystore.properties
        if: always()
        run: |
          rm -f apps/phone/src-tauri/gen/android/keystore.properties "$RUNNER_TEMP/keystore.jks" "$RUNNER_TEMP/apksigner.txt"
"""

VALID_MANIFEST = """<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.BLUETOOTH_SCAN" />
    <uses-permission android:name="android.permission.BLUETOOTH_CONNECT" />
    <uses-permission android:name="android.permission.BLUETOOTH" android:maxSdkVersion="30" />
    <uses-permission android:name="android.permission.BLUETOOTH_ADMIN" android:maxSdkVersion="30" />
    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE" />
    <uses-permission android:name="android.permission.WAKE_LOCK" />
    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />
    <uses-permission android:name="android.permission.ACCESS_LOCAL_NETWORK" />
    <uses-feature android:name="android.hardware.bluetooth_le" android:required="false" />
    <uses-feature android:name="android.software.leanback" android:required="false" />
    <application
        android:icon="@mipmap/ic_launcher"
        android:label="@string/app_name"
        android:theme="@style/Theme.sb_shell_phone"
        android:usesCleartextTraffic="${usesCleartextTraffic}">
        <activity
            android:name=".MainActivity"
            android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
        <service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />
        <provider
          android:name="androidx.core.content.FileProvider"
          android:authorities="${applicationId}.fileprovider"
          android:exported="false"
          android:grantUriPermissions="true">
          <meta-data
            android:name="android.support.FILE_PROVIDER_PATHS"
            android:resource="@xml/file_paths" />
        </provider>
    </application>
</manifest>
"""

VALID_PROGUARD = """# btleplug's Android Java part (BE-93)
-keep class com.nonpolynomial.** { *; }
-keep class io.github.gedgygedgy.** { *; }
# the phone's own JNI-reached classes (#434)
-keep class de.xy8000.statsbiker.Probe { *; }
-keep class de.xy8000.statsbiker.RideRecordingService { *; }
-keep class de.xy8000.statsbiker.ClusterDiscovery { *; }
"""

VALID_GRADLE = """import java.util.Properties

val keystorePropertiesFile = rootProject.file("keystore.properties")
val keystoreProperties = Properties().apply {
    if (keystorePropertiesFile.exists()) {
        keystorePropertiesFile.inputStream().use { load(it) }
    }
}
val hasReleaseKeystore = keystorePropertiesFile.exists()

android {
    signingConfigs {
        if (hasReleaseKeystore) {
            create("release") {
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("password")
                storeFile = file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("password")
            }
        }
    }
    buildTypes {
        getByName("release") {
            if (hasReleaseKeystore) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }
}

"""

# text:S8569: the committed Gradle dependency verification metadata fixture —
# one <component> per pinned build.gradle.kts coordinate with a 64-hex sha256.
VALID_VERIFICATION_METADATA = (
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    f'<verification-metadata xmlns="{VERIFICATION_NAMESPACE}">\n'
    "   <configuration>\n"
    "      <verify-metadata>true</verify-metadata>\n"
    "      <verify-signatures>false</verify-signatures>\n"
    "   </configuration>\n"
    "   <components>\n"
    + "".join(
        f'      <component group="{group}" name="{name}" version="{version}">\n'
        f'         <artifact name="{name}-{version}.jar">\n'
        f'            <sha256 value="{"0" * 64}" origin="Generated by Gradle"/>\n'
        "         </artifact>\n"
        "      </component>\n"
        for group, name, version in PINNED_GRADLE_DEPENDENCIES
    )
    + "   </components>\n"
    "</verification-metadata>\n"
)

RELEASE_FIXTURE = """jobs:
  build:
    name: build, package and verify (linux x86_64)
    steps:
      - uses: actions/checkout@v4
      - run: cargo build --release --locked -p sb-shell-laptop --features shell,ble,custom-protocol
      - name: Package the runnable artifact
        run: |
          set -euo pipefail
          name="statsbiker-${VERSION}-linux-x86_64"
          tar -C "$stage" -czf "${name}.tar.gz" "${name}"
          mv "${name}.tar.gz" dist/
          (cd dist && sha256sum "${name}.tar.gz" > "${name}.tar.gz.sha256")
      - name: Build the Linux AppImage (Tauri v2 bundler)
        run: |
          cargo tauri build \\
            --bundles appimage \\
            --features shell,ble
      - name: Package the AppImage and its checksum
        run: |
          set -euo pipefail
          name="statsbiker-${VERSION}-linux-x86_64"
          install -m 0755 "${built[0]}" "dist/${name}.AppImage"
          (cd dist && sha256sum "${name}.AppImage" > "${name}.AppImage.sha256")
      - name: Release notes from the commits since the previous tag
        env:
          TAG: ${{ steps.version.outputs.tag }}
        run: python3 scripts/release-notes.py --tag "$TAG" --out release-notes.md
      - uses: actions/upload-artifact@v4
        with:
          name: release-assets
          path: dist/*
  android:
    name: build, sign and verify the android APK (arm64-v8a)
    needs: version
    if: ${{ !cancelled() && needs.version.result == 'skipped' }}
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          ref: ${{ needs.version.outputs.tag || inputs.rebuild_tag || github.ref_name }}
      - uses: actions/setup-python@v5
        with:
          python-version: '3.12'
      - name: Tag and the one version source must agree
        id: version
        env:
          TAG: ${{ needs.version.outputs.tag || inputs.rebuild_tag || github.ref_name }}
        run: |
          set -euo pipefail
          python3 scripts/release-version.py check --tag "$TAG"
          python3 scripts/export-version.py --check
      - uses: actions/setup-java@v4
        with:
          distribution: temurin
          java-version: '17'
      - uses: android-actions/setup-android@v3
        with:
          packages: platform-tools
      - uses: nttld/setup-ndk@v1
        id: ndk
        with:
          ndk-version: r27d
      - name: Install the Android SDK platform and build-tools the build names
        run: |
          COMPILE_SDK=37
          BUILD_TOOLS=36.0.0
          sdkmanager "platform-tools" "platforms;android-37.0" "build-tools;${BUILD_TOOLS}"
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-linux-android
      - uses: actions/setup-node@v4
        with:
          node-version: 24
      - name: Build ui
        working-directory: ui
        run: |
          npm ci
          npm run build
      - run: test -s ui/dist/index.html
      - run: cargo install --locked tauri-cli --version '^2'
      - name: Assert the committed gen/android tree
        run: |
          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml
          test -f apps/phone/src-tauri/gen/android/app/build.gradle.kts
          test -f apps/phone/src-tauri/gen/android/gradle/verification-metadata.xml
      - run: python3 scripts/android-version.py --write apps/phone/src-tauri/gen/android/app/tauri.properties
      - name: Require the release keystore from GitHub Secrets (BE-97, D-APK-8)
        env:
          ANDROID_KEY_BASE64: ${{ secrets.ANDROID_KEY_BASE64 }}
          ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}
          ANDROID_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}
        run: |
          set -euo pipefail
          PROPERTIES="apps/phone/src-tauri/gen/android/keystore.properties"
          if [ "$missing" -ne 0 ]; then
            echo "::error::refusing to build an unsigned release APK"
            exit 1
          fi
          printf '%s' "$ANDROID_KEY_BASE64" | base64 -d > "$RUNNER_TEMP/keystore.jks"
          printf 'keyAlias=%s\\npassword=%s\\nstoreFile=%s\\n' "$ANDROID_KEY_ALIAS" "$ANDROID_KEY_PASSWORD" "$RUNNER_TEMP/keystore.jks" > "$PROPERTIES"
      - name: Build the signed release APK
        env:
          NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}
        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci
      - name: Assert package, version, minSdk with aapt2/unzip
        env:
          TAG_VERSION: ${{ steps.version.outputs.version }}
        run: |
          set -euo pipefail
          DERIVED_VERSION="$(python3 scripts/android-version.py --print-version)"
          if [ "$DERIVED_VERSION" != "$TAG_VERSION" ]; then exit 1; fi
          VERSION_NAME="$TAG_VERSION"
          VERSION_CODE="$(python3 scripts/android-version.py --print-version-code)"
          "$AAPT2" dump badging "$APK" | tee "$BADGING"
          grep -q "^package: name='de.xy8000.statsbiker' versionCode='${VERSION_CODE}' versionName='${VERSION_NAME}'" "$BADGING"
          grep -q "^minSdkVersion:'24'$" "$BADGING"
          "$AAPT2" dump permissions "$APK" | tee "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.BLUETOOTH_SCAN'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.BLUETOOTH_CONNECT'" "$PERMISSIONS"
          grep -q "^uses-permission: name='android.permission.ACCESS_FINE_LOCATION'" "$PERMISSIONS"
          grep -q "^[[:space:]]*uses-feature-not-required: name='android.hardware.bluetooth_le'" "$BADGING"
          ASSET="statsbiker-${VERSION_NAME}-android-arm64-v8a.apk"
          cp "$APK" "$RUNNER_TEMP/$ASSET"
          echo "APK_ASSET=$ASSET" >> "$GITHUB_ENV"
      - name: Assert the release signer with apksigner (BE-97, D-APK-8)
        env:
          ANDROID_CERT_SHA256: ${{ vars.ANDROID_CERT_SHA256 }}
        run: |
          set -euo pipefail
          "$APKSIGNER" verify --print-certs --verbose "$APK" | tee "$SIGNER_OUT"
          ACTUAL="$(sed -n 's/^Signer #1 certificate SHA-256 digest: *//p' "$SIGNER_OUT")"
      - name: Package the APK and its checksum into dist/
        id: package
        run: |
          install -m 0644 "$RUNNER_TEMP/$APK_ASSET" "dist/$APK_ASSET"
          (cd dist && sha256sum "$APK_ASSET" > "$APK_ASSET.sha256")
          (cd dist && sha256sum -c "$APK_ASSET.sha256")
      - name: Assert the APK launch invariants (16 KB page size, JNI symbols, embedded frontend, signature)
        run: python3 scripts/apk_launch_test.py "dist/$APK_ASSET"
      - uses: actions/upload-artifact@v4
        with:
          name: release-assets-android
          path: dist/*
      - name: Remove the decoded keystore and keystore.properties
        if: always()
        run: rm -f apps/phone/src-tauri/gen/android/keystore.properties "$RUNNER_TEMP/keystore.jks" "$RUNNER_TEMP/apksigner.txt"
  release:
    name: publish the GitHub release
    needs: [version, build, android]
    if: ${{ !cancelled() && needs.version.result == 'skipped' && needs.build.result == 'success' && needs.android.result == 'success' }}
    steps:
      - uses: actions/download-artifact@v4
        with:
          name: release-assets
          path: dist
      - uses: actions/download-artifact@v4
        with:
          name: release-assets-android
          path: dist
      - name: Verify the downloaded APK and its checksum
        env:
          VERSION: ${{ needs.android.outputs.version }}
        run: |
          name="statsbiker-${VERSION}-android-arm64-v8a.apk"
          test -f "dist/$name"
          (cd dist && sha256sum -c "$name.sha256")
      - uses: softprops/action-gh-release@v2
        with:
          tag_name: ${{ needs.build.outputs.tag }}
          files: |
            dist/*.tar.gz
            dist/*.AppImage
            dist/*.apk
            dist/*.sha256
          fail_on_unmatched_files: true
"""

PLAN_FIXTURE = """# plan

## 7. How to run this plan

6. **The operator's device acceptance at the stop point after order 66** (recorded on BE-98's card):
   1. Download `statsbiker-<v>-android-arm64-v8a.apk` from the release and check `.sha256`; the footer shows `Version <v>`.
   2. Install on the Android 12+ phone (sideload or `adb install`).
   3. `Start workout` → `Choose` → `GO` (three taps).
   5. Install the next version over this one without uninstalling (same signing key).
"""


def gen_tracked_files() -> list[str]:
    """The committed gen/android project files (manifest, gradle, wrapper, activity, resources)."""
    return [
        f"{GEN_REL}/.gitignore",
        f"{GEN_REL}/build.gradle.kts",
        f"{GEN_REL}/settings.gradle",
        f"{GEN_REL}/gradle.properties",
        f"{GEN_REL}/gradlew",
        f"{GEN_REL}/gradlew.bat",
        f"{GEN_REL}/gradle/wrapper/gradle-wrapper.jar",
        f"{GEN_REL}/gradle/wrapper/gradle-wrapper.properties",
        VERIFICATION_METADATA_REL,
        f"{GEN_REL}/app/.gitignore",
        f"{GEN_REL}/app/build.gradle.kts",
        f"{GEN_REL}/app/proguard-rules.pro",
        f"{GEN_REL}/app/src/main/AndroidManifest.xml",
        f"{GEN_REL}/app/src/main/java/{APP_IDENTIFIER.replace('.', '/')}/MainActivity.kt",
        PROBE_KT_REL,
        BLE_KT_REL,
        SECRETS_KT_REL,
        RIDE_SERVICE_KT_REL,
        RADIO_KT_REL,
        SAFE_AREA_KT_REL,
        CLUSTER_KT_REL,
        *(f"{JAVA_SOURCE_REL}/{rel}" for rel in BTLEPLUG_JAVA_FILES),
        f"{GEN_REL}/app/src/main/res/values/strings.xml",
        f"{GEN_REL}/buildSrc/build.gradle.kts",
    ]


def valid_sources() -> dict[str, Any]:
    return {
        "conf": {
            "productName": PRODUCT_NAME,
            "identifier": APP_IDENTIFIER,
            "build": {
                "frontendDist": FRONTEND_DIST,
                "devUrl": DEV_URL,
                "beforeDevCommand": {"script": "npm run dev", "cwd": UI_DIR_REL},
                "beforeBuildCommand": {"script": "npm ci && npm run build", "cwd": UI_DIR_REL},
                "features": ["shell"],
            },
            "app": {"withGlobalTauri": True},
            "bundle": {
                "active": False,
                "android": {
                    "minSdkVersion": MIN_SDK,
                    "autoIncrementVersionCode": False,
                },
            },
        },
        "platforms": (
            "jobs:\n"
            "  android:\n"
            "    name: android (check, aarch64-linux-android)\n"
            "    steps:\n"
            "      - run: cargo check -p sb-shell-phone --features shell --target aarch64-linux-android --locked\n"
            "      - run: cargo check -p sb-shell-phone --features shell,sim --target aarch64-linux-android --locked\n"
            "      - run: cargo check -p sb-shell-phone --features ble --target aarch64-linux-android --locked\n"
            + APK_JOB_FIXTURE
        ),
        "arch": (
            "jobs:\n"
            "  shell:\n"
            "    steps:\n"
            "      - run: echo\n"
            "    strategy:\n"
            "      matrix:\n"
            "        package: [sb-shell-laptop, sb-shell-phone]\n"
        ),
        "ci": (
            "jobs:\n"
            "  design:\n"
            "    steps:\n"
            "      - run: |\n"
            "          python3 scripts/android-version.py --self-test\n"
            "          python3 scripts/check-android-build.py\n"
            "          python3 scripts/check-android-build.py --self-test\n"
            "          python3 scripts/apk_launch_test.py --self-test\n"
        ),
        "cargo_config": (
            "# 16 KB page size\n"
            "[target.aarch64-linux-android]\n"
            'rustflags = [\n'
            '    "-C",\n'
            '    "link-arg=-Wl,-z,max-page-size=16384",\n'
            '    "-C",\n'
            '    "link-arg=-Wl,-z,common-page-size=16384",\n'
            ']\n'
        ),
        "launch_test": (
            "#!/usr/bin/env python3\n"
            '"""APK launch gate: PT_LOAD p_align >= 0x4000, GNU_RELRO end 16 KB aligned,\n'
            "the stored/16 KB-aligned .so, the JNI symbols, the embedded frontend and the\n"
            'APK Signing Block (`APK Sig Block 42`). NDK r27d needs\n'
            '`-Wl,-z,max-page-size=16384`; --self-test builds synthetic ELF/zip fixtures."""\n'
        ),
        "gitignore": (
            "node_modules/\ndist/\nbuild/\ntarget/\n"
            "keystore.properties\n*.jks\n*.keystore\n*.idsig\n"
        ),
        "tracked_android": gen_tracked_files(),
        "tracked_secret_files": [],
        "manifest": VALID_MANIFEST,
        "proguard": VALID_PROGUARD,
        "gradle": VALID_GRADLE,
        "verification_metadata": VALID_VERIFICATION_METADATA,
        "app_sources": {
            f"{SRC_TAURI_REL}/src/lib.rs": "pub fn run() {}\n",
            MAIN_ACTIVITY_REL: (
                "class MainActivity : TauriActivity() {\n"
                "  override fun onCreate(savedInstanceState: Bundle?) {\n"
                "    super.onCreate(savedInstanceState)\n"
                "    enableEdgeToEdge()\n"
                "    Ble.init()\n"
                "    Radio.attach(applicationContext)\n"
                "    ClusterDiscovery.attach(applicationContext)\n"
                "    Secrets.init(applicationContext)\n"
                "    SafeArea.attach(this)\n"
                "  }\n"
                "  override fun onWebViewCreate(webView: WebView) {\n"
                "    super.onWebViewCreate(webView)\n"
                "    SafeArea.onWebViewCreate(webView)\n"
                "  }\n"
                "  override fun onStop() {\n"
                "    super.onStop()\n"
                "    Radio.onStop()\n"
                "  }\n"
                "  override fun onResume() {\n"
                "    super.onResume()\n"
                "    Radio.onResume()\n"
                "  }\n"
                "  override fun onDestroy() {\n"
                "    SafeArea.detach()\n"
                "    super.onDestroy()\n"
                "  }\n"
                "}\n"
            ),
            CLUSTER_KT_REL: (
                "object ClusterDiscovery {\n"
                "  private const val SERVICE_TYPE = \"_statsbiker._tcp.\"\n"
                "  // android.net.nsd.NsdManager registerService discoverServices resolveService\n"
                "  // info.setAttribute onServiceFound onServiceLost Build.MODEL\n"
                "  // ConnectivityManager TRANSPORT_WIFI TRANSPORT_ETHERNET\n"
                "  // ACCESS_LOCAL_NETWORK ContextCompat.getMainExecutor onRegistrationFailed\n"
                "}\n"
            ),
            SAFE_AREA_KT_REL: (
                "object SafeArea {\n"
                "  @JvmStatic fun attach(activity: Activity) {\n"
                "    val decor = activity.window.decorView\n"
                "    ViewCompat.setOnApplyWindowInsetsListener(decor) { _, insets ->\n"
                "      val bars = insets.getInsets(\n"
                "        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()\n"
                "      )\n"
                "      insets\n"
                "    }\n"
                "  }\n"
                "  // @JavascriptInterface addJavascriptInterface removeJavascriptInterface\n"
                "  // style.setProperty('--sb-android-inset-top', t);\n"
                "  // style.setProperty('--sb-android-inset-bottom', b);\n"
                "  // webView.evaluateJavascript(script, null)\n"
                "  // WebViewCompat.addDocumentStartJavaScript(webView, script, setOf(\"*\"))\n"
                "  // StatsBikerSafeArea\n"
                "}\n"
            ),
            RADIO_KT_REL: (
                "object Radio {\n"
                "  private val stateReceiver = object : BroadcastReceiver() {\n"
                "    override fun onReceive(context: Context?, intent: Intent?) {\n"
                "      when (intent?.getIntExtra(BluetoothAdapter.EXTRA_STATE, 0)) {\n"
                "        BluetoothAdapter.STATE_OFF, BluetoothAdapter.STATE_TURNING_OFF ->\n"
                "          nativeSignal(SUSPENDED, 0L)\n"
                "        BluetoothAdapter.STATE_ON -> nativeSignal(RESUMED, 0L)\n"
                "      }\n"
                "    }\n"
                "  }\n"
                "  // IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED)\n"
                "  // onStop { stoppedAtMs = SystemClock.elapsedRealtime() }\n"
                "  // onResume { nativeSignal(FOREGROUND, awayMs) }\n"
                "  private external fun nativeSignal(signal: Int, awayMs: Long)\n"
                "}\n"
            ),
            BLE_KT_REL: (
                "object Ble {\n"
                "  @JvmStatic fun init(): Boolean {\n"
                "    Thread.currentThread().contextClassLoader = javaClass.classLoader\n"
                "    return nativeInit()\n"
                "  }\n"
                "  private external fun nativeInit(): Boolean\n"
                "}\n"
            ),
            SECRETS_KT_REL: (
                "object Secrets {\n"
                "  @JvmStatic fun init(context: Context) {\n"
                "    nativeInit(context.applicationContext)\n"
                "  }\n"
                "  private external fun nativeInit(context: Context)\n"
                "}\n"
            ),
            PROBE_KT_REL: (
                "object Probe {\n"
                "  internal fun currentActivity(): Activity? = activity\n"
                "  @JvmStatic fun notificationsEnabled(): Boolean {\n"
                "    return NotificationManagerCompat.from(act).areNotificationsEnabled()\n"
                "  }\n"
                "  @JvmStatic fun setScreenAwake(awake: Boolean): Boolean {\n"
                "    val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON\n"
                "    act.runOnUiThread {\n"
                "      if (awake) act.window.addFlags(flag)\n"
                "      else act.window.clearFlags(flag)\n"
                "    }\n"
                "    return true\n"
                "  }\n"
                "}\n"
            ),
            RIDE_SERVICE_KT_REL: (
                "class RideRecordingService : Service() {\n"
                "  companion object {\n"
                "    fun canPromote(context: Context): Boolean = true\n"
                "    @JvmStatic fun startRecording(): Boolean {\n"
                "      ServiceCompat.startForeground(this, 1, n, "
                "ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)\n"
                "      return true\n"
                "    }\n"
                "  }\n"
                "  // NotificationChannel NotificationManager.IMPORTANCE_LOW\n"
                "  // NotificationCompat.PRIORITY_LOW setOngoing(true)\n"
                "  // PowerManager.PARTIAL_WAKE_LOCK \"StatsBiker::ride\"\n"
                "  // START_NOT_STICKY BLUETOOTH_CONNECT BLUETOOTH_SCAN\n"
                "  // stopForeground(STOP_FOREGROUND_REMOVE)\n"
                "}\n"
            ),
        },
        "release": RELEASE_FIXTURE,
        "plan": PLAN_FIXTURE,
        "git_ignore": {
            "gen_android": False,
            "gen_source": False,
            "gen_activity": False,
            "gen_wrapper": False,
            "gen_build": True,
            "gen_buildsrc_build": True,
            "gen_gradle_cache": True,
            "gen_local_properties": True,
            "gen_tauri_properties": True,
            "keystore_properties": True,
            "keystore_jks": True,
            "keystore_keystore": True,
            "keystore_idsig": True,
        },
    }


def self_test() -> list[str]:
    failures: list[str] = []
    base = valid_sources()
    if check_all(copy.deepcopy(base)):
        failures.append("clean fixture was rejected")

    def plant(label: str, mutate: Any, needle: str) -> None:
        sources = copy.deepcopy(base)
        mutate(sources)
        errors = check_all(sources)
        if not any(needle in error for error in errors):
            failures.append(f"{label} was not caught (errors: {errors})")

    # 1-2: tauri.conf.json
    plant("changed identifier", lambda s: s["conf"].__setitem__("identifier", "de.lpeters3.statsbiker"), "identifier")
    plant("changed productName", lambda s: s["conf"].__setitem__("productName", "statsbiker"), "productName")
    plant("version added", lambda s: s["conf"].__setitem__("version", "0.1.17"), "must carry no `version`")
    plant("wrong frontendDist", lambda s: s["conf"]["build"].__setitem__("frontendDist", "../ui/dist"), "frontendDist")
    plant("wrong devUrl", lambda s: s["conf"]["build"].__setitem__("devUrl", "http://localhost:1420"), "devUrl")
    plant("beforeDevCommand cwd", lambda s: s["conf"]["build"]["beforeDevCommand"].__setitem__("cwd", "../ui"), "beforeDevCommand.cwd")
    plant("beforeBuildCommand without npm ci", lambda s: s["conf"]["build"]["beforeBuildCommand"].__setitem__("script", "npm run build"), "beforeBuildCommand")
    plant("features forcing ble", lambda s: s["conf"]["build"].__setitem__("features", ["shell", "ble"]), "build.features")
    plant("withGlobalTauri false", lambda s: s["conf"]["app"].__setitem__("withGlobalTauri", False), "withGlobalTauri")
    plant("bundle.active true", lambda s: s["conf"]["bundle"].__setitem__("active", True), "bundle.active")
    plant("minSdkVersion 23", lambda s: s["conf"]["bundle"]["android"].__setitem__("minSdkVersion", 23), "minSdkVersion")
    plant("autoIncrementVersionCode true", lambda s: s["conf"]["bundle"]["android"].__setitem__("autoIncrementVersionCode", True), "autoIncrementVersionCode")
    plant("autoIncrementVersionCode dropped", lambda s: s["conf"]["bundle"]["android"].pop("autoIncrementVersionCode"), "autoIncrementVersionCode")

    # 3: the android (apk, aarch64) job
    plant("apk job missing", lambda s: s.__setitem__("platforms", s["platforms"].replace("  android-apk:", "  android-old:")), "not found")
    plant("wrong apk job name", lambda s: s.__setitem__("platforms", s["platforms"].replace("name: android (apk, aarch64)", "name: android (apk)")), APK_JOB_NAME)
    plant("no setup-java", lambda s: s.__setitem__("platforms", s["platforms"].replace("actions/setup-java@v4", "actions/setup-java@v3")), "JDK setup action")
    plant("jdk 21", lambda s: s.__setitem__("platforms", s["platforms"].replace("java-version: '17'", "java-version: '21'")), "JDK 17")
    plant("no setup-android", lambda s: s.__setitem__("platforms", s["platforms"].replace("android-actions/setup-android@v3", "actions/setup-android@v1")), "Android SDK command-line tools setup")
    plant("no platform package", lambda s: s.__setitem__("platforms", s["platforms"].replace('sdkmanager "platform-tools" "platforms;android-37.0"', 'sdkmanager "platform-tools"')), "platforms;android-")
    plant("no build-tools", lambda s: s.__setitem__("platforms", s["platforms"].replace("build-tools;${BUILD_TOOLS}", "extra")), "build-tools;")
    plant("no NDK_HOME", lambda s: s.__setitem__("platforms", s["platforms"].replace("NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}", "FOO: bar")), "NDK_HOME")
    plant("wrong NDK pin", lambda s: s.__setitem__("platforms", s["platforms"].replace("ndk-version: r27d", "ndk-version: r26b")), "r27d")
    plant("missing android rust target", lambda s: s.__setitem__("platforms", s["platforms"].replace("targets: aarch64-linux-android", "targets: x86_64-unknown-linux-gnu")), "aarch64-linux-android")
    plant("no ui build", lambda s: s.__setitem__("platforms", s["platforms"].replace("          npm ci\n          npm run build\n", "")), "ui npm ci")
    plant("no tauri-cli install", lambda s: s.__setitem__("platforms", s["platforms"].replace("cargo install --locked tauri-cli --version '^2'", "cargo install tauri-cli")), "tauri-cli install")
    plant("committed-tree assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("      - name: Assert the committed gen/android tree\n        run: |\n          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml\n          test -f apps/phone/src-tauri/gen/android/app/build.gradle.kts\n          test -f apps/phone/src-tauri/gen/android/gradlew\n          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/MainActivity.kt\n", "")), "committed AndroidManifest.xml")
    plant("gradlew assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("          test -f apps/phone/src-tauri/gen/android/gradlew\n", "")), "gradle wrapper")
    plant("MainActivity assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/MainActivity.kt\n", "")), "MainActivity.kt")
    plant("init branch back", lambda s: s.__setitem__("platforms", s["platforms"].replace("      - name: Assert the committed gen/android tree", "      - name: Init\n        run: cargo tauri android init --ci\n      - name: Assert the committed gen/android tree")), "must not carry calling `cargo tauri android init`")
    plant("init guard back", lambda s: s.__setitem__("platforms", s["platforms"].replace("      - name: Assert the committed gen/android tree\n        run: |\n          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml", "      - name: Init\n        run: |\n          if [ -d gen/android ]; then echo skip; else echo x; fi\n      - name: Assert the committed gen/android tree\n        run: |\n          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml")), "init-if-absent branch")
    plant("generated-project upload back", lambda s: s.__setitem__("platforms", s["platforms"].replace("          name: statsbiker-${{ env.VERSION_NAME }}-android-arm64-v8a", "          name: android-generated-project")), "android-generated-project upload")
    plant("init run flag back", lambda s: s.__setitem__("platforms", s["platforms"].replace("      - run: test -s ui/dist/index.html", "      - run: echo \"TAURI_ANDROID_INIT_RAN=1\" >> \"$GITHUB_ENV\"")), "run-condition for an init call")
    plant("no android-version write", lambda s: s.__setitem__("platforms", s["platforms"].replace("scripts/android-version.py --write", "scripts/other.py")), "android-version.py --write")
    plant("radio feature lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("--features shell,ble", "--features shell")), "one-ABI ble (radio) APK build")
    plant("no aapt2 badging", lambda s: s.__setitem__("platforms", s["platforms"].replace("dump badging", "dump xmltree")), "dump badging")
    plant("identifier assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("package: name='de.xy8000.statsbiker'", "package: name='de.lpeters3.statsbiker'")), "package name assertion")
    plant("versionCode assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("versionCode='${VERSION_CODE}'", "versionCode='1'")), "versionCode assertion")
    plant("versionName assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("versionName='${VERSION_NAME}'", "versionName='1.0'")), "versionName assertion")
    plant("minSdk assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("minSdkVersion:'24'", "minSdkVersion:'21'")), "minSdkVersion 24 assertion")
    plant("apk upload lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("statsbiker-${VERSION_NAME}-android-arm64-v8a.apk", "app.apk")), "APK asset name")

    # 3b: BE-97 (D-APK-8, Q53 = a) — the release signing step, the secrets used
    # and the signer assertion.
    plant(
        "signing step lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "Configure release signing from GitHub Secrets (BE-97, D-APK-8)", "Signing"
            ),
        ),
        "lost the signing step (BE-97)",
    )
    plant(
        "ANDROID_KEY_BASE64 secret lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "ANDROID_KEY_BASE64: ${{ secrets.ANDROID_KEY_BASE64 }}", "ANDROID_KEY_BASE64: x"
            ),
        ),
        "lost the ANDROID_KEY_BASE64 secret",
    )
    plant(
        "ANDROID_KEY_ALIAS secret lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}", "ANDROID_KEY_ALIAS: x"
            ),
        ),
        "lost the ANDROID_KEY_ALIAS secret",
    )
    plant(
        "ANDROID_KEY_PASSWORD secret lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "ANDROID_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}", "ANDROID_KEY_PASSWORD: x"
            ),
        ),
        "lost the ANDROID_KEY_PASSWORD secret",
    )
    plant(
        "cert variable lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "ANDROID_CERT_SHA256: ${{ vars.ANDROID_CERT_SHA256 }}", "ANDROID_CERT_SHA256: x"
            ),
        ),
        "ANDROID_CERT_SHA256 repository variable",
    )
    plant(
        "cert digest read from secrets",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "${{ vars.ANDROID_CERT_SHA256 }}", "${{ secrets.ANDROID_CERT_SHA256 }}"
            ),
        ),
        "only the three signing secrets",
    )
    plant(
        "extra secret reference",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}",
                "ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}\n"
                "          OTHER_TOKEN: ${{ secrets.OTHER_TOKEN }}",
            ),
        ),
        "only the three signing secrets",
    )
    plant(
        "keystore.properties not written",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                'PROPERTIES="apps/phone/src-tauri/gen/android/keystore.properties"',
                'PROPERTIES="$RUNNER_TEMP/keystore.properties"',
            ),
        ),
        "the gen/android/keystore.properties write",
    )
    plant(
        "base64 decode lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace("base64 -d", "cat")),
        "base64 keystore decode",
    )
    plant(
        "tag guard lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                'if [ "${ANDROID_SIGNING_REQUIRED:-false}" = "true" ]; then', "if false; then"
            ),
        ),
        "the signing-required guard",
    )
    plant(
        "unsigned notice lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "PR/main run without the secrets builds unsigned and says so", "build"
            ),
        ),
        "unsigned-build log line",
    )
    plant(
        "apksigner assertion lost",
        lambda s: s.__setitem__(
            "platforms", s["platforms"].replace("verify --print-certs --verbose", "verify")
        ),
        "apksigner verify --print-certs --verbose",
    )
    plant(
        "signer digest line lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace("Signer #1 certificate SHA-256 digest", "Signer"),
        ),
        "signer certificate SHA-256 line",
    )
    plant(
        "keystore cleanup lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                'rm -f apps/phone/src-tauri/gen/android/keystore.properties "$RUNNER_TEMP/keystore.jks" "$RUNNER_TEMP/apksigner.txt"',
                "true",
            ),
        ),
        "the keystore.properties cleanup",
    )
    plant(
        "signing secret echoed",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                'echo "APK_SIGNED=1" >> "$GITHUB_ENV"',
                'echo "$ANDROID_KEY_BASE64"\n            echo "APK_SIGNED=1" >> "$GITHUB_ENV"',
            ),
        ),
        "echoes a signing secret",
    )
    plant(
        "signing step after the build",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"]
            .replace("      - name: Configure release signing from GitHub Secrets (BE-97, D-APK-8)\n", "")
            .replace(
                "      - name: Assert the release signer with apksigner (BE-97, D-APK-8)\n",
                "      - name: Configure release signing from GitHub Secrets (BE-97, D-APK-8)\n"
                "      - name: Assert the release signer with apksigner (BE-97, D-APK-8)\n",
            ),
        ),
        "must run the signing step before",
    )

    def apksigner_after_upload(s: dict[str, Any]) -> None:
        platforms = s["platforms"]
        start = platforms.index(
            "      - name: Assert the release signer with apksigner (BE-97, D-APK-8)"
        )
        end = platforms.index("      - uses: actions/upload-artifact@v4", start)
        step = platforms[start:end]
        platforms = platforms[:start] + platforms[end:]
        platforms = platforms.replace(
            "          path: statsbiker-${VERSION_NAME}-android-arm64-v8a.apk\n",
            "          path: statsbiker-${VERSION_NAME}-android-arm64-v8a.apk\n" + step,
        )
        s["platforms"] = platforms

    plant("apksigner after the upload", apksigner_after_upload, "before the APK artifact upload")

    # 12: BE-97 — the release signing config in gen/android/app/build.gradle.kts
    plant(
        "gradle signingConfigs lost",
        lambda s: s.__setitem__("gradle", s["gradle"].replace("signingConfigs", "renamedConfigs")),
        "signingConfigs block",
    )
    plant(
        "gradle release signing config lost",
        lambda s: s.__setitem__("gradle", s["gradle"].replace('create("release")', 'create("debug")')),
        'signingConfigs { create("release")',
    )
    plant(
        "gradle keystore.properties lookup lost",
        lambda s: s.__setitem__(
            "gradle",
            s["gradle"].replace('rootProject.file("keystore.properties")', 'rootProject.file("other.properties")'),
        ),
        "keystore.properties lookup",
    )
    plant(
        "gradle existence check lost",
        lambda s: s.__setitem__("gradle", s["gradle"].replace("keystorePropertiesFile.exists()", "true")),
        "keystore.properties existence check",
    )
    plant(
        "gradle keyAlias lost",
        lambda s: s.__setitem__("gradle", s["gradle"].replace("keyAlias", "alias")),
        "keyAlias from keystore.properties",
    )
    plant(
        "gradle release buildType signingConfig lost",
        lambda s: s.__setitem__(
            "gradle",
            s["gradle"].replace('signingConfig = signingConfigs.getByName("release")', "// signingConfig"),
        ),
        "release buildType's signingConfig",
    )
    plant(
        "gradle signing config unconditional",
        lambda s: s.__setitem__(
            "gradle", s["gradle"].replace("if (hasReleaseKeystore)", "if (true)")
        ),
        "conditional on keystore.properties existing",
    )
    plant("build before the tree assertion", lambda s: s.__setitem__(
        "platforms",
        s["platforms"].replace("          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml\n", "").replace(
            "cargo tauri android build --apk --target aarch64 --features shell,ble --ci",
            "test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml\n      - run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci",
        ),
    ), "must run the committed-tree assertion before")

    # 4: other workflows
    plant("android (check) loses the phone check", lambda s: s.__setitem__("platforms", s["platforms"].replace("cargo check -p sb-shell-phone --features shell --target aarch64-linux-android --locked", "cargo check --workspace --target aarch64-linux-android --locked")), "android (check) lost")
    plant("android (check) loses the ble phone check", lambda s: s.__setitem__("platforms", s["platforms"].replace("cargo check -p sb-shell-phone --features ble --target aarch64-linux-android --locked", "true")), "features ble")
    plant("shell matrix loses the phone", lambda s: s.__setitem__("arch", s["arch"].replace("sb-shell-phone", "sb-shell-other")), "shell matrix lost sb-shell-phone")
    plant("design job loses the gates", lambda s: s.__setitem__("ci", s["ci"].replace("python3 scripts/android-version.py --self-test\n", "")), "android-version.py --self-test")

    # 5: gen/android tracked state (requirements §15: it is source, BE-92)
    plant("gen/android not tracked", lambda s: s.__setitem__("tracked_android", []), "is not tracked")
    plant("gen/android tracked manifest missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if not f.endswith("AndroidManifest.xml")]
    ), "AndroidManifest.xml is missing")
    plant("gen/android tracked MainActivity missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if not f.endswith("MainActivity.kt")]
    ), "MainActivity.kt is missing")
    plant("gen/android tracked gradle wrapper missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if not f.endswith("gradle-wrapper.jar")]
    ), "gradle-wrapper.jar is missing")
    plant("gen/android tracked Ble.kt missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if f != BLE_KT_REL]
    ), "Ble.kt is missing")
    plant("gen/android tracked Secrets.kt missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if f != SECRETS_KT_REL]
    ), "Secrets.kt is missing")
    plant("gen/android tracked RideRecordingService.kt missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if f != RIDE_SERVICE_KT_REL]
    ), "RideRecordingService.kt is missing")
    plant("gen/android tracked Radio.kt missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if f != RADIO_KT_REL]
    ), "Radio.kt is missing")
    plant("gen/android tracked ClusterDiscovery.kt missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if f != CLUSTER_KT_REL]
    ), "ClusterDiscovery.kt is missing")
    plant("gen/android tracked SafeArea.kt missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if f != SAFE_AREA_KT_REL]
    ), "SafeArea.kt is missing")
    plant("gen/android tracked btleplug Adapter.java missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if not f.endswith("impl/Adapter.java")]
    ), "btleplug/android/impl/Adapter.java is missing")
    plant("gen/android tracked jni-utils FnAdapter.java missing", lambda s: s.__setitem__(
        "tracked_android", [f for f in gen_tracked_files() if not f.endswith("ops/FnAdapter.java")]
    ), "rust/ops/FnAdapter.java is missing")

    def tracked_plus(*extra: str) -> Any:
        def mutate(s: dict[str, Any]) -> None:
            s["tracked_android"] = [*gen_tracked_files(), *extra]
        return mutate

    plant("gen/android tracks tauri.properties", tracked_plus(f"{GEN_REL}/app/tauri.properties"), "build output")
    plant("gen/android tracks app/build output", tracked_plus(f"{GEN_REL}/app/build/outputs/apk/universal/release/app-universal-release.apk"), "build output")
    plant("gen/android tracks buildSrc/build output", tracked_plus(f"{GEN_REL}/buildSrc/build/libs/buildSrc.jar"), "build output")
    plant("gen/android tracks buildSrc/.gradle cache", tracked_plus(f"{GEN_REL}/buildSrc/.gradle/cache.properties"), "build output")
    plant("gen/android tracks local.properties", tracked_plus(f"{GEN_REL}/local.properties"), "build output")
    plant("gen/android tracks the CLI-generated Kotlin glue", tracked_plus(f"{GEN_REL}/app/src/main/java/de/xy8000/statsbiker/generated/Rust.kt"), "build output")
    plant("gen/android tracks proguard-tauri.pro", tracked_plus(f"{GEN_REL}/app/proguard-tauri.pro"), "build output")
    plant("gen/android tracks the generated gradle script", tracked_plus(f"{GEN_REL}/app/tauri.build.gradle.kts"), "build output")

    # 22: text:S8569 — the committed Gradle dependency verification metadata
    # (produced by Gradle's `--write-verification-metadata sha256`).
    plant(
        "gen/android drops the verification metadata from the tracked tree",
        lambda s: s.__setitem__(
            "tracked_android",
            [f for f in gen_tracked_files() if f != VERIFICATION_METADATA_REL],
        ),
        "verification-metadata.xml is missing",
    )
    plant(
        "verification metadata missing",
        lambda s: s.__setitem__("verification_metadata", None),
        "verification-metadata.xml is missing",
    )
    plant(
        "verification metadata not well-formed XML",
        lambda s: s.__setitem__("verification_metadata", "<verification-metadata>"),
        "not well-formed XML",
    )
    plant(
        "verification metadata wrong root element",
        lambda s: s.__setitem__(
            "verification_metadata",
            s["verification_metadata"]
            .replace("<verification-metadata ", "<other ")
            .replace("</verification-metadata>", "</other>"),
        ),
        "root element must be",
    )
    plant(
        "verification metadata trusts every artifact",
        lambda s: s.__setitem__(
            "verification_metadata",
            s["verification_metadata"].replace(
                "   <components>",
                '   <trusted-artifacts>\n      <trust pattern=".*"/>\n'
                "   </trusted-artifacts>\n   <components>",
            ),
        ),
        "trusted-artifacts",
    )

    def drop_verification_components(s: dict[str, Any]) -> None:
        text = s["verification_metadata"]
        start = text.index("   <components>")
        end = text.index("   </components>") + len("   </components>\n")
        s["verification_metadata"] = (
            text[:start] + "   <components>\n   </components>\n" + text[end:]
        )

    plant(
        "verification metadata has no components",
        drop_verification_components,
        "carries no <component> entries",
    )
    plant(
        "verification metadata checksum truncated",
        lambda s: s.__setitem__(
            "verification_metadata",
            s["verification_metadata"].replace(
                f'value="{"0" * 64}"', 'value="deadbeef"', 1
            ),
        ),
        "not a 64-hex sha256 value",
    )
    plant(
        "verification metadata component without an artifact checksum",
        lambda s: s.__setitem__(
            "verification_metadata",
            s["verification_metadata"].replace(
                "   </components>",
                '      <component group="org.example" name="bare" version="1.0"/>\n'
                "   </components>",
            ),
        ),
        "carry no <artifact> checksum",
    )

    def drop_agp_verification_component(s: dict[str, Any]) -> None:
        text = s["verification_metadata"]
        start = text.index(
            '      <component group="com.android.tools.build" name="gradle" version="9.5.2">'
        )
        end = text.index("      </component>\n", start) + len("      </component>\n")
        s["verification_metadata"] = text[:start] + text[end:]

    plant(
        "verification metadata loses the pinned AGP checksum",
        drop_agp_verification_component,
        "com.android.tools.build:gradle:9.5.2 has no sha256 checksum entry",
    )
    plant(
        "apk job loses the verification metadata assertion",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(f"          test -f {VERIFICATION_METADATA_REL}\n", ""),
        ),
        "lost the assertion of the committed Gradle dependency verification metadata",
    )
    plant(
        "release android job loses the verification metadata assertion",
        lambda s: s.__setitem__(
            "release",
            s["release"].replace(f"          test -f {VERIFICATION_METADATA_REL}\n", ""),
        ),
        "lost the assertion of the committed Gradle dependency verification metadata",
    )

    # 6: .gitignore
    plant("gen/android ignored", lambda s: s["git_ignore"].__setitem__("gen_android", True), "is ignored")
    plant("gen/android manifest ignored", lambda s: s["git_ignore"].__setitem__("gen_source", True), "is ignored")
    plant("gen/android MainActivity ignored", lambda s: s["git_ignore"].__setitem__("gen_activity", True), "is ignored")
    plant("gen/android gradle wrapper ignored", lambda s: s["git_ignore"].__setitem__("gen_wrapper", True), "is ignored")
    plant("gen app/build outputs not ignored", lambda s: s["git_ignore"].__setitem__("gen_build", False), "app/build/")
    plant("gen buildSrc/build outputs not ignored", lambda s: s["git_ignore"].__setitem__("gen_buildsrc_build", False), "buildSrc/build/")
    plant("gen buildSrc/.gradle cache not ignored", lambda s: s["git_ignore"].__setitem__("gen_gradle_cache", False), "buildSrc/.gradle/")
    plant("gen local.properties not ignored", lambda s: s["git_ignore"].__setitem__("gen_local_properties", False), "local.properties")
    plant("gen tauri.properties not ignored", lambda s: s["git_ignore"].__setitem__("gen_tauri_properties", False), "app/tauri.properties")
    plant("build/ not ignored", lambda s: s.__setitem__("gitignore", "dist/\n"), "build/ is not ignored")
    for pattern in ("keystore.properties", "*.jks", "*.keystore", "*.idsig"):
        plant(
            f".gitignore loses {pattern}",
            lambda s, pat=pattern: s.__setitem__(
                "gitignore", s["gitignore"].replace(f"{pat}\n", "")
            ),
            f"{pattern} is not ignored",
        )
    for key, label in (
        ("keystore_properties", "keystore.properties"),
        ("keystore_jks", "*.jks"),
        ("keystore_keystore", "*.keystore"),
        ("keystore_idsig", "*.idsig"),
    ):
        plant(
            f"{label} not ignored by git",
            lambda s, k=key: s["git_ignore"].__setitem__(k, False),
            f"a signing key file ({label}) is not ignored",
        )

    # 7: tracked secrets
    for secret in ("upload.jks", "release.keystore", "keystore.properties", "app.apk.idsig"):
        plant(f"tracked {secret}", lambda s, name=secret: s.__setitem__("tracked_secret_files", [f"apps/phone/{name}"]), "signing key material")

    # 8: the BE-93 manifest (PLT-01, PLT-21, PLT-12, §8.11; D-APK-6)
    def manifest_plant(label: str, old: str, new: str, needle: str) -> None:
        def mutate(s: dict[str, Any]) -> None:
            assert old in s["manifest"], f"plant `{label}`: source text not found"
            s["manifest"] = s["manifest"].replace(old, new)
        plant(label, mutate, needle)

    manifest_plant(
        "manifest loses BLUETOOTH_SCAN",
        '    <uses-permission android:name="android.permission.BLUETOOTH_SCAN" />\n',
        "",
        'missing <uses-permission android:name="android.permission.BLUETOOTH_SCAN"',
    )
    manifest_plant(
        "manifest loses BLUETOOTH_CONNECT",
        '    <uses-permission android:name="android.permission.BLUETOOTH_CONNECT" />\n',
        "",
        'missing <uses-permission android:name="android.permission.BLUETOOTH_CONNECT"',
    )
    manifest_plant(
        "manifest loses ACCESS_FINE_LOCATION",
        '    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />\n',
        "",
        'missing <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION"',
    )
    manifest_plant(
        "manifest loses ACCESS_NETWORK_STATE",
        '    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />\n',
        "",
        "CLU-01: the link-class read via ConnectivityManager needs ACCESS_NETWORK_STATE",
    )
    manifest_plant(
        "manifest loses ACCESS_LOCAL_NETWORK",
        '    <uses-permission android:name="android.permission.ACCESS_LOCAL_NETWORK" />\n',
        "",
        "issue 459: an app targeting API 37 needs ACCESS_LOCAL_NETWORK for NsdManager",
    )
    manifest_plant(
        "ACCESS_FINE_LOCATION capped",
        '<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />',
        '<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" android:maxSdkVersion="30" />',
        "ACCESS_FINE_LOCATION must carry no android:maxSdkVersion",
    )
    manifest_plant(
        "BLUETOOTH_SCAN asserts neverForLocation",
        '<uses-permission android:name="android.permission.BLUETOOTH_SCAN" />',
        '<uses-permission android:name="android.permission.BLUETOOTH_SCAN" android:usesPermissionFlags="neverForLocation" />',
        "neverForLocation cannot be asserted",
    )
    manifest_plant(
        "legacy BLUETOOTH uncapped",
        '<uses-permission android:name="android.permission.BLUETOOTH" android:maxSdkVersion="30" />',
        '<uses-permission android:name="android.permission.BLUETOOTH" />',
        "BLUETOOTH must declare android:maxSdkVersion=\"30\"",
    )
    manifest_plant(
        "legacy BLUETOOTH_ADMIN uncapped",
        '<uses-permission android:name="android.permission.BLUETOOTH_ADMIN" android:maxSdkVersion="30" />',
        '<uses-permission android:name="android.permission.BLUETOOTH_ADMIN" />',
        "BLUETOOTH_ADMIN must declare android:maxSdkVersion=\"30\"",
    )
    # BE-99 (PLT-22, PLT-12; D-APK-12 (1), (3), (5)): the recording foreground
    # service's manifest contract — BE-93's set plus the four permissions and
    # no other, the one <service> (connectedDevice, not exported), no second
    # service, no receiver.
    manifest_plant(
        "manifest loses POST_NOTIFICATIONS",
        '    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />\n',
        "",
        'missing <uses-permission android:name="android.permission.POST_NOTIFICATIONS"',
    )
    manifest_plant(
        "manifest loses FOREGROUND_SERVICE",
        '    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />\n',
        "",
        'missing <uses-permission android:name="android.permission.FOREGROUND_SERVICE"',
    )
    manifest_plant(
        "manifest loses FOREGROUND_SERVICE_CONNECTED_DEVICE",
        '    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE" />\n',
        "",
        'missing <uses-permission android:name="android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE"',
    )
    manifest_plant(
        "manifest loses WAKE_LOCK",
        '    <uses-permission android:name="android.permission.WAKE_LOCK" />\n',
        "",
        'missing <uses-permission android:name="android.permission.WAKE_LOCK"',
    )
    for wrong_type in ("HEALTH", "DATA_SYNC", "LOCATION"):
        manifest_plant(
            f"FOREGROUND_SERVICE_{wrong_type} declared",
            '    <uses-permission android:name="android.permission.WAKE_LOCK" />\n',
            '    <uses-permission android:name="android.permission.WAKE_LOCK" />\n'
            f'    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_{wrong_type}" />\n',
            f"unexpected permission android.permission.FOREGROUND_SERVICE_{wrong_type}",
        )
    manifest_plant(
        "manifest loses the RideRecordingService element",
        '        <service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />\n',
        "",
        "missing the one <service",
    )
    manifest_plant(
        "RideRecordingService gets a second type",
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />',
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice|dataSync" android:exported="false" />',
        "and one type only",
    )
    for rejected_type in ("health", "dataSync", "location"):
        manifest_plant(
            f"RideRecordingService declared as {rejected_type}",
            '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />',
            f'<service android:name=".RideRecordingService" android:foregroundServiceType="{rejected_type}" android:exported="false" />',
            'must declare android:foregroundServiceType="connectedDevice"',
        )
    manifest_plant(
        "RideRecordingService exported true",
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />',
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="true" />',
        'must declare android:exported="false"',
    )
    manifest_plant(
        "RideRecordingService drops exported",
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />',
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" />',
        'must declare android:exported="false"',
    )
    manifest_plant(
        "RideRecordingService renamed",
        '<service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />',
        '<service android:name=".RideService" android:foregroundServiceType="connectedDevice" android:exported="false" />',
        'the one <service> must be android:name=".RideRecordingService"',
    )
    manifest_plant(
        "a second service declared",
        '        <service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />\n',
        '        <service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />\n'
        '        <service android:name=".OtherService" android:exported="false" />\n',
        "exactly one <service> may be declared",
    )
    manifest_plant(
        "a receiver declared",
        '        <service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />\n',
        '        <service android:name=".RideRecordingService" android:foregroundServiceType="connectedDevice" android:exported="false" />\n'
        '        <receiver android:name=".BootReceiver" android:exported="false" />\n',
        "no <receiver> may be declared",
    )
    manifest_plant(
        "unexpected location-adjacent permission",
        '    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />\n',
        '    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />\n'
        '    <uses-permission android:name="android.permission.ACCESS_BACKGROUND_LOCATION" />\n',
        "unexpected permission android.permission.ACCESS_BACKGROUND_LOCATION",
    )
    manifest_plant(
        "bluetooth_le required true",
        '<uses-feature android:name="android.hardware.bluetooth_le" android:required="false" />',
        '<uses-feature android:name="android.hardware.bluetooth_le" android:required="true" />',
        'android.hardware.bluetooth_le must be android:required="false"',
    )
    manifest_plant(
        "bluetooth_le feature dropped",
        '    <uses-feature android:name="android.hardware.bluetooth_le" android:required="false" />\n',
        "",
        'missing <uses-feature android:name="android.hardware.bluetooth_le"',
    )
    manifest_plant(
        "leanback required true",
        '<uses-feature android:name="android.software.leanback" android:required="false" />',
        '<uses-feature android:name="android.software.leanback" android:required="true" />',
        "android.software.leanback must be android:required=\"false\"",
    )
    manifest_plant(
        "exported component beyond the launcher",
        "    </application>",
        '        <receiver android:name=".BootReceiver" android:exported="true" />\n    </application>',
        "only the generated launcher activity .MainActivity may be exported",
    )
    manifest_plant(
        "launcher activity not exported",
        '            android:name=".MainActivity"\n            android:exported="true">',
        '            android:name=".MainActivity"\n            android:exported="false">',
        "only the generated launcher activity .MainActivity may be exported",
    )
    manifest_plant(
        "launcher activity loses MAIN/LAUNCHER",
        '                <category android:name="android.intent.category.LAUNCHER" />\n',
        "",
        "lost its MAIN/LAUNCHER intent filter",
    )
    manifest_plant(
        "manifest is not XML",
        "<manifest",
        "<<manifest",
        "not well-formed XML",
    )

    # 9: proguard keep rules and the no-location-API source assertion
    plant(
        "proguard loses com.nonpolynomial",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class com.nonpolynomial.** { *; }\n", "")),
        "-keep class com.nonpolynomial.** { *; }",
    )
    plant(
        "proguard loses io.github.gedgygedgy",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class io.github.gedgygedgy.** { *; }\n", "")),
        "-keep class io.github.gedgygedgy.** { *; }",
    )
    plant(
        "proguard rule commented out",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class com.nonpolynomial.** { *; }", "#-keep class com.nonpolynomial.** { *; }")),
        "-keep class com.nonpolynomial.** { *; }",
    )
    # #434: the phone's own JNI-reached classes keep their names in the R8 release APK.
    plant(
        "proguard loses the Probe keep rule",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class de.xy8000.statsbiker.Probe { *; }\n", "")),
        "-keep class de.xy8000.statsbiker.Probe { *; }",
    )
    plant(
        "ClusterDiscovery keep rule dropped (CLU-01)",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class de.xy8000.statsbiker.ClusterDiscovery { *; }\n", "")),
        "-keep class de.xy8000.statsbiker.ClusterDiscovery { *; }",
    )
    plant(
        "proguard loses the RideRecordingService keep rule",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class de.xy8000.statsbiker.RideRecordingService { *; }\n", "")),
        "-keep class de.xy8000.statsbiker.RideRecordingService { *; }",
    )
    plant(
        "Probe keep rule narrowed to native methods only",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class de.xy8000.statsbiker.Probe { *; }", "-keepclasseswithmembernames class de.xy8000.statsbiker.Probe { native <methods>; }")),
        "-keep class de.xy8000.statsbiker.Probe { *; }",
    )
    plant(
        "app source names LocationManager",
        lambda s: s["app_sources"].__setitem__(
            f"{SRC_TAURI_REL}/src/lib.rs", "use android::LocationManager;\n"
        ),
        "LocationManager",
    )
    plant(
        "MainActivity names getLastKnownLocation",
        lambda s: s["app_sources"].__setitem__(
            f"{SRC_TAURI_REL}/gen/android/app/src/main/java/"
            f"{APP_IDENTIFIER.replace('.', '/')}/MainActivity.kt",
            "val last = locationManager.getLastKnownLocation(\"gps\")\n",
        ),
        "getLastKnownLocation",
    )

    # 10: the apk job's aapt2 permission/feature assertions (BE-93)
    plant(
        "dump permissions lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace("dump permissions", "dump xmltree")),
        "aapt2 dump permissions",
    )
    plant(
        "BLUETOOTH_SCAN aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.BLUETOOTH_SCAN'\" \"$PERMISSIONS\"",
            "true",
        )),
        "BLUETOOTH_SCAN permission assertion",
    )
    plant(
        "BLUETOOTH_CONNECT aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.BLUETOOTH_CONNECT'\" \"$PERMISSIONS\"",
            "true",
        )),
        "BLUETOOTH_CONNECT permission assertion",
    )
    plant(
        "ACCESS_FINE_LOCATION aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.ACCESS_FINE_LOCATION'\" \"$PERMISSIONS\"",
            "true",
        )),
        "ACCESS_FINE_LOCATION permission assertion",
    )
    plant(
        "optional bluetooth_le aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^[[:space:]]*uses-feature-not-required: name='android.hardware.bluetooth_le'\" \"$BADGING\"",
            "true",
        )),
        "optional bluetooth_le feature assertion",
    )
    plant(
        "negative bluetooth_le assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "! grep -q \"^[[:space:]]*uses-feature: name='android.hardware.bluetooth_le'\"",
            "true",
        )),
        "negative bluetooth_le",
    )
    # BE-99 (PLT-22, PLT-12; D-APK-12 (1)/(3)/(5)): the four foreground-service
    # permission assertions and the xmltree service assertions in the apk job.
    plant(
        "POST_NOTIFICATIONS aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.POST_NOTIFICATIONS'\" \"$PERMISSIONS\"",
            "true",
        )),
        "POST_NOTIFICATIONS permission assertion",
    )
    plant(
        "FOREGROUND_SERVICE aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.FOREGROUND_SERVICE'\" \"$PERMISSIONS\"",
            "true",
        )),
        "FOREGROUND_SERVICE permission assertion",
    )
    plant(
        "FOREGROUND_SERVICE_CONNECTED_DEVICE aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE'\" \"$PERMISSIONS\"",
            "true",
        )),
        "FOREGROUND_SERVICE_CONNECTED_DEVICE permission assertion",
    )
    plant(
        "WAKE_LOCK aapt2 assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -q \"^uses-permission: name='android.permission.WAKE_LOCK'\" \"$PERMISSIONS\"",
            "true",
        )),
        "WAKE_LOCK permission assertion",
    )
    plant(
        "manifest xmltree dump lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "\"$AAPT2\" dump xmltree --file AndroidManifest.xml \"$APK\" | tee \"$XMLTREE\"",
            "true",
        )),
        "aapt2 manifest xmltree assertion",
    )
    plant(
        "exactly-one service assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "SERVICE_COUNT=\"$(grep -cE '^[[:space:]]*E: service( |$)' \"$XMLTREE\" || true)\"",
            "SERVICE_COUNT=1",
        )),
        "exactly-one <service> assertion",
    )
    plant(
        "RideRecordingService name assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -qE '^[[:space:]]*A: [^ ]*:name\\(0x01010003\\)=\"de\\.xy8000\\.statsbiker\\.RideRecordingService\"' \"$SERVICE_XML\"",
            "true",
        )),
        "RideRecordingService name assertion",
    )
    plant(
        "connectedDevice foregroundServiceType assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -qE '^[[:space:]]*A: [^ ]*:foregroundServiceType\\(0x01010599\\)=0x00000010$' \"$SERVICE_XML\"",
            "true",
        )),
        "connectedDevice foregroundServiceType assertion",
    )
    plant(
        "service exported=false assertion lost",
        lambda s: s.__setitem__("platforms", s["platforms"].replace(
            "grep -qE '^[[:space:]]*A: [^ ]*:exported\\(0x01010010\\)=false$' \"$SERVICE_XML\"",
            "true",
        )),
        "service exported=false assertion",
    )
    plant(
        "gen/android tracks proguard-rules.pro missing",
        lambda s: s.__setitem__(
            "tracked_android",
            [f for f in gen_tracked_files() if not f.endswith("proguard-rules.pro")],
        ),
        "proguard-rules.pro is missing",
    )

    # 11: BE-95 (D-APK-6, Q54 = a) — the radio APK, the dex/native assertions
    # and the init hook from the activity.
    plant(
        "apk job back to the sim variant",
        lambda s: s.__setitem__(
            "platforms", s["platforms"].replace("--features shell,ble --ci", "--features shell,sim --ci")
        ),
        "must not build the sim variant",
    )
    plant(
        "dex string dump lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace("unzip -p \"$APK\" 'classes*.dex' | strings -a > \"$DEX_STRINGS\"", "true"),
        ),
        "the deterministic dex string dump",
    )
    plant(
        "dex Adapter assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "grep -qF 'Lcom/nonpolynomial/btleplug/android/impl/Adapter;' \"$DEX_STRINGS\"", "true"
            ),
        ),
        "btleplug/android/impl/Adapter;",
    )
    plant(
        "dex jni-utils Stream assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "grep -qF 'Lio/github/gedgygedgy/rust/stream/Stream;' \"$DEX_STRINGS\"", "true"
            ),
        ),
        "rust/stream/Stream;",
    )
    plant(
        "native library assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "grep -qF 'lib/arm64-v8a/libsb_shell_phone_lib.so' \"$APK_LISTING\"", "true"
            ),
        ),
        "is packaged in the APK",
    )
    plant(
        "Ble.kt committed-tree assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/Ble.kt\n",
                "",
            ),
        ),
        "Ble.kt — the JNI init hook",
    )
    plant(
        "btleplug Adapter.java committed-tree assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "com/nonpolynomial/btleplug/android/impl/Adapter.java\n",
                "",
            ),
        ),
        "carried btleplug Java source",
    )
    plant(
        "MainActivity loses Ble.init()",
        lambda s: s["app_sources"].__setitem__(
            MAIN_ACTIVITY_REL, s["app_sources"][MAIN_ACTIVITY_REL].replace("Ble.init()", "")
        ),
        "missing `Ble.init()`",
    )
    plant(
        "Ble.init() before super.onCreate",
        lambda s: s["app_sources"].__setitem__(
            MAIN_ACTIVITY_REL,
            "override fun onCreate(savedInstanceState: Bundle?) {\n"
            "    Ble.init()\n"
            "    super.onCreate(savedInstanceState)\n"
            "}\n",
        ),
        "must run after `super.onCreate(savedInstanceState)`",
    )
    plant(
        "Ble.kt loses nativeInit",
        lambda s: s["app_sources"].__setitem__(
            BLE_KT_REL, s["app_sources"][BLE_KT_REL].replace("external fun nativeInit", "external fun other")
        ),
        "missing `external fun nativeInit`",
    )
    plant(
        "Ble.kt loses the contextClassLoader line",
        lambda s: s["app_sources"].__setitem__(
            BLE_KT_REL, s["app_sources"][BLE_KT_REL].replace("contextClassLoader", "other")
        ),
        "missing the contextClassLoader assignment",
    )
    plant(
        "Secrets.kt missing",
        lambda s: s["app_sources"].pop(SECRETS_KT_REL, None),
        "Secrets.kt is missing",
    )
    plant(
        "Secrets.kt loses nativeInit",
        lambda s: s["app_sources"].__setitem__(
            SECRETS_KT_REL,
            s["app_sources"][SECRETS_KT_REL].replace(
                "external fun nativeInit(context: Context)", "external fun other()"
            ),
        ),
        "missing `external fun nativeInit(context: Context)`",
    )
    plant(
        "Secrets.init lost",
        lambda s: s["app_sources"].__setitem__(
            MAIN_ACTIVITY_REL,
            s["app_sources"][MAIN_ACTIVITY_REL].replace(
                "    Secrets.init(applicationContext)\n", ""
            ),
        ),
        "missing `Secrets.init(applicationContext)`",
    )
    plant(
        "Secrets.init before super.onCreate",
        lambda s: s["app_sources"].__setitem__(
            MAIN_ACTIVITY_REL,
            "override fun onCreate(savedInstanceState: Bundle?) {\n"
            "    Secrets.init(applicationContext)\n"
            "    super.onCreate(savedInstanceState)\n"
            "}\n",
        ),
        "`Secrets.init(applicationContext)` must run after",
    )

    # 16: BE-100 (PLT-22, PLT-21, PLT-12, §8.11, D-APK-12) — the recording
    # foreground service class and the probe glue it extends.
    plant(
        "RideRecordingService.kt committed-tree assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "de/xy8000/statsbiker/RideRecordingService.kt\n",
                "",
            ),
        ),
        "RideRecordingService.kt — the recording foreground service",
    )
    plant(
        "dex RideRecordingService assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "grep -qF 'Lde/xy8000/statsbiker/RideRecordingService;' \"$DEX_STRINGS\"",
                "true",
            ),
        ),
        "dex assertion of RideRecordingService",
    )
    plant(
        "RideRecordingService.kt missing",
        lambda s: s["app_sources"].pop(RIDE_SERVICE_KT_REL, None),
        "RideRecordingService.kt is missing",
    )
    plant(
        "Probe.kt missing",
        lambda s: s["app_sources"].pop(PROBE_KT_REL, None),
        "Probe.kt is missing",
    )
    for token, _label in RIDE_SERVICE_TOKENS:
        plant(
            f"RideRecordingService.kt loses {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                RIDE_SERVICE_KT_REL,
                s["app_sources"][RIDE_SERVICE_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in PROBE_KT_TOKENS:
        plant(
            f"Probe.kt loses {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                PROBE_KT_REL,
                s["app_sources"][PROBE_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )

    # 17: BE-101 (PLT-22, D-APK-12 (4)) — the screen-awake window flag in the
    # Kotlin bridge (`Probe.setScreenAwake`).
    for token, _label in SCREEN_AWAKE_KT_TOKENS:
        plant(
            f"Probe.kt loses {token} (BE-101)",
            lambda s, t=token: s["app_sources"].__setitem__(
                PROBE_KT_REL,
                s["app_sources"][PROBE_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )

    # 18: BE-103 (DATA-01, DEV-06, PLT-22, D-APK-12 (6)) — the service returns
    # START_NOT_STICKY, never START_STICKY: a system-restarted service would
    # post a phantom notification and start an empty ride; the killed ride is
    # reopened by the app's own recovery read.
    plant(
        "RideRecordingService.kt returns START_STICKY",
        lambda s: s["app_sources"].__setitem__(
            RIDE_SERVICE_KT_REL,
            s["app_sources"][RIDE_SERVICE_KT_REL].replace(
                "START_NOT_STICKY", RIDE_SERVICE_STICKY_FORBIDDEN
            ),
        ),
        f"carries `{RIDE_SERVICE_STICKY_FORBIDDEN}`",
    )

    # 19: BE-104 (PLT-22, DEV-06, D-APK-12 (7)) — the OS suspension signal in
    # `Radio.kt` (adapter state + lifecycle tokens) and its MainActivity hooks.
    plant(
        "Radio.kt missing",
        lambda s: s["app_sources"].pop(RADIO_KT_REL, None),
        "Radio.kt is missing",
    )
    for token, _label in RADIO_KT_TOKENS:
        plant(
            f"Radio.kt loses {token} (BE-104)",
            lambda s, t=token: s["app_sources"].__setitem__(
                RADIO_KT_REL,
                s["app_sources"][RADIO_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in RADIO_ACTIVITY_TOKENS:
        plant(
            f"MainActivity.kt loses {token} (BE-104)",
            lambda s, t=token: s["app_sources"].__setitem__(
                MAIN_ACTIVITY_REL,
                s["app_sources"][MAIN_ACTIVITY_REL].replace(t, "__missing__"),
            ),
            token,
        )
    plant(
        "Radio.kt committed-tree assertion lost (BE-104)",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "de/xy8000/statsbiker/Radio.kt\n",
                "",
            ),
        ),
        "the assertion of the committed Radio.kt — the OS suspension signal (BE-104)",
    )

    # 19b: Cluster-Sync-MVP (CLU-01, PLT-20) — the Android NSD bridge
    # ClusterDiscovery.kt, its MainActivity hook, the ACCESS_NETWORK_STATE
    # assertion of the manifest / the APK job and the dex class assertion.
    plant(
        "ClusterDiscovery.kt missing",
        lambda s: s["app_sources"].pop(CLUSTER_KT_REL, None),
        "ClusterDiscovery.kt is missing",
    )
    for token, _label in CLUSTER_KT_TOKENS:
        plant(
            f"ClusterDiscovery.kt loses {token} (CLU-01)",
            lambda s, t=token: s["app_sources"].__setitem__(
                CLUSTER_KT_REL,
                s["app_sources"][CLUSTER_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in CLUSTER_ACTIVITY_TOKENS:
        plant(
            f"MainActivity.kt loses {token} (CLU-01)",
            lambda s, t=token: s["app_sources"].__setitem__(
                MAIN_ACTIVITY_REL,
                s["app_sources"][MAIN_ACTIVITY_REL].replace(t, "__missing__"),
            ),
            token,
        )
    plant(
        "ClusterDiscovery.kt committed-tree assertion lost (CLU-01)",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "de/xy8000/statsbiker/ClusterDiscovery.kt\n",
                "",
            ),
        ),
        "the assertion of the committed ClusterDiscovery.kt — the Android NSD bridge "
        "(CLU-01, PLT-20)",
    )
    plant(
        "aapt2 ACCESS_NETWORK_STATE assertion lost (CLU-01)",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          grep -q \"^uses-permission: name='android.permission.ACCESS_NETWORK_STATE'\" \"$PERMISSIONS\"\n",
                "",
            ),
        ),
        "the aapt2 ACCESS_NETWORK_STATE permission assertion (CLU-01: the link-class read)",
    )
    plant(
        "ClusterDiscovery dex assertion lost (CLU-01)",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          grep -qF 'Lde/xy8000/statsbiker/ClusterDiscovery;' \"$DEX_STRINGS\"\n",
                "",
            ),
        ),
        "the built APK's dex assertion of ClusterDiscovery (CLU-01)",
    )

    # 20: Issue 430 (card t_395e53df) — the edge-to-edge WindowInsets bridge in
    # `SafeArea.kt` (insets listener, CSS variables, evaluateJavascript) and
    # its MainActivity hooks.
    plant(
        "SafeArea.kt missing",
        lambda s: s["app_sources"].pop(SAFE_AREA_KT_REL, None),
        "SafeArea.kt is missing",
    )
    for token, _label in SAFE_AREA_KT_TOKENS:
        plant(
            f"SafeArea.kt loses {token} (issue 430)",
            lambda s, t=token: s["app_sources"].__setitem__(
                SAFE_AREA_KT_REL,
                s["app_sources"][SAFE_AREA_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in SAFE_AREA_ACTIVITY_TOKENS:
        plant(
            f"MainActivity.kt loses {token} (issue 430/457)",
            lambda s, t=token: s["app_sources"].__setitem__(
                MAIN_ACTIVITY_REL,
                s["app_sources"][MAIN_ACTIVITY_REL].replace(t, "__missing__"),
            ),
            token,
        )
    plant(
        "MainActivity enables edge-to-edge before super.onCreate (issue 457)",
        lambda s: s["app_sources"].__setitem__(
            MAIN_ACTIVITY_REL,
            s["app_sources"][MAIN_ACTIVITY_REL].replace(
                "    super.onCreate(savedInstanceState)\n    enableEdgeToEdge()\n",
                "    enableEdgeToEdge()\n    super.onCreate(savedInstanceState)\n",
            ),
        ),
        "enableEdgeToEdge() must run after super.onCreate",
    )
    plant(
        "MainActivity attaches SafeArea before enableEdgeToEdge (issue 457)",
        lambda s: s["app_sources"].__setitem__(
            MAIN_ACTIVITY_REL,
            s["app_sources"][MAIN_ACTIVITY_REL].replace(
                "    enableEdgeToEdge()\n    Ble.init()\n",
                "    Ble.init()\n",
            ).replace(
                "    Secrets.init(applicationContext)\n    SafeArea.attach(this)\n",
                "    SafeArea.attach(this)\n    enableEdgeToEdge()\n"
                "    Secrets.init(applicationContext)\n",
            ),
        ),
        "SafeArea.attach(this) must run after enableEdgeToEdge()",
    )
    plant(
        "SafeArea.kt listener back on android.R.id.content (issue 457)",
        lambda s: s["app_sources"].__setitem__(
            SAFE_AREA_KT_REL,
            s["app_sources"][SAFE_AREA_KT_REL].replace(
                "activity.window.decorView",
                "activity.findViewById<View>(android.R.id.content)",
            ),
        ),
        "android.R.id.content",
    )
    plant(
        "SafeArea.kt committed-tree assertion lost (issue 430)",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "de/xy8000/statsbiker/SafeArea.kt\n",
                "",
            ),
        ),
        "the assertion of the committed SafeArea.kt — the WindowInsets bridge (issue 430)",
    )

    # 14: BE-98 (PLT-01, D-APK-8, NFR-64) — the release workflow's android job,
    # the asset naming pattern, the verification before upload, the release
    # job's wiring, the untouched laptop release path and the plan's device
    # acceptance checklist.

    def release_plant(label: str, old: str, new: str, needle: str) -> None:
        plant(label, lambda s: s.__setitem__("release", s["release"].replace(old, new)), needle)

    release_plant(
        "release android job missing",
        "  android:\n    name: build, sign and verify the android APK (arm64-v8a)",
        "  android-old:\n    name: build, sign and verify the android APK (arm64-v8a)",
        "job `android` not found",
    )
    release_plant(
        "release android job name lost",
        "    name: build, sign and verify the android APK (arm64-v8a)",
        "    name: android apk",
        RELEASE_ANDROID_JOB_NAME,
    )
    release_plant(
        "release android needs version lost",
        "    needs: version\n    if: ${{ !cancelled() && needs.version.result == 'skipped' }}",
        "    if: ${{ !cancelled() && needs.version.result == 'skipped' }}",
        "the version dependency",
    )
    release_plant(
        "release android run condition changed",
        "    if: ${{ !cancelled() && needs.version.result == 'skipped' }}",
        "    if: ${{ !cancelled() && needs.version.result == 'success' }}",
        "the run condition of build",
    )
    release_plant(
        "release android checkout ref lost",
        "          ref: ${{ needs.version.outputs.tag || inputs.rebuild_tag || github.ref_name }}",
        "          ref: main",
        "the checkout at the tag",
    )
    release_plant(
        "release android release-version check lost",
        '          python3 scripts/release-version.py check --tag "$TAG"',
        "          true",
        "release-version.py check --tag",
    )
    release_plant(
        "release android export-version check lost",
        "          python3 scripts/export-version.py --check",
        "          true",
        "export-version.py --check",
    )
    release_plant(
        "release android python 3.12 lost",
        "          python-version: '3.12'",
        "          python-version: '3.10'",
        "python 3.12",
    )
    release_plant(
        "release android JDK setup lost",
        "      - uses: actions/setup-java@v4",
        "      - uses: actions/setup-java@v3",
        "JDK setup action",
    )
    release_plant(
        "release android JDK 21",
        "          java-version: '17'",
        "          java-version: '21'",
        "JDK 17",
    )
    release_plant(
        "release android Android SDK setup lost",
        "      - uses: android-actions/setup-android@v3",
        "      - uses: actions/setup-android@v1",
        "Android SDK command-line tools setup",
    )
    release_plant(
        "release android NDK pin lost",
        "          ndk-version: r27d",
        "          ndk-version: r26b",
        "pinned NDK r27d",
    )
    release_plant(
        "release android NDK_HOME lost",
        "          NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}",
        "          FOO: bar",
        "NDK_HOME exported from the NDK step",
    )
    release_plant(
        "release android rust target lost",
        "          targets: aarch64-linux-android",
        "          targets: x86_64-unknown-linux-gnu",
        "aarch64-linux-android Rust target",
    )
    release_plant(
        "release android node 24 lost",
        "          node-version: 24",
        "          node-version: 22",
        "node 24",
    )
    release_plant(
        "release android ui build lost",
        "          npm ci\n          npm run build",
        "          true",
        "ui npm ci",
    )
    release_plant(
        "release android tauri-cli install lost",
        "      - run: cargo install --locked tauri-cli --version '^2'",
        "      - run: cargo install tauri-cli",
        "the tauri-cli install",
    )
    release_plant(
        "release android committed-tree assertion lost",
        "      - name: Assert the committed gen/android tree\n        run: |\n          test -f apps/phone/src-tauri/gen/android/app/src/main/AndroidManifest.xml\n",
        "",
        "the assertion of the committed gen/android tree",
    )
    release_plant(
        "release android-version write lost",
        "      - run: python3 scripts/android-version.py --write apps/phone/src-tauri/gen/android/app/tauri.properties",
        "      - run: true",
        "android-version.py --write",
    )
    release_plant(
        "release ANDROID_KEY_BASE64 secret lost",
        "          ANDROID_KEY_BASE64: ${{ secrets.ANDROID_KEY_BASE64 }}",
        "          ANDROID_KEY_BASE64: x",
        "the ANDROID_KEY_BASE64 secret",
    )
    release_plant(
        "release ANDROID_KEY_ALIAS secret lost",
        "          ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}",
        "          ANDROID_KEY_ALIAS: x",
        "the ANDROID_KEY_ALIAS secret",
    )
    release_plant(
        "release ANDROID_KEY_PASSWORD secret lost",
        "          ANDROID_KEY_PASSWORD: ${{ secrets.ANDROID_KEY_PASSWORD }}",
        "          ANDROID_KEY_PASSWORD: x",
        "the ANDROID_KEY_PASSWORD secret",
    )
    release_plant(
        "release keystore decode lost",
        '          printf \'%s\' "$ANDROID_KEY_BASE64" | base64 -d > "$RUNNER_TEMP/keystore.jks"',
        "          true",
        "the base64 keystore decode",
    )
    release_plant(
        "release unsigned refusal lost",
        '            echo "::error::refusing to build an unsigned release APK"',
        "            true",
        "refusing to build an unsigned release APK",
    )
    release_plant(
        "release unsigned fallback back",
        "          if [ \"$missing\" -ne 0 ]; then",
        '          if [ "$missing" -ne 0 ]; then\n            echo "APK_SIGNED=0" >> "$GITHUB_ENV"',
        "must not carry the unsigned PR/main path",
    )
    release_plant(
        "release ref_type signing guard back",
        "          if [ \"$missing\" -ne 0 ]; then",
        '          ANDROID_SIGNING_REQUIRED: ${{ github.ref_type == \'tag\' }}\n          if [ "$missing" -ne 0 ]; then',
        "must not carry the `github.ref_type` signing guard",
    )
    release_plant(
        "release android sim variant back",
        "        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci",
        "        run: cargo tauri android build --apk --target aarch64 --features shell,sim --ci",
        "must not carry the sim variant",
    )
    release_plant(
        "release android radio build lost",
        "        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci",
        "        run: cargo tauri android build --apk --target aarch64 --features shell --ci",
        "the one-ABI radio APK build",
    )
    release_plant(
        "release android init back",
        "      - name: Assert the committed gen/android tree",
        "      - name: Init\n        run: cargo tauri android init --ci\n      - name: Assert the committed gen/android tree",
        "must not carry calling `cargo tauri android init`",
    )
    release_plant(
        "release android aapt2 badging lost",
        '          "$AAPT2" dump badging "$APK" | tee "$BADGING"',
        '          "$AAPT2" dump xmltree "$APK"',
        "aapt2 dump badging",
    )
    release_plant(
        "release android identifier assertion lost",
        "package: name='de.xy8000.statsbiker'",
        "package: name='de.lpeters3.statsbiker'",
        "the aapt2 package name assertion",
    )
    release_plant(
        "release android versionCode assertion lost",
        "versionCode='${VERSION_CODE}'",
        "versionCode='1'",
        "the aapt2 versionCode assertion",
    )
    release_plant(
        "release android versionName assertion lost",
        "versionName='${VERSION_NAME}'",
        "versionName='1.0'",
        "the aapt2 versionName assertion",
    )
    release_plant(
        "release android versionName not from the tag",
        '          VERSION_NAME="$TAG_VERSION"',
        '          VERSION_NAME="$DERIVED_VERSION"',
        "the aapt2 versionName coming from the tag",
    )
    release_plant(
        "release android minSdk assertion lost",
        "          grep -q \"^minSdkVersion:'24'$\" \"$BADGING\"",
        "          true",
        "the aapt2 minSdkVersion 24 assertion",
    )
    release_plant(
        "release android permissions assertions lost",
        '          grep -q "^uses-permission: name=\'android.permission.BLUETOOTH_SCAN\'" "$PERMISSIONS"',
        "          true",
        "the aapt2 BLUETOOTH_SCAN permission assertion",
    )
    release_plant(
        "release android apksigner lost",
        '          "$APKSIGNER" verify --print-certs --verbose "$APK" | tee "$SIGNER_OUT"',
        '          "$APKSIGNER" verify "$APK"',
        "apksigner verify --print-certs --verbose",
    )
    release_plant(
        "release android cert digest line lost",
        "Signer #1 certificate SHA-256 digest",
        "Signer #1 certificate",
        "the signer certificate SHA-256 line",
    )
    release_plant(
        "release android cert variable lost",
        "          ANDROID_CERT_SHA256: ${{ vars.ANDROID_CERT_SHA256 }}",
        "          ANDROID_CERT_SHA256: x",
        "the ANDROID_CERT_SHA256 repository variable",
    )
    release_plant(
        "release android cert digest read from secrets",
        "          ANDROID_CERT_SHA256: ${{ vars.ANDROID_CERT_SHA256 }}",
        "          ANDROID_CERT_SHA256: ${{ secrets.ANDROID_CERT_SHA256 }}",
        "only the three signing secrets",
    )
    release_plant(
        "release android extra secret reference",
        "          ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}",
        "          ANDROID_KEY_ALIAS: ${{ secrets.ANDROID_KEY_ALIAS }}\n"
        "          OTHER_TOKEN: ${{ secrets.OTHER_TOKEN }}",
        "only the three signing secrets",
    )
    release_plant(
        "release android echoes a signing secret",
        '          printf \'%s\' "$ANDROID_KEY_BASE64"',
        '          echo "$ANDROID_KEY_BASE64"\n          printf \'%s\' "$ANDROID_KEY_BASE64"',
        "echoes a signing secret",
    )
    release_plant(
        "release android asset naming pattern lost",
        '          ASSET="statsbiker-${VERSION_NAME}-android-arm64-v8a.apk"',
        '          ASSET="app.apk"',
        "the asset naming pattern",
    )
    release_plant(
        "release android sha256 packaging lost",
        '          (cd dist && sha256sum "$APK_ASSET" > "$APK_ASSET.sha256")',
        "          true",
        "the `.sha256` packaging of the APK",
    )
    release_plant(
        "release android sha256 check lost",
        '          (cd dist && sha256sum -c "$APK_ASSET.sha256")',
        "          true",
        "the checksum verification of the packaged APK",
    )
    release_plant(
        "release android artifact name lost",
        "          name: release-assets-android\n          path: dist/*",
        "          name: release-assets\n          path: dist/*",
        "the Android release-asset artifact upload",
    )
    release_plant(
        "release android keystore cleanup lost",
        '        run: rm -f apps/phone/src-tauri/gen/android/keystore.properties "$RUNNER_TEMP/keystore.jks" "$RUNNER_TEMP/apksigner.txt"',
        "        run: true",
        "the keystore.properties cleanup",
    )
    release_plant(
        "release android uploads before the signer assertion",
        "        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci\n",
        "        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci\n"
        "      - uses: actions/upload-artifact@v4\n"
        "        with:\n"
        "          name: release-assets-early\n",
        "before the Android release-asset upload",
    )
    release_plant(
        "release job android dependency lost",
        "    needs: [version, build, android]",
        "    needs: [version, build]",
        "the android dependency in `needs: [version, build, android]`",
    )
    release_plant(
        "release job android result condition lost",
        " && needs.android.result == 'success'",
        "",
        "the android result condition",
    )
    release_plant(
        "release job android asset download lost",
        "          name: release-assets-android\n          path: dist",
        "          name: release-assets-android\n          path: tmp",
        "must download the release-assets-android artifact into dist/",
    )
    release_plant(
        "release job laptop asset download lost",
        "          name: release-assets\n          path: dist",
        "          name: release-assets\n          path: tmp",
        "the download of the laptop's `release-assets` artifact into dist/",
    )
    release_plant(
        "release job downloaded APK checksum check lost",
        '          (cd dist && sha256sum -c "$name.sha256")',
        "          true",
        "the downloaded APK's checksum verification",
    )
    release_plant(
        "release job APK name lost",
        '          name="statsbiker-${VERSION}-android-arm64-v8a.apk"',
        '          name="app.apk"',
        "the APK asset name in the release job",
    )
    release_plant(
        "release job dist/*.apk lost",
        "            dist/*.apk\n",
        "",
        "dist/*.apk in the published file list",
    )
    release_plant(
        "release job dist/*.AppImage lost",
        "            dist/*.AppImage\n",
        "",
        "dist/*.AppImage in the published file list",
    )
    release_plant(
        "release job dist/*.sha256 lost",
        "            dist/*.sha256\n",
        "",
        "dist/*.sha256 in the published file list",
    )
    release_plant(
        "release job fail_on_unmatched_files lost",
        "          fail_on_unmatched_files: true",
        "          fail_on_unmatched_files: false",
        "fail_on_unmatched_files: true",
    )
    release_plant(
        "laptop release build changed",
        "      - run: cargo build --release --locked -p sb-shell-laptop --features shell,ble,custom-protocol",
        "      - run: cargo build --release --locked -p sb-shell-laptop --features shell,ble",
        "the laptop release build",
    )
    release_plant(
        "laptop AppImage step lost",
        "            --bundles appimage \\",
        "            --bundles deb \\",
        "the AppImage bundle step",
    )
    release_plant(
        "laptop tarball checksum lost",
        '          (cd dist && sha256sum "${name}.tar.gz" > "${name}.tar.gz.sha256")',
        "          true",
        "the tarball checksum",
    )
    release_plant(
        "laptop release-assets upload lost",
        "          name: release-assets\n          path: dist/*",
        "          name: release-assets-laptop\n          path: dist/*",
        "the laptop's `release-assets` artifact upload",
    )
    release_plant(
        "laptop release notes step lost",
        '        run: python3 scripts/release-notes.py --tag "$TAG" --out release-notes.md',
        "        run: true",
        "the release notes step",
    )

    # The plan's §7 device-acceptance checklist (BE-98).
    plant(
        "plan device checklist heading lost",
        lambda s: s.__setitem__(
            "plan",
            s["plan"].replace(
                "6. **The operator's device acceptance at the stop point after order 66**", ""
            ),
        ),
        "the device-acceptance checklist (§7 step 6)",
    )
    plant(
        "plan download + .sha256 step lost",
        lambda s: s.__setitem__(
            "plan",
            s["plan"].replace(
                "Download `statsbiker-<v>-android-arm64-v8a.apk` from the release and check `.sha256`",
                "Download the APK",
            ),
        ),
        "the checklist's download + `.sha256` step",
    )
    plant(
        "plan install step lost",
        lambda s: s.__setitem__("plan", s["plan"].replace("Install on the Android 12+ phone", "Install the app")),
        "the checklist's install step",
    )
    plant(
        "plan three-taps step lost",
        lambda s: s.__setitem__(
            "plan", s["plan"].replace("`Start workout` → `Choose` → `GO` (three taps)", "start a workout")
        ),
        "the checklist's three-taps step",
    )
    plant(
        "plan same-signing-key update step lost",
        lambda s: s.__setitem__(
            "plan",
            s["plan"].replace(
                "Install the next version over this one without uninstalling (same signing key)",
                "Install the next version",
            ),
        ),
        "the checklist's same-signing-key update step",
    )

    # 20: 16 KB page size — the link flag, the launch gate script and its wiring.
    plant(
        "cargo config target table lost",
        lambda s: s.__setitem__(
            "cargo_config",
            s["cargo_config"].replace(
                "[target.aarch64-linux-android]", "[target.aarch64-linux-gnu]"
            ),
        ),
        "missing the `[target.aarch64-linux-android]` table",
    )
    plant(
        "cargo config page-size link flag lost",
        lambda s: s.__setitem__(
            "cargo_config",
            s["cargo_config"].replace("max-page-size=16384", "max-page-size=4096"),
        ),
        "lost the 16 KB page-size link flag",
    )
    plant(
        "cargo config relro page-size link flag lost",
        lambda s: s.__setitem__(
            "cargo_config",
            s["cargo_config"].replace("common-page-size=16384", "common-page-size=4096"),
        ),
        "lost the RELRO page-size flag",
    )
    plant(
        "cargo config rustflags lost",
        lambda s: s.__setitem__(
            "cargo_config", s["cargo_config"].replace("rustflags", "flags")
        ),
        "carries no `rustflags`",
    )
    plant(
        "launch gate script missing",
        lambda s: s.__setitem__("launch_test", None),
        "scripts/apk_launch_test.py is missing",
    )
    plant(
        "launch gate signing-block check lost",
        lambda s: s.__setitem__(
            "launch_test", s["launch_test"].replace("APK Sig Block 42", "sig")
        ),
        "the APK Signing Block check (T6)",
    )
    plant(
        "launch gate self-test lost",
        lambda s: s.__setitem__(
            "launch_test", s["launch_test"].replace("--self-test", "--fixture")
        ),
        "the --self-test fixture mode",
    )
    plant(
        "launch gate 16 KB alignment check lost",
        lambda s: s.__setitem__(
            "launch_test", s["launch_test"].replace("0x4000", "0x1000")
        ),
        "the PT_LOAD p_align >= 0x4000 check (T2)",
    )

    launch_step = (
        "      - name: Assert the APK launch invariants (16 KB page size, JNI symbols, "
        "embedded frontend, signature)\n"
    )
    plant(
        "apk job launch gate lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                launch_step + '        run: python3 scripts/apk_launch_test.py "$RUNNER_TEMP/$APK_ASSET"\n',
                "",
            ),
        ),
        "lost the APK launch-invariant gate",
    )

    def apk_launch_gate_after_upload(s: dict[str, Any]) -> None:
        step = (
            launch_step
            + '        run: python3 scripts/apk_launch_test.py "$RUNNER_TEMP/$APK_ASSET"\n'
        )
        platforms = s["platforms"].replace(step, "")
        platforms = platforms.replace(
            "          path: statsbiker-${VERSION_NAME}-android-arm64-v8a.apk\n",
            "          path: statsbiker-${VERSION_NAME}-android-arm64-v8a.apk\n" + step,
        )
        s["platforms"] = platforms

    plant(
        "apk job launch gate after the upload",
        apk_launch_gate_after_upload,
        "must run the APK launch-invariant gate before the APK artifact upload",
    )

    def apk_launch_gate_before_the_signer(s: dict[str, Any]) -> None:
        step = (
            launch_step
            + '        run: python3 scripts/apk_launch_test.py "$RUNNER_TEMP/$APK_ASSET"\n'
        )
        platforms = s["platforms"].replace(step, "")
        platforms = platforms.replace(
            "        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci\n",
            "        run: cargo tauri android build --apk --target aarch64 --features shell,ble --ci\n"
            + step,
        )
        s["platforms"] = platforms

    plant(
        "apk job launch gate before the signer assertion",
        apk_launch_gate_before_the_signer,
        "must run the apksigner signer assertion before the APK launch-invariant gate",
    )

    release_plant(
        "release android launch gate lost",
        '        run: python3 scripts/apk_launch_test.py "dist/$APK_ASSET"',
        "        run: true",
        "lost the APK launch-invariant gate",
    )

    def release_launch_gate_after_upload(s: dict[str, Any]) -> None:
        step = (
            launch_step
            + '        run: python3 scripts/apk_launch_test.py "dist/$APK_ASSET"\n'
        )
        release = s["release"].replace(step, "")
        release = release.replace(
            "          name: release-assets-android\n          path: dist/*\n",
            "          name: release-assets-android\n          path: dist/*\n" + step,
        )
        s["release"] = release

    plant(
        "release android launch gate after the upload",
        release_launch_gate_after_upload,
        "must run the APK launch-invariant gate before the Android release-asset upload",
    )

    def release_launch_gate_before_packaging(s: dict[str, Any]) -> None:
        step = (
            launch_step
            + '        run: python3 scripts/apk_launch_test.py "dist/$APK_ASSET"\n'
        )
        release = s["release"].replace(step, "")
        release = release.replace(
            "      - name: Package the APK and its checksum into dist/\n",
            step + "      - name: Package the APK and its checksum into dist/\n",
        )
        s["release"] = release

    plant(
        "release android launch gate before packaging",
        release_launch_gate_before_packaging,
        "must run the .sha256 packaging before the APK launch-invariant gate",
    )

    plant(
        "design job loses the launch gate self-test",
        lambda s: s.__setitem__(
            "ci",
            s["ci"].replace("python3 scripts/apk_launch_test.py --self-test\n", ""),
        ),
        "apk_launch_test.py --self-test",
    )
    return failures


def _git(*args: str) -> str:
    return subprocess.run(
        ["git", "-C", str(ROOT), *args],
        check=False,
        capture_output=True,
        text=True,
    ).stdout


def _git_ignored(path: str) -> bool:
    result = subprocess.run(
        ["git", "-C", str(ROOT), "check-ignore", "-q", path],
        check=False,
        capture_output=True,
        text=True,
    )
    return result.returncode == 0


def _is_secret_path(path: str) -> bool:
    name = path.rsplit("/", 1)[-1]
    return name in SECRET_BASENAMES or name.endswith(SECRET_SUFFIXES)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Android build gate (BE-91)")
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="plant one fault per rule in memory and assert each is caught",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        failures = self_test()
        if failures:
            for failure in failures:
                print(f"FAIL  check-android-build --self-test: {failure}")
            return 1
        print(
            "PASS  check-android-build --self-test: planted faults caught, clean fixture accepted"
        )
        return 0

    for path in (
        CONF,
        PLATFORMS,
        ARCH,
        CI,
        RELEASE,
        PLAN,
        GITIGNORE,
        ROOT / MANIFEST_REL,
        ROOT / PROGUARD_REL,
        ROOT / GRADLE_REL,
        ROOT / VERIFICATION_METADATA_REL,
        ROOT / CARGO_CONFIG_REL,
    ):
        if not path.is_file():
            print(f"FAIL  check-android-build: missing {path.relative_to(ROOT)}")
            return 1

    try:
        conf = json.loads(CONF.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        print(f"FAIL  check-android-build: tauri.conf.json is not valid JSON ({error})")
        return 1

    tracked_android = [
        line
        for line in _git("ls-files", "--", GEN_REL).splitlines()
        if line.strip()
    ]
    tracked_all = [line for line in _git("ls-files").splitlines() if line.strip()]
    tracked_secret_files = [path for path in tracked_all if _is_secret_path(path)]

    # §8.11 (BE-93): the phone app's own sources (Rust, Kotlin, Java) must not
    # name a location API.
    app_sources: dict[str, str] = {}
    for path in tracked_all:
        if path.startswith(SRC_TAURI_REL + "/") and path.endswith((".rs", ".kt", ".java")):
            full = ROOT / path
            if full.is_file():
                app_sources[path] = full.read_text(encoding="utf-8", errors="replace")

    errors = check_all(
        {
            "conf": conf,
            "platforms": PLATFORMS.read_text(encoding="utf-8"),
            "arch": ARCH.read_text(encoding="utf-8"),
            "ci": CI.read_text(encoding="utf-8"),
            "release": RELEASE.read_text(encoding="utf-8"),
            "plan": PLAN.read_text(encoding="utf-8"),
            "gitignore": GITIGNORE.read_text(encoding="utf-8"),
            "tracked_android": tracked_android,
            "tracked_secret_files": tracked_secret_files,
            "manifest": (ROOT / MANIFEST_REL).read_text(encoding="utf-8"),
            "proguard": (ROOT / PROGUARD_REL).read_text(encoding="utf-8"),
            "gradle": (ROOT / GRADLE_REL).read_text(encoding="utf-8"),
            "verification_metadata": (
                (ROOT / VERIFICATION_METADATA_REL).read_text(encoding="utf-8")
                if (ROOT / VERIFICATION_METADATA_REL).is_file()
                else None
            ),
            "cargo_config": (ROOT / CARGO_CONFIG_REL).read_text(encoding="utf-8"),
            "launch_test": (
                (ROOT / LAUNCH_TEST_REL).read_text(encoding="utf-8")
                if (ROOT / LAUNCH_TEST_REL).is_file()
                else None
            ),
            "app_sources": app_sources,
            "git_ignore": {
                "gen_android": _git_ignored(GEN_REL),
                "gen_source": _git_ignored(f"{GEN_REL}/app/src/main/AndroidManifest.xml"),
                "gen_activity": _git_ignored(
                    f"{GEN_REL}/app/src/main/java/{APP_IDENTIFIER.replace('.', '/')}/MainActivity.kt"
                ),
                "gen_wrapper": _git_ignored(
                    f"{GEN_REL}/gradle/wrapper/gradle-wrapper.properties"
                ),
                "gen_build": _git_ignored(
                    f"{GEN_REL}/app/build/outputs/apk/universal/release/app-universal-release.apk"
                ),
                "gen_buildsrc_build": _git_ignored(f"{GEN_REL}/buildSrc/build/libs/buildSrc.jar"),
                "gen_gradle_cache": _git_ignored(f"{GEN_REL}/buildSrc/.gradle/cache.properties"),
                "gen_local_properties": _git_ignored(f"{GEN_REL}/local.properties"),
                "gen_tauri_properties": _git_ignored(f"{GEN_REL}/app/tauri.properties"),
                "keystore_properties": _git_ignored(f"{GEN_REL}/keystore.properties"),
                "keystore_jks": _git_ignored(f"{SRC_TAURI_REL}/statsbiker-upload.jks"),
                "keystore_keystore": _git_ignored(f"{SRC_TAURI_REL}/release.keystore"),
                "keystore_idsig": _git_ignored(
                    f"{GEN_REL}/app/build/outputs/apk/universal/release/app-universal-release.apk.idsig"
                ),
            },
        }
    )
    if errors:
        for error in errors:
            print(f"FAIL  check-android-build: {error}")
        return 1
    print(
        "PASS  check-android-build: phone tauri.conf.json (Q55 identifier, no version, "
        "autoIncrementVersionCode false, minSdk 24, frontendDist -> ui/dist), the "
        "android (apk, aarch64) job asserts the committed gen/android tree and never "
        "runs init, writes tauri.properties, reads the release keystore from the three "
        "GitHub Secrets into gen/android/keystore.properties (unsigned PR/main run or "
        "signed, tag run refuses without them — BE-97), builds the radio variant "
        "(shell,ble), asserts package/version/minSdk with aapt2 badging, the "
        "Bluetooth/location permissions and the optional ble feature (BE-93), the "
        "foreground-service permissions and the one connectedDevice <service> with "
        "aapt2 dump xmltree (BE-99), the "
        "RideRecordingService class in the dex (BE-100), the "
        "btleplug Java classes in the dex and the native library in the APK (BE-95), "
        "asserts the signer with apksigner verify --print-certs --verbose against "
        "ANDROID_CERT_SHA256 (BE-97), removes the keystore and keystore.properties, "
        "android (check) (shell, shell,sim, ble) + shell matrix, gen/android tracked "
        "without build outputs, the Gradle dependency verification metadata "
        "(verification-metadata.xml pins AGP 9.5.2, Kotlin 2.2.10 and the "
        "AndroidX/Material artifacts by sha256 — text:S8569) and its committed-tree "
        "assertion in both android jobs, the release signing config in "
        "app/build.gradle.kts "
        "(conditional on keystore.properties, BE-97), the BE-93 manifest "
        "(BT/location permissions, optional BLE feature), the BE-99 manifest "
        "(the four recording foreground-service permissions, the one "
        "RideRecordingService with connectedDevice and exported=false, no other "
        "service or receiver), the BE-100 RideRecordingService.kt source contract and "
        "Probe.kt glue tokens, the BE-101 Probe.kt screen-awake window flag "
        "(FLAG_KEEP_SCREEN_ON), the BE-103 non-sticky service guard (never "
        "START_STICKY, D-APK-12 (6)), the BE-104 Radio.kt OS suspension signal "
        "(Bluetooth state broadcast and activity lifecycle tokens) and its "
        "MainActivity hooks, the issue 430/457 SafeArea.kt WindowInsets bridge "
        "(decor-view listener, --sb-android-inset-top/--sb-android-inset-bottom "
        "through the __sbSafeArea JS interface + document-start pull and "
        "evaluateJavascript, the wry onWebViewCreate hook) and its MainActivity hooks, the "
        "btleplug ProGuard keep rules, the carried btleplug Java sources and Ble.kt "
        "(BE-95), Ble.init() in MainActivity.onCreate, no location API in the app "
        "sources, only the three signing secrets. references, signing key material "
        "ignored and no tracked keystore agree; release.yml's android job builds the "
        "signed tag APK (shell,ble, the three secrets required — never unsigned), "
        "asserts the tag's versionName/versionCode/minSdk/identifier with aapt2 and the "
        "signer with apksigner against ANDROID_CERT_SHA256 BEFORE packaging "
        "dist/statsbiker-<v>-android-arm64-v8a.apk + .sha256, uploads "
        "release-assets-android, the release job needs the android job and publishes "
        "dist/*.apk beside the untouched laptop files, and the plan's §7 step 6 "
        "device-acceptance checklist is in place (BE-98); the 16 KB page-size launch gate "
        f"agrees: {CARGO_CONFIG_REL} passes `-Wl,-z,{PAGE_SIZE_VALUE}` for "
        f"{ANDROID_TARGET}, {LAUNCH_TEST_REL} exists and stays a real gate, "
        "platforms.yml's android (apk, aarch64) runs it on the packaged APK after the "
        "build and the signer assertion and before the artifact upload, release.yml's "
        "android job runs it on dist/statsbiker-<v>-android-arm64-v8a.apk before the "
        "upload, and ci.yml's design job runs its --self-test"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
