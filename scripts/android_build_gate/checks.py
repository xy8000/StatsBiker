"""The gate checks: each check_* function appends failures to errors."""
from __future__ import annotations

import os
import re
import xml.etree.ElementTree as ET
from typing import Any

from .constants import *  # noqa: F401,F403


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
        ("actions/setup-java@v5", "JDK setup action"),
        ("distribution: temurin", "Temurin JDK distribution"),
        ("android-actions/setup-android@v4", "Android SDK command-line tools setup"),
        ("platform-tools", "sdkmanager platform-tools"),
        ("platforms;android-", "sdkmanager platforms;android-<compileSdk>"),
        ("build-tools;", "sdkmanager build-tools;<version>"),
        ("nttld/setup-ndk@v1", "NDK setup action"),
        ("ndk-version: r30", "pinned NDK r30"),
        ("NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}", "NDK_HOME exported from the NDK step"),
        ("dtolnay/rust-toolchain@stable", "Rust toolchain"),
        ("targets: aarch64-linux-android", "aarch64-linux-android Rust target"),
        ("actions/setup-node@v5", "node setup action"),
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
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/RideActionReceiver.kt",
            "the assertion of the committed RideActionReceiver.kt — the live notification's action receiver (issue #699)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/java/de/xy8000/statsbiker/RideOpen.kt",
            "the assertion of the committed RideOpen.kt — the live notification's tap bridge (issue #699)",
        ),
        (
            "test -f apps/phone/src-tauri/gen/android/app/src/main/res/drawable/ic_stat_ride.xml",
            "the assertion of the committed ic_stat_ride.xml — the live notification's monochrome small icon (issue #699)",
        ),
        (
            "receivers-xmltree.txt",
            "the live-notification receiver block assertion (issue #699)",
        ),
        (
            f':name\\(0x01010003\\)="{re.escape(RIDE_ACTION_RECEIVER_CLASS)}"',
            "the RideActionReceiver name assertion (issue #699)",
        ),
        (
            RIDE_ACTION_RECEIVER_DEX_CLASS,
            "the built APK's dex assertion of RideActionReceiver (issue #699)",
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
            ":exported\\(0x01010010\\)=false$' \"$SERVICE_XML\"",
            "the service exported=false assertion (BE-99)",
        ),
        (
            ":exported\\(0x01010010\\)=false$' \"$RECEIVERS_XML\"",
            "the receiver exported=false assertion (issue #699)",
        ),
        (
            "! grep -qE '^[[:space:]]*E: intent-filter' \"$RECEIVERS_XML\"",
            "the receiver no-intent-filter assertion (issue #699)",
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
        ("actions/upload-artifact@v6", "artifact upload"),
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
        ("uses: actions/upload-artifact@v6", "the APK artifact upload"),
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

    NDK r27d linked aarch64 shared libraries with 4 KB segment alignment and the
    v0.1.18 release APK shipped such a library (PT_LOAD p_align=0x1000, the
    GNU_RELRO end 4096 past the page); bionic refused to map it out of the APK
    on a 16 KB device and the process died before the first frame. NDK r30
    (like r28+) defaults to 16 KB, but the flags stay pinned in the committed
    `.cargo/config.toml` under `[target.aarch64-linux-android]` so the
    alignment never depends on the NDK default again — and
    `scripts/apk_launch_test.py` is the gate that proves the packaged APK
    carries it.
    """
    cargo_config = sources.get("cargo_config") or ""
    table = re.search(
        rf"(?m)^\[target\.{re.escape(ANDROID_TARGET)}\]\s*$", cargo_config
    )
    if table is None:
        errors.append(
            f"{CARGO_CONFIG_REL}: missing the `[target.{ANDROID_TARGET}]` table — the 16 KB "
            "page-size link flag lives there (a 4 KB-aligned library does not load on a "
            "16 KB page-size device)"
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
                f"link flag `{PAGE_SIZE_LINK_FLAG}` — without it the PT_LOAD alignment "
                "depends on the NDK default (r27d linked p_align=0x1000) and the APK dies "
                "in dlopen on a 16 KB page-size device (v0.1.18)"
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
            ("actions/setup-python@v6", "the python setup action"),
            ("python-version: '3.12'", "python 3.12"),
            ("actions/setup-java@v5", "JDK setup action"),
            ("distribution: temurin", "Temurin JDK distribution"),
            ("android-actions/setup-android@v4", "Android SDK command-line tools setup"),
            ("platform-tools", "sdkmanager platform-tools"),
            ("platforms;android-", "sdkmanager platforms;android-<compileSdk>"),
            ("build-tools;", "sdkmanager build-tools;<version>"),
            ("nttld/setup-ndk@v1", "NDK setup action"),
            ("ndk-version: r30", "pinned NDK r30"),
            (
                "NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}",
                "NDK_HOME exported from the NDK step",
            ),
            ("dtolnay/rust-toolchain@stable", "Rust toolchain"),
            ("targets: aarch64-linux-android", "aarch64-linux-android Rust target"),
            ("actions/setup-node@v5", "node setup action"),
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
            ("uses: actions/upload-artifact@v6", "the Android release-asset upload"),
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
        SB_APPLICATION_KT_REL,
        RIDE_ACTION_RECEIVER_KT_REL,
        RIDE_OPEN_KT_REL,
        RIDE_STAT_ICON_REL,
        f"{GEN_REL}/app/src/main/res/values/strings.xml",
        ADAPTIVE_ICON_LAUNCHER_REL,
        ADAPTIVE_ICON_ROUND_REL,
        ICON_BACKGROUND_REL,
        ICON_FOREGROUND_REL,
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
    # Issue 655: the launcher icon stays @mipmap/ic_launcher (it is also the
    # recording notification's small icon, RideRecordingService.kt) and the
    # circular launcher render is declared as android:roundIcon.
    icon = application.get(A + "icon")
    if icon != "@mipmap/ic_launcher":
        errors.append(
            'AndroidManifest.xml: <application android:icon> must be "@mipmap/ic_launcher" '
            f"(got {icon!r}) — the launcher icon and the recording notification's small icon "
            "(R.mipmap.ic_launcher, RideRecordingService, BE-99) resolve to it (issue 655)"
        )
    round_icon = application.get(A + "roundIcon")
    if round_icon != "@mipmap/ic_launcher_round":
        errors.append(
            'AndroidManifest.xml: <application android:roundIcon> must be '
            f'"@mipmap/ic_launcher_round" (got {round_icon!r}) — launchers that represent apps '
            "with circular icons apply the circular mask to the round tile shipped in "
            "mipmap-*/ic_launcher_round.png (issue 655)"
        )
    # BE-99 (PLT-22; D-APK-12 (1)): exactly one <service> — .RideRecordingService,
    # android:foregroundServiceType="connectedDevice" (one type only), not
    # exported. No second <service>; exactly the one non-exported
    # .RideActionReceiver of the live notification (issue #699).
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
        receiver_name = element.get(A + "name")
        if receiver_name != RIDE_ACTION_RECEIVER_NAME:
            errors.append(
                "AndroidManifest.xml: the one <receiver> must be android:name="
                f'"{RIDE_ACTION_RECEIVER_NAME}" (got {receiver_name or "?"}) — issue #699 '
                "allows only the live notification's non-exported action receiver"
            )
    receivers = application.findall("receiver")
    if len(receivers) != 1:
        errors.append(
            "AndroidManifest.xml: exactly one <receiver> must be declared — "
            f'the non-exported {RIDE_ACTION_RECEIVER_NAME} of the live notification '
            f"(issue #699); found {len(receivers)}"
        )
    for receiver in receivers:
        receiver_name = receiver.get(A + "name")
        if receiver_name == RIDE_ACTION_RECEIVER_NAME:
            if receiver.get(A + "exported") != "false":
                errors.append(
                    f"AndroidManifest.xml: {RIDE_ACTION_RECEIVER_NAME} must declare "
                    f'android:exported="false" (got {receiver.get(A + "exported")!r}) — '
                    "the live notification's action receiver is not exported (issue #699)"
                )
            if receiver.findall("intent-filter") or receiver.findall("action"):
                errors.append(
                    f"AndroidManifest.xml: {RIDE_ACTION_RECEIVER_NAME} must carry no "
                    "intent filter — the notification's PendingIntents target it "
                    "explicitly (issue #699)"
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
    if not any(line.startswith(RIDE_OPEN_BRIDGE_KEEP) for line in rules):
        errors.append(
            f"proguard-rules.pro: missing the keep members rule `{RIDE_OPEN_BRIDGE_KEEP}` — "
            "the WebView reflects on the @JavascriptInterface `pending()` method of the "
            "notification tap bridge (issue #699)"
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
    """BE-100 (PLT-22, PLT-21, PLT-12, §8.11, D-APK-12; issue #694, CLU-21):
    the one background foreground service class (ride and cluster roles) and
    the probe glue it extends."""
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


def check_live_notification_wiring(app_sources: dict[str, str], errors: list[str]) -> None:
    """PLT-22, CLU-10 (issue #699): the live ride notification's Kotlin
    surface — the service statics (`showLive`/`clearLive`/`configureChannel`/
    `attach`, 4201 owner and 4202 mirror, InboxStyle, tap and action
    PendingIntents, the monochrome icon, no inline ride copy), the
    non-exported `RideActionReceiver` (`nativeAction` JNI word), the `RideOpen`
    tap bridge and the `MainActivity` / `SbApplication` hooks."""
    service = app_sources.get(RIDE_SERVICE_KT_REL)
    if service is None:
        errors.append(
            f"{RIDE_SERVICE_KT_REL} is missing — RideRecordingService.kt carries the "
            "live notification surface (issue #699)"
        )
    else:
        for token, label in LIVE_NOTIFICATION_SERVICE_TOKENS:
            if token not in service:
                errors.append(
                    f"{RIDE_SERVICE_KT_REL}: missing {label} (`{token}`) — issue #699 "
                    "fixes the live notification mechanism"
                )
        for token in LIVE_NOTIFICATION_SERVICE_FORBIDDEN:
            if token in service:
                errors.append(
                    f"{RIDE_SERVICE_KT_REL}: carries the old inline ride copy `{token}` — "
                    "the notification copy lives once in crates/sb-app/src/notifications.rs "
                    "(issue #699, no inline Kotlin copy)"
                )
    receiver = app_sources.get(RIDE_ACTION_RECEIVER_KT_REL)
    if receiver is None:
        errors.append(
            f"{RIDE_ACTION_RECEIVER_KT_REL} is missing — RideActionReceiver.kt is the "
            "live notification's quick-action receiver (issue #699)"
        )
    else:
        for token, label in RIDE_ACTION_RECEIVER_TOKENS:
            if token not in receiver:
                errors.append(
                    f"{RIDE_ACTION_RECEIVER_KT_REL}: missing {label} (`{token}`) — issue "
                    "#699 fixes the notification action path"
                )
    open_bridge = app_sources.get(RIDE_OPEN_KT_REL)
    if open_bridge is None:
        errors.append(
            f"{RIDE_OPEN_KT_REL} is missing — RideOpen.kt is the live notification's "
            "tap route into the Ride screen (issue #699)"
        )
    else:
        for token, label in RIDE_OPEN_KT_TOKENS:
            if token not in open_bridge:
                errors.append(
                    f"{RIDE_OPEN_KT_REL}: missing {label} (`{token}`) — issue #699 fixes "
                    "the notification tap bridge"
                )
    activity = app_sources.get(MAIN_ACTIVITY_REL)
    if activity is None:
        errors.append(
            f"{MAIN_ACTIVITY_REL} is missing — MainActivity wires the notification tap "
            "and action hooks (issue #699)"
        )
    else:
        for token, label in LIVE_NOTIFICATION_ACTIVITY_TOKENS:
            if token not in activity:
                errors.append(
                    f"{MAIN_ACTIVITY_REL}: missing {label} (`{token}`) — issue #699 wires "
                    "the live notification taps into the activity"
                )
    application = app_sources.get(SB_APPLICATION_KT_REL)
    if application is None:
        errors.append(
            f"{SB_APPLICATION_KT_REL} is missing — SbApplication attaches the "
            "application context for the live notification statics (issue #699)"
        )
    else:
        for token, label in LIVE_NOTIFICATION_APP_TOKENS:
            if token not in application:
                errors.append(
                    f"{SB_APPLICATION_KT_REL}: missing {label} (`{token}`) — issue #699 "
                    "attaches the context before any activity"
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


def check_launcher_icon(sources: dict[str, Any], errors: list[str]) -> None:
    """Issue 684: the Android adaptive launcher icon (API 26+).

    Without a `mipmap-anydpi-v26` `<adaptive-icon>` the launcher renders the
    legacy bitmap smaller inside a launcher-chosen shape, leaving a ring around
    the tile. The adaptive icon needs the two layers: a full-bleed #0E1116
    background (the launcher owns the mask) and the mark-only foreground.
    """
    adaptive = sources.get("adaptive_icon") or {}
    for key in ("ic_launcher", "ic_launcher_round"):
        label = f"res/mipmap-anydpi-v26/{key}.xml"
        text = adaptive.get(key)
        if text is None:
            errors.append(
                f"{label} is missing — without an <adaptive-icon> the Android 26+ launcher "
                "renders the legacy mipmap bitmap inside its own shape and rings it "
                "(issue 684, docs/brand/README.md)"
            )
            continue
        try:
            root = ET.fromstring(text)
        except ET.ParseError as error:
            errors.append(f"{label}: not well-formed XML ({error})")
            continue
        if root.tag != "adaptive-icon":
            errors.append(
                f"{label}: the root element must be <adaptive-icon> (got {root.tag!r}) — "
                "an adaptive icon is what makes the launcher mask the two 108 dp layers "
                "(issue 684)"
            )
            continue
        for layer, ref in (
            ("background", ICON_BACKGROUND_REF),
            ("foreground", ICON_FOREGROUND_REF),
        ):
            element = root.find(layer)
            if element is None:
                errors.append(
                    f"{label}: missing the <{layer}> layer — an adaptive icon needs "
                    f'<{layer} android:drawable="{ref}" /> (issue 684)'
                )
                continue
            drawable = element.get(A + "drawable")
            if drawable != ref:
                errors.append(
                    f'{label}: <{layer} android:drawable> must be "{ref}" '
                    f"(got {drawable!r}) — the layer must reference the committed vector "
                    "drawable (issue 684)"
                )

    background_label = "res/drawable/ic_launcher_background.xml"
    background = adaptive.get("background")
    if background is None:
        errors.append(
            f"{background_label} is missing — the adaptive background layer must be the "
            f'full-bleed #0E1116 rect ("{ICON_BACKGROUND_PATH}") on the 108 x 108 dp '
            "viewport (issue 684)"
        )
    else:
        try:
            root = ET.fromstring(background)
        except ET.ParseError as error:
            errors.append(f"{background_label}: not well-formed XML ({error})")
        else:
            if root.tag != "vector":
                errors.append(
                    f"{background_label}: the root element must be <vector> (got {root.tag!r})"
                )
            else:
                viewport = (root.get(A + "viewportWidth"), root.get(A + "viewportHeight"))
                if viewport != (ICON_LAYER_VIEWPORT, ICON_LAYER_VIEWPORT):
                    errors.append(
                        f"{background_label}: the viewport must be "
                        f"{ICON_LAYER_VIEWPORT} x {ICON_LAYER_VIEWPORT} dp (got "
                        f"{viewport[0]!r} x {viewport[1]!r}) — the adaptive layers are "
                        "108 x 108 dp (issue 684)"
                    )
                expected_path = "".join(ICON_BACKGROUND_PATH.split()).upper()
                full_bleed = any(
                    (path.get(A + "fillColor") or "").upper() == "#0E1116"
                    and "".join((path.get(A + "pathData") or "").split()).upper() == expected_path
                    for path in root.findall("path")
                )
                if not full_bleed:
                    errors.append(
                        f"{background_label}: the background layer must be the full-bleed "
                        f'#0E1116 rect ("{ICON_BACKGROUND_PATH}") with no mask of its own — '
                        "the launcher clips the layer to the device's icon shape, so a "
                        "circle or rounded tile inside the layer leaves a ring (issue 684)"
                    )

    foreground_label = "res/drawable-v24/ic_launcher_foreground.xml"
    foreground = adaptive.get("foreground")
    if foreground is None:
        errors.append(
            f"{foreground_label} is missing — the mipmap-anydpi-v26 adaptive icons "
            f'reference "{ICON_FOREGROUND_REF}" (issue 684)'
        )
    else:
        try:
            root = ET.fromstring(foreground)
        except ET.ParseError as error:
            errors.append(f"{foreground_label}: not well-formed XML ({error})")
        else:
            if root.tag != "vector":
                errors.append(
                    f"{foreground_label}: the root element must be <vector> (got {root.tag!r})"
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
    check_launcher_icon(sources, errors)
    check_proguard(sources["proguard"], errors)
    check_no_location_api(sources["app_sources"], errors)
    check_ble_wiring(sources["app_sources"], errors)
    check_secret_store_wiring(sources["app_sources"], errors)
    check_ride_recording_wiring(sources["app_sources"], errors)
    check_live_notification_wiring(sources["app_sources"], errors)
    check_screen_awake_wiring(sources["app_sources"], errors)
    check_radio_signal_wiring(sources["app_sources"], errors)
    check_cluster_discovery_wiring(sources["app_sources"], errors)
    check_safe_area_wiring(sources["app_sources"], errors)
    check_page_size_gate(sources, errors)
    return errors
