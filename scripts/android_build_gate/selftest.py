"""The --self-test block: plants one fault per rule in memory."""
from __future__ import annotations

import copy
from typing import Any

from .checks import *  # noqa: F401,F403
from .constants import *  # noqa: F401,F403
from .sources import *  # noqa: F401,F403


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
    plant("no setup-java", lambda s: s.__setitem__("platforms", s["platforms"].replace("actions/setup-java@v5", "actions/setup-java@v4")), "JDK setup action")
    plant("jdk 21", lambda s: s.__setitem__("platforms", s["platforms"].replace("java-version: '17'", "java-version: '21'")), "JDK 17")
    plant("no setup-android", lambda s: s.__setitem__("platforms", s["platforms"].replace("android-actions/setup-android@v4", "actions/setup-android@v1")), "Android SDK command-line tools setup")
    plant("no platform package", lambda s: s.__setitem__("platforms", s["platforms"].replace('sdkmanager "platform-tools" "platforms;android-37.0"', 'sdkmanager "platform-tools"')), "platforms;android-")
    plant("no build-tools", lambda s: s.__setitem__("platforms", s["platforms"].replace("build-tools;${BUILD_TOOLS}", "extra")), "build-tools;")
    plant("no NDK_HOME", lambda s: s.__setitem__("platforms", s["platforms"].replace("NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}", "FOO: bar")), "NDK_HOME")
    plant("wrong NDK pin", lambda s: s.__setitem__("platforms", s["platforms"].replace("ndk-version: r30", "ndk-version: r26b")), "r30")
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
        end = platforms.index("      - uses: actions/upload-artifact@v6", start)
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
            '      <component group="com.android.tools.build" name="gradle" version="9.5.3">'
        )
        end = text.index("      </component>\n", start) + len("      </component>\n")
        s["verification_metadata"] = text[:start] + text[end:]

    plant(
        "verification metadata loses the pinned AGP checksum",
        drop_agp_verification_component,
        "com.android.tools.build:gradle:9.5.3 has no sha256 checksum entry",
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
        "a second receiver declared",
        '        <receiver android:name=".RideActionReceiver" android:exported="false" />\n',
        '        <receiver android:name=".RideActionReceiver" android:exported="false" />\n'
        '        <receiver android:name=".BootReceiver" android:exported="false" />\n',
        "exactly one <receiver> must be declared",
    )
    manifest_plant(
        "the action receiver is missing",
        '        <receiver android:name=".RideActionReceiver" android:exported="false" />\n',
        "",
        "exactly one <receiver> must be declared",
    )
    manifest_plant(
        "the wrong receiver is declared",
        '        <receiver android:name=".RideActionReceiver" android:exported="false" />\n',
        '        <receiver android:name=".BootReceiver" android:exported="false" />\n',
        'the one <receiver> must be android:name=".RideActionReceiver"',
    )
    manifest_plant(
        "the action receiver is exported",
        '        <receiver android:name=".RideActionReceiver" android:exported="false" />\n',
        '        <receiver android:name=".RideActionReceiver" android:exported="true" />\n',
        'RideActionReceiver must declare android:exported="false"',
    )
    manifest_plant(
        "unexpected location-adjacent permission",
        '    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />\n',
        '    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />\n'
        '    <uses-permission android:name="android.permission.ACCESS_BACKGROUND_LOCATION" />\n',
        "unexpected permission android.permission.ACCESS_BACKGROUND_LOCATION",
    )
    manifest_plant(
        "manifest loses the launcher icon",
        '        android:icon="@mipmap/ic_launcher"\n',
        "",
        '<application android:icon> must be "@mipmap/ic_launcher"',
    )
    manifest_plant(
        "manifest loses the round icon",
        '        android:roundIcon="@mipmap/ic_launcher_round"\n',
        "",
        '<application android:roundIcon> must be "@mipmap/ic_launcher_round"',
    )
    manifest_plant(
        "round icon points at a non-round render",
        'android:roundIcon="@mipmap/ic_launcher_round"',
        'android:roundIcon="@mipmap/ic_launcher"',
        '<application android:roundIcon> must be "@mipmap/ic_launcher_round"',
    )

    # Issue 684: the adaptive launcher icon (mipmap-anydpi-v26 XMLs, the two
    # drawable references and the full-bleed #0E1116 background layer).
    plant(
        "adaptive ic_launcher.xml missing",
        lambda s: s["adaptive_icon"].__setitem__("ic_launcher", None),
        "res/mipmap-anydpi-v26/ic_launcher.xml is missing",
    )
    plant(
        "adaptive ic_launcher_round.xml missing",
        lambda s: s["adaptive_icon"].__setitem__("ic_launcher_round", None),
        "res/mipmap-anydpi-v26/ic_launcher_round.xml is missing",
    )
    plant(
        "adaptive icon root is not <adaptive-icon>",
        lambda s: s["adaptive_icon"].__setitem__(
            "ic_launcher",
            s["adaptive_icon"]["ic_launcher"]
            .replace("<adaptive-icon xmlns", "<layer-list xmlns")
            .replace("</adaptive-icon>", "</layer-list>"),
        ),
        "the root element must be <adaptive-icon>",
    )
    plant(
        "adaptive icon is not well-formed XML",
        lambda s: s["adaptive_icon"].__setitem__(
            "ic_launcher_round",
            s["adaptive_icon"]["ic_launcher_round"].replace("<adaptive-icon", "<<adaptive-icon"),
        ),
        "res/mipmap-anydpi-v26/ic_launcher_round.xml: not well-formed XML",
    )
    plant(
        "adaptive background layer dropped",
        lambda s: s["adaptive_icon"].__setitem__(
            "ic_launcher",
            s["adaptive_icon"]["ic_launcher"].replace(
                '    <background android:drawable="@drawable/ic_launcher_background" />\n', ""
            ),
        ),
        "res/mipmap-anydpi-v26/ic_launcher.xml: missing the <background> layer",
    )
    plant(
        "adaptive foreground layer dropped",
        lambda s: s["adaptive_icon"].__setitem__(
            "ic_launcher_round",
            s["adaptive_icon"]["ic_launcher_round"].replace(
                '    <foreground android:drawable="@drawable/ic_launcher_foreground" />\n', ""
            ),
        ),
        "res/mipmap-anydpi-v26/ic_launcher_round.xml: missing the <foreground> layer",
    )
    plant(
        "adaptive background reference lost",
        lambda s: s["adaptive_icon"].__setitem__(
            "ic_launcher",
            s["adaptive_icon"]["ic_launcher"].replace(
                "@drawable/ic_launcher_background", "@drawable/ic_launcher_bg"
            ),
        ),
        '<background android:drawable> must be "@drawable/ic_launcher_background"',
    )
    plant(
        "adaptive foreground reference lost",
        lambda s: s["adaptive_icon"].__setitem__(
            "ic_launcher_round",
            s["adaptive_icon"]["ic_launcher_round"].replace(
                "@drawable/ic_launcher_foreground", "@drawable/ic_launcher_mark"
            ),
        ),
        '<foreground android:drawable> must be "@drawable/ic_launcher_foreground"',
    )
    plant(
        "adaptive background drawable missing",
        lambda s: s["adaptive_icon"].__setitem__("background", None),
        "res/drawable/ic_launcher_background.xml is missing",
    )
    plant(
        "adaptive background drawable is a masked circle again",
        lambda s: s["adaptive_icon"].__setitem__(
            "background",
            s["adaptive_icon"]["background"].replace(
                "M0,0 H108 V108 H0 Z", "M54,0 A54,54 0 1,0 54,108 A54,54 0 1,0 54,0 Z"
            ),
        ),
        "res/drawable/ic_launcher_background.xml: the background layer must be the full-bleed",
    )
    plant(
        "adaptive background drawable loses the brand colour",
        lambda s: s["adaptive_icon"].__setitem__(
            "background",
            s["adaptive_icon"]["background"].replace("#0E1116", "#0E1117"),
        ),
        "res/drawable/ic_launcher_background.xml: the background layer must be the full-bleed",
    )
    plant(
        "adaptive background drawable viewport not 108",
        lambda s: s["adaptive_icon"].__setitem__(
            "background",
            s["adaptive_icon"]["background"].replace(
                'android:viewportWidth="108"', 'android:viewportWidth="512"'
            ),
        ),
        "the viewport must be 108 x 108 dp",
    )
    plant(
        "adaptive foreground drawable missing",
        lambda s: s["adaptive_icon"].__setitem__("foreground", None),
        "res/drawable-v24/ic_launcher_foreground.xml is missing",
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
        "proguard loses the RideActionReceiver keep rule",
        lambda s: s.__setitem__("proguard", s["proguard"].replace("-keep class de.xy8000.statsbiker.RideActionReceiver { *; }\n", "")),
        "-keep class de.xy8000.statsbiker.RideActionReceiver { *; }",
    )
    plant(
        "proguard loses the RideOpen bridge keep members",
        lambda s: s.__setitem__(
            "proguard",
            s["proguard"].replace(
                "-keepclassmembers class de.xy8000.statsbiker.RideOpen$Bridge {\n",
                "",
            ),
        ),
        RIDE_OPEN_BRIDGE_KEEP,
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
    # #694 (CLU-21, PLT-22): the cluster role's contract — the one JNI entry,
    # the cluster channel and the wake-lock tag that now covers both roles.
    plant(
        "RideRecordingService.kt drops applyState",
        lambda s: s["app_sources"].__setitem__(
            RIDE_SERVICE_KT_REL,
            s["app_sources"][RIDE_SERVICE_KT_REL].replace("applyState", "__missing__"),
        ),
        "applyState",
    )
    plant(
        "RideRecordingService.kt drops the cluster_sync channel",
        lambda s: s["app_sources"].__setitem__(
            RIDE_SERVICE_KT_REL,
            s["app_sources"][RIDE_SERVICE_KT_REL].replace("cluster_sync", "__missing__"),
        ),
        "cluster_sync",
    )
    plant(
        "RideRecordingService.kt returns to the old ride-only wake-lock tag",
        lambda s: s["app_sources"].__setitem__(
            RIDE_SERVICE_KT_REL,
            s["app_sources"][RIDE_SERVICE_KT_REL].replace(
                '"StatsBiker::background"', '"StatsBiker::ride"'
            ),
        ),
        "StatsBiker::background",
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
        "      - uses: actions/setup-java@v5",
        "      - uses: actions/setup-java@v4",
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
        "      - uses: android-actions/setup-android@v4",
        "      - uses: actions/setup-android@v1",
        "Android SDK command-line tools setup",
    )
    release_plant(
        "release android NDK pin lost",
        "          ndk-version: r30",
        "          ndk-version: r26b",
        "pinned NDK r30",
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
        "      - uses: actions/upload-artifact@v6\n"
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

    # 23: PLT-22, CLU-10 (issue #699) — the live ride notification's Kotlin
    # surface (statics, receiver, tap bridge, activity/app hooks, icon) and
    # the Android job assertions for it.
    plant(
        "RideActionReceiver.kt missing",
        lambda s: s["app_sources"].pop(RIDE_ACTION_RECEIVER_KT_REL, None),
        "RideActionReceiver.kt is missing",
    )
    plant(
        "RideOpen.kt missing",
        lambda s: s["app_sources"].pop(RIDE_OPEN_KT_REL, None),
        "RideOpen.kt is missing",
    )
    plant(
        "SbApplication.kt missing",
        lambda s: s["app_sources"].pop(SB_APPLICATION_KT_REL, None),
        "SbApplication.kt is missing",
    )
    for token, _label in LIVE_NOTIFICATION_SERVICE_TOKENS:
        plant(
            f"RideRecordingService.kt loses {token} (issue #699)",
            lambda s, t=token: s["app_sources"].__setitem__(
                RIDE_SERVICE_KT_REL,
                s["app_sources"][RIDE_SERVICE_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token in LIVE_NOTIFICATION_SERVICE_FORBIDDEN:
        plant(
            f"RideRecordingService.kt carries the old inline copy {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                RIDE_SERVICE_KT_REL,
                s["app_sources"][RIDE_SERVICE_KT_REL] + f"\n// {t}\n",
            ),
            "old inline ride copy",
        )
    for token, _label in RIDE_ACTION_RECEIVER_TOKENS:
        plant(
            f"RideActionReceiver.kt loses {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                RIDE_ACTION_RECEIVER_KT_REL,
                s["app_sources"][RIDE_ACTION_RECEIVER_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in RIDE_OPEN_KT_TOKENS:
        plant(
            f"RideOpen.kt loses {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                RIDE_OPEN_KT_REL,
                s["app_sources"][RIDE_OPEN_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in LIVE_NOTIFICATION_ACTIVITY_TOKENS:
        plant(
            f"MainActivity.kt loses {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                MAIN_ACTIVITY_REL,
                s["app_sources"][MAIN_ACTIVITY_REL].replace(t, "__missing__"),
            ),
            token,
        )
    for token, _label in LIVE_NOTIFICATION_APP_TOKENS:
        plant(
            f"SbApplication.kt loses {token}",
            lambda s, t=token: s["app_sources"].__setitem__(
                SB_APPLICATION_KT_REL,
                s["app_sources"][SB_APPLICATION_KT_REL].replace(t, "__missing__"),
            ),
            token,
        )
    plant(
        "gen/android tracked RideOpen.kt missing",
        lambda s: s.__setitem__(
            "tracked_android",
            [p for p in s["tracked_android"] if p != RIDE_OPEN_KT_REL],
        ),
        "RideOpen.kt is missing",
    )
    plant(
        "gen/android tracked ic_stat_ride.xml missing",
        lambda s: s.__setitem__(
            "tracked_android",
            [p for p in s["tracked_android"] if p != RIDE_STAT_ICON_REL],
        ),
        "ic_stat_ride.xml is missing",
    )
    plant(
        "apk job RideActionReceiver.kt tree assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "de/xy8000/statsbiker/RideActionReceiver.kt\n",
                "",
            ),
        ),
        "RideActionReceiver.kt — the live notification's action receiver",
    )
    plant(
        "apk job RideOpen.kt tree assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/java/"
                "de/xy8000/statsbiker/RideOpen.kt\n",
                "",
            ),
        ),
        "RideOpen.kt — the live notification's tap bridge",
    )
    plant(
        "apk job ic_stat_ride tree assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          test -f apps/phone/src-tauri/gen/android/app/src/main/res/"
                "drawable/ic_stat_ride.xml\n",
                "",
            ),
        ),
        "ic_stat_ride.xml — the live notification's monochrome small icon",
    )
    plant(
        "apk job receiver block assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          RECEIVERS_XML=\"$RUNNER_TEMP/receivers-xmltree.txt\"\n",
                "",
            ),
        ),
        "live-notification receiver block assertion",
    )
    plant(
        "apk job receiver no-intent-filter assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                '          ! grep -qE \'^[[:space:]]*E: intent-filter\' "$RECEIVERS_XML"\n',
                "",
            ),
        ),
        "no-intent-filter assertion",
    )
    plant(
        "apk job RideActionReceiver name assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                '          grep -qE \'^[[:space:]]*A: [^ ]*:name\\(0x01010003\\)='
                '"de\\.xy8000\\.statsbiker\\.RideActionReceiver"\' "$RECEIVERS_XML"\n',
                "",
            ),
        ),
        "RideActionReceiver name assertion",
    )
    plant(
        "apk job RideActionReceiver dex assertion lost",
        lambda s: s.__setitem__(
            "platforms",
            s["platforms"].replace(
                "          grep -qF 'Lde/xy8000/statsbiker/RideActionReceiver;' "
                "\"$DEX_STRINGS\"\n",
                "",
            ),
        ),
        "dex assertion of RideActionReceiver",
    )
    return failures
