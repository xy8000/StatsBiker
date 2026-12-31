"""Fixtures and source builders the self-test loads in memory."""
from __future__ import annotations

from typing import Any

from .constants import *  # noqa: F401,F403


APK_JOB_FIXTURE = """  android-apk:
    name: android (apk, aarch64)
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: actions/setup-java@v5
        with:
          distribution: temurin
          java-version: '17'
      - uses: android-actions/setup-android@v4
        with:
          packages: platform-tools
      - uses: nttld/setup-ndk@v1
        id: ndk
        with:
          ndk-version: r30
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
      - uses: actions/setup-node@v5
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
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/RideActionReceiver.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/RideOpen.kt
          test -f apps/phone/src-tauri/gen/android/app/src/main/res/drawable/ic_stat_ride.xml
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
          RECEIVERS_XML="$RUNNER_TEMP/receivers-xmltree.txt"
          awk '/^[[:space:]]*E: receiver( |$)/ { if (block ~ /RideActionReceiver/) print block; block=$0 ORS; inrec=1; next } inrec && /^[[:space:]]*E: / { if (block ~ /RideActionReceiver/) print block; block=""; inrec=0 } inrec { block = block $0 ORS } END { if (block ~ /RideActionReceiver/) print block }' "$XMLTREE" > "$RECEIVERS_XML"
          grep -qE '^[[:space:]]*A: [^ ]*:name\\(0x01010003\\)="de\\.xy8000\\.statsbiker\\.RideActionReceiver"' "$RECEIVERS_XML"
          grep -qE '^[[:space:]]*A: [^ ]*:exported\\(0x01010010\\)=false$' "$RECEIVERS_XML"
          ! grep -qE '^[[:space:]]*E: intent-filter' "$RECEIVERS_XML"
          unzip -p "$APK" 'classes*.dex' | strings -a > "$DEX_STRINGS"
          grep -qF 'Lcom/nonpolynomial/btleplug/android/impl/Adapter;' "$DEX_STRINGS"
          grep -qF 'Lcom/nonpolynomial/btleplug/android/impl/Peripheral;' "$DEX_STRINGS"
          grep -qF 'Lio/github/gedgygedgy/rust/ops/FnAdapter;' "$DEX_STRINGS"
          grep -qF 'Lio/github/gedgygedgy/rust/stream/Stream;' "$DEX_STRINGS"
          grep -qF 'Lde/xy8000/statsbiker/RideRecordingService;' "$DEX_STRINGS"
          grep -qF 'Lde/xy8000/statsbiker/RideActionReceiver;' "$DEX_STRINGS"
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
      - uses: actions/upload-artifact@v6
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
        android:roundIcon="@mipmap/ic_launcher_round"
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
        <receiver android:name=".RideActionReceiver" android:exported="false" />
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
-keep class de.xy8000.statsbiker.RideActionReceiver { *; }
-keepclassmembers class de.xy8000.statsbiker.RideOpen$Bridge {
    @android.webkit.JavascriptInterface <methods>;
}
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
      - uses: actions/checkout@v5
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
      - uses: actions/upload-artifact@v6
        with:
          name: release-assets
          path: dist/*
  android:
    name: build, sign and verify the android APK (arm64-v8a)
    needs: version
    if: ${{ !cancelled() && needs.version.result == 'skipped' }}
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
        with:
          ref: ${{ needs.version.outputs.tag || inputs.rebuild_tag || github.ref_name }}
      - uses: actions/setup-python@v6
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
      - uses: actions/setup-java@v5
        with:
          distribution: temurin
          java-version: '17'
      - uses: android-actions/setup-android@v4
        with:
          packages: platform-tools
      - uses: nttld/setup-ndk@v1
        id: ndk
        with:
          ndk-version: r30
      - name: Install the Android SDK platform and build-tools the build names
        run: |
          COMPILE_SDK=37
          BUILD_TOOLS=36.0.0
          sdkmanager "platform-tools" "platforms;android-37.0" "build-tools;${BUILD_TOOLS}"
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-linux-android
      - uses: actions/setup-node@v5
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
      - uses: actions/upload-artifact@v6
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
      - uses: actions/download-artifact@v7
        with:
          name: release-assets
          path: dist
      - uses: actions/download-artifact@v7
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
      - uses: softprops/action-gh-release@v3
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


# Issue 684: the adaptive launcher icon fixtures (API 26+) — the two
# mipmap-anydpi-v26 adaptive-icon XMLs, the full-bleed background layer and
# the mark-only foreground layer.
ADAPTIVE_ICON_FIXTURE = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
</adaptive-icon>
"""

ICON_BACKGROUND_FIXTURE = """<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path
        android:fillColor="#0E1116"
        android:pathData="M0,0 H108 V108 H0 Z" />
</vector>
"""

