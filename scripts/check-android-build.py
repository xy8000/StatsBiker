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
     packages, NDK r30 with `NDK_HOME`, the `aarch64-linux-android` Rust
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
     declares a second `<service>`, a `<receiver>` other than the one
     non-exported `.RideActionReceiver` of the live notification (issue #699),
     or exports any component other than the generated launcher activity;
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
     3.12, JDK 17 + Android SDK + NDK r30 + the `aarch64-linux-android` rust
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
 16. BE-100 (PLT-22, PLT-21, PLT-12, §8.11, D-APK-12; issue #694, CLU-21):
     `gen/android` loses `RideRecordingService.kt` (the app's one background
     foreground service, carrying the ride and cluster roles) or its contract
     tokens — `ServiceCompat.startForeground`,
     `FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE`, `NotificationChannel`,
     `IMPORTANCE_LOW`, `PRIORITY_LOW`, `setOngoing(true)`, `PARTIAL_WAKE_LOCK`,
     the `"StatsBiker::background"` wake-lock tag, `START_NOT_STICKY`,
     `BLUETOOTH_CONNECT`/`BLUETOOTH_SCAN` prerequisite, `canPromote`,
     `stopForeground`, the one JNI role entry `applyState`, the
     `cluster_sync` channel with `Cluster sync running` and
     `Cluster sync is running while the app is minimised`,
     `Probe.currentActivity` and `startForegroundService` — or `Probe.kt`
     loses the notifications probe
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
     `-Wl,-z,common-page-size=16384` (NDK r30 defaults to 16 KB, but the flags
     stay pinned so the alignment never depends on the toolchain default again
     — r27d linked 4 KB-aligned and the v0.1.18 APK died in `dlopen` before the
     first frame), or the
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
     `<trusted-artifacts>` list, or loses the pinned AGP (9.5.3), Kotlin
     plugin (2.5.0) or AndroidX/Material component the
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


# The package lives beside this entry script (scripts/android_build_gate/).
sys.path.insert(0, str(Path(__file__).resolve().parent))

from android_build_gate.checks import check_all  # noqa: E402
from android_build_gate.constants import (  # noqa: E402
    ADAPTIVE_ICON_LAUNCHER_REL,
    ADAPTIVE_ICON_ROUND_REL,
    ANDROID_TARGET,
    APP_IDENTIFIER,
    ARCH,
    CARGO_CONFIG_REL,
    CI,
    CONF,
    GEN_REL,
    GITIGNORE,
    GRADLE_REL,
    ICON_BACKGROUND_REL,
    ICON_FOREGROUND_REL,
    LAUNCH_TEST_REL,
    MANIFEST_REL,
    PAGE_SIZE_VALUE,
    PLAN,
    PLATFORMS,
    PROGUARD_REL,
    RELEASE,
    ROOT,
    SECRET_BASENAMES,
    SECRET_SUFFIXES,
    SRC_TAURI_REL,
    VERIFICATION_METADATA_REL,
)
from android_build_gate.selftest import self_test  # noqa: E402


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


def _read_optional(rel: str) -> str | None:
    """Read a repo-relative text file, None when it is absent (the gate reports it)."""
    path = ROOT / rel
    return path.read_text(encoding="utf-8") if path.is_file() else None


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
            # Issue 684: the Android adaptive launcher icon layers. A missing
            # file is reported by the gate, not a crash here.
            "adaptive_icon": {
                "ic_launcher": _read_optional(ADAPTIVE_ICON_LAUNCHER_REL),
                "ic_launcher_round": _read_optional(ADAPTIVE_ICON_ROUND_REL),
                "background": _read_optional(ICON_BACKGROUND_REL),
                "foreground": _read_optional(ICON_FOREGROUND_REL),
            },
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
        "(verification-metadata.xml pins AGP 9.5.3, Kotlin 2.5.0 and the "
        "AndroidX/Material artifacts by sha256 — text:S8569) and its committed-tree "
        "assertion in both android jobs, the release signing config in "
        "app/build.gradle.kts "
        "(conditional on keystore.properties, BE-97), the BE-93 manifest "
        "(BT/location permissions, optional BLE feature), the issue 684 adaptive launcher "
        "icon (mipmap-anydpi-v26 ic_launcher and ic_launcher_round reference the full-bleed "
        "#0E1116 background and the mark foreground drawables), the BE-99 manifest "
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