ICON_FOREGROUND_FIXTURE = """<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group
        android:translateX="17.0773"
        android:translateY="17.9657"
        android:scaleX="0.142147"
        android:scaleY="0.142147">
        <path
            android:pathData="M 218,196 A 104,104 0 1,0 264,330"
            android:strokeColor="#1F5EFF"
            android:strokeWidth="44" />
    </group>
</vector>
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
        SB_APPLICATION_KT_REL,
        RIDE_ACTION_RECEIVER_KT_REL,
        RIDE_OPEN_KT_REL,
        RIDE_STAT_ICON_REL,
        *(f"{JAVA_SOURCE_REL}/{rel}" for rel in BTLEPLUG_JAVA_FILES),
        f"{GEN_REL}/app/src/main/res/values/strings.xml",
        # Issue 684: the adaptive launcher icon files are part of the committed
        # gen/android source tree too.
        ADAPTIVE_ICON_LAUNCHER_REL,
        ADAPTIVE_ICON_ROUND_REL,
        ICON_BACKGROUND_REL,
        ICON_FOREGROUND_REL,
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
            'APK Signing Block (`APK Sig Block 42`). NDK r30 defaults to 16 KB but the flags stay pinned: needs\n'
            '`-Wl,-z,max-page-size=16384`; --self-test builds synthetic ELF/zip fixtures."""\n'
        ),
        "gitignore": (
            "node_modules/\ndist/\nbuild/\ntarget/\n"
            "keystore.properties\n*.jks\n*.keystore\n*.idsig\n"
        ),
        "tracked_android": gen_tracked_files(),
        "tracked_secret_files": [],
        "manifest": VALID_MANIFEST,
        "adaptive_icon": {
            "ic_launcher": ADAPTIVE_ICON_FIXTURE,
            "ic_launcher_round": ADAPTIVE_ICON_FIXTURE,
            "background": ICON_BACKGROUND_FIXTURE,
            "foreground": ICON_FOREGROUND_FIXTURE,
        },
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
                "    RideOpen.onIntent(intent)\n"
                "  }\n"
                "  override fun onNewIntent(intent: Intent) {\n"
                "    super.onNewIntent(intent)\n"
                "    setIntent(intent)\n"
                "    RideOpen.onNewIntent(intent)\n"
                "  }\n"
                "  override fun onWebViewCreate(webView: WebView) {\n"
                "    super.onWebViewCreate(webView)\n"
                "    SafeArea.onWebViewCreate(webView)\n"
                "    RideOpen.onWebViewCreate(webView)\n"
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
                "    RideOpen.detach()\n"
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
                "    const val NOTIFICATION_ID_MIRROR = 4202\n"
                "    const val ACTION_OPEN_RIDE = \"de.xy8000.statsbiker.action.OPEN_RIDE\"\n"
                "    fun canPromote(context: Context): Boolean = true\n"
                "    @JvmStatic fun attach(context: Context) {}\n"
                "    @JvmStatic fun configureChannel(name: String, description: String): Boolean = true\n"
                "    @JvmStatic fun showLive(payload: String): Boolean = true\n"
                "    @JvmStatic fun clearLive(role: String): Boolean = true\n"
                "    @JvmStatic fun applyState(ride: Int, cluster: Boolean): Boolean {\n"
                "      val activity = Probe.currentActivity() ?: return false\n"
                "      ContextCompat.startForegroundService(activity, Intent(activity, "
                "RideRecordingService::class.java))\n"
                "      ServiceCompat.startForeground(this, 1, n, "
                "ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)\n"
                "      return true\n"
                "    }\n"
                "  }\n"
                "  // NotificationChannel NotificationManager.IMPORTANCE_LOW\n"
                "  // NotificationCompat.PRIORITY_LOW NotificationCompat.InboxStyle setOngoing(true)\n"
                "  // setContentIntent setVisibility NotificationCompat.VISIBILITY_PUBLIC\n"
                "  // R.drawable.ic_stat_ride RideActionReceiver.INTENT_PAUSE RideActionReceiver.INTENT_RESUME\n"
                "  // PowerManager.PARTIAL_WAKE_LOCK \"StatsBiker::background\"\n"
                "  // START_NOT_STICKY BLUETOOTH_CONNECT BLUETOOTH_SCAN\n"
                "  // cluster_sync \"Cluster sync running\"\n"
                "  // \"Cluster sync is running while the app is minimised\"\n"
                "  // stopForeground(STOP_FOREGROUND_REMOVE)\n"
                "}\n"
            ),
            SB_APPLICATION_KT_REL: (
                "class SbApplication : Application() {\n"
                "  override fun onCreate() {\n"
                "    super.onCreate()\n"
                "    RideRecordingService.attach(applicationContext)\n"
                "  }\n"
                "}\n"
            ),
            RIDE_ACTION_RECEIVER_KT_REL: (
                "class RideActionReceiver : BroadcastReceiver() {\n"
                "  override fun onReceive(context: Context?, intent: Intent?) {\n"
                "    when (intent?.action) {\n"
                "      INTENT_PAUSE -> nativeAction(WORD_PAUSE)\n"
                "      INTENT_RESUME -> nativeAction(WORD_RESUME)\n"
                "      else -> return\n"
                "    }\n"
                "  }\n"
                "  private external fun nativeAction(action: Int): Boolean\n"
                "  companion object {\n"
                "    const val INTENT_PAUSE = \"de.xy8000.statsbiker.action.PAUSE\"\n"
                "    const val INTENT_RESUME = \"de.xy8000.statsbiker.action.RESUME\"\n"
                "  }\n"
                "}\n"
            ),
            RIDE_OPEN_KT_REL: (
                "object RideOpen {\n"
                "  fun onIntent(intent: Intent?) {\n"
                "    if (intent?.action == RideRecordingService.ACTION_OPEN_RIDE) pending.set(true)\n"
                "  }\n"
                "  fun onNewIntent(intent: Intent?) {\n"
                "    view.evaluateJavascript(\"window.dispatchEvent(new Event('sb-open-ride'))\", null)\n"
                "  }\n"
                "  fun onWebViewCreate(webView: WebView) {\n"
                "    webView.addJavascriptInterface(Bridge(), \"__sbRideOpen\")\n"
                "  }\n"
                "  class Bridge {\n"
                "    @JavascriptInterface fun pending(): Boolean = true\n"
                "  }\n"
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
