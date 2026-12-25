#!/usr/bin/env python3
"""Android build gate for the phone shell (PLT-01, BE-91, D-APK-4, D-APK-5, Q55 = c).

The container has no Android SDK/NDK/JDK and cannot build an APK; this gate
reads the phone configuration, the workflows and the git tree as text and
fails when:

  1. `apps/phone/src-tauri/tauri.conf.json` no longer points `frontendDist`
     at `ui/dist`, or `devUrl` / `beforeDevCommand` / `beforeBuildCommand`
     drift from the `ui/` dev server and build;
  2. the phone config loses the Q55 = c identifier `de.xy8000.statsbiker`
     (`StatsBiker`), `app.withGlobalTauri: true`, `bundle.active: false`,
     `bundle.android.minSdkVersion: 24`, `build.features: ["shell"]` or gains
     a `version` of its own (D-APK-5: the one version source is Cargo.toml);
  3. the `android (apk, aarch64)` job of `platforms.yml` drops a required
     step: JDK 17 (Temurin), the Android SDK command-line tools + sdkmanager
     with `platform-tools`, the `platforms;android-...` and `build-tools;...`
     packages, NDK r27d with `NDK_HOME`, the `aarch64-linux-android` Rust
     target, node 24 + `ui/dist`, `cargo install --locked tauri-cli --version
     '^2'`, the guarded `tauri android init --ci`, `scripts/android-version.py
     --write .../gen/android/app/tauri.properties` before the build,
     `tauri android build --apk --target aarch64 --features shell,sim --ci`,
     the `aapt2 dump badging` assertions (package name, versionName,
     versionCode, minSdkVersion 24 = aapt's `sdkVersion`) and the artifact
     uploads (the APK named `statsbiker-<v>-android-arm64-v8a.apk`, and the
     generated project as `android-generated-project` only when init ran);
     the job references no signing secret yet (D-APK-4: the APK is unsigned;
     BE-97 adds the operator's keystore);
  4. the phone drops out of the `shell` matrix of `architecture.yml` or the
     `android (check)` job of `platforms.yml`, or the `design` job of
     `ci.yml` stops running `scripts/android-version.py --self-test` and
     `scripts/check-android-build.py` (+ `--self-test`);
  5. `gen/android` exists in the tree but is not tracked, or tracked files
     under it include build outputs (`build/`, `.gradle/`, `jniLibs`,
     `local.properties`, `tauri.properties`, generated Gradle scripts);
  6. the root `.gitignore` ignores `gen/android` (requirements §15: the
     generated project is source, only its build outputs are ignored);
  7. a signing key material file is tracked anywhere: `*.jks`, `*.keystore`,
     `keystore.properties`, `*.idsig` (plan §2.3 item 12 — no secret anywhere).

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
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
SRC_TAURI_REL = "apps/phone/src-tauri"
CONF = ROOT / SRC_TAURI_REL / "tauri.conf.json"
GEN_REL = f"{SRC_TAURI_REL}/gen/android"
PLATFORMS = ROOT / ".github" / "workflows" / "platforms.yml"
ARCH = ROOT / ".github" / "workflows" / "architecture.yml"
CI = ROOT / ".github" / "workflows" / "ci.yml"
GITIGNORE = ROOT / ".gitignore"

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
            "(Tauri v2 minSdk; the aapt2 assertion expects sdkVersion 24)"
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
        ("if [ -d gen/android ]", "the init guard (only when gen/android is absent)"),
        ("cargo tauri android init --ci", "tauri android init --ci"),
        (
            "python3 scripts/android-version.py --write "
            "apps/phone/src-tauri/gen/android/app/tauri.properties",
            "scripts/android-version.py --write of gen/android/app/tauri.properties (D-APK-5)",
        ),
        (
            "cargo tauri android build --apk --target aarch64 --features shell,sim --ci",
            "the one-ABI sim APK build (D-APK-4)",
        ),
        ("dump badging", "aapt2 dump badging"),
        ("aapt2", "aapt2"),
        ("package: name='de.xy8000.statsbiker'", "the aapt2 package name assertion (Q55 = c)"),
        ("versionCode='${VERSION_CODE}'", "the aapt2 versionCode assertion (derived)"),
        ("versionName='${VERSION_NAME}'", "the aapt2 versionName assertion (Cargo.toml)"),
        ("sdkVersion:'24'", "the aapt2 minSdkVersion 24 assertion"),
        ("actions/upload-artifact@v4", "artifact upload"),
        (
            "statsbiker-${VERSION_NAME}-android-arm64-v8a.apk",
            "the APK asset name carrying the ABI and the version (D-APK-4)",
        ),
        ("name: android-generated-project", "the android-generated-project artifact (BE-92)"),
        ("TAURI_ANDROID_INIT_RAN", "the run-condition that init ran"),
    ]
    for token, label in required:
        if token not in job:
            errors.append(f"platforms.yml: {APK_JOB} lost {label} (`{token}`)")

    if not re.search(r"(?m)^\s+java-version:\s*['\"]?17['\"]?\s*$", job):
        errors.append(f"platforms.yml: {APK_JOB} must set up JDK 17 (`java-version: '17'`)")
    if not re.search(r"compileSdk", job):
        errors.append(
            f"platforms.yml: {APK_JOB} must derive compileSdk (from build.gradle.kts when "
            "committed, the tauri-cli pair before BE-92)"
        )

    # The generated project is uploaded only when init ran in this job.
    upload_gen = job.find("name: android-generated-project")
    if upload_gen != -1:
        before = job[:upload_gen]
        if "if: env.TAURI_ANDROID_INIT_RAN == '1'" not in before:
            errors.append(
                f"platforms.yml: {APK_JOB} must upload android-generated-project only when "
                "init ran (`if: env.TAURI_ANDROID_INIT_RAN == '1'`)"
            )

    # Order: init -> tauri.properties -> build -> aapt2 assertions.
    policy = [
        ("cargo tauri android init --ci", "tauri android init"),
        ("scripts/android-version.py --write", "android-version.py --write"),
        ("cargo tauri android build --apk", "tauri android build --apk"),
        ("dump badging", "aapt2 dump badging"),
    ]
    positions = [(label, job.find(token)) for token, label in policy]
    found = [(label, pos) for label, pos in positions if pos != -1]
    for (label_a, pos_a), (label_b, pos_b) in zip(found, found[1:]):
        if pos_a > pos_b:
            errors.append(
                f"platforms.yml: {APK_JOB} must run {label_a} before {label_b}"
            )

    # D-APK-4: the APK is unsigned in BE-91; no signing secret in this job yet.
    if "secrets." in job:
        errors.append(
            f"platforms.yml: {APK_JOB} must not reference a signing secret yet (D-APK-4: "
            "the BE-91 APK is unsigned; BE-97 adds the operator's keystore)"
        )
    if "ANDROID_KEY" in job:
        errors.append(
            f"platforms.yml: {APK_JOB} must not reference ANDROID_KEY_* yet "
            "(D-APK-4 unsigned APK; signing is BE-97)"
        )


def check_other_workflows(platforms: str, arch: str, ci: str, errors: list[str]) -> None:
    check_job = job_block(platforms, "android")
    if check_job is None:
        errors.append("platforms.yml: android (check) job not found")
    else:
        for features in ("shell", "shell,sim"):
            needle = (
                f"cargo check -p sb-shell-phone --features {features} "
                "--target aarch64-linux-android --locked"
            )
            if needle not in check_job:
                errors.append(
                    f"platforms.yml: android (check) lost `{needle}` (BE-90's phone cross-check)"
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
        ):
            if command not in design:
                errors.append(f"ci.yml: design job lost `{command}` (BE-91 gates)")


def check_gen_android(
    tracked: list[str], exists: bool, errors: list[str]
) -> None:
    if exists and not tracked:
        errors.append(
            "apps/phone/src-tauri/gen/android exists but nothing under it is tracked — "
            "requirements §15: the generated gen/ project is source (BE-92 commits it)"
        )
    if not tracked:
        return
    required = [
        f"{GEN_REL}/app/src/main/AndroidManifest.xml",
        f"{GEN_REL}/app/build.gradle.kts",
    ]
    for path in required:
        if path not in tracked:
            errors.append(f"gen/android is tracked but {path} is missing")
    for path in tracked:
        rel = path[len(GEN_REL) + 1 :] if path.startswith(GEN_REL + "/") else path
        name = rel.rsplit("/", 1)[-1]
        forbidden = (
            "/build/" in f"/{rel}/"
            or "/.gradle/" in f"/{rel}/"
            or "/.cxx/" in f"/{rel}/"
            or "/.tauri/" in f"/{rel}/"
            or "/jniLibs/" in f"/{rel}/"
            or name in ("local.properties", "tauri.properties", "keystore.properties",
                        "key.properties", "tauri.build.gradle.kts", "tauri.settings.gradle")
            or name.endswith(".so")
            or rel.endswith("app/src/main/assets/tauri.conf.json")
        )
        if forbidden:
            errors.append(
                f"gen/android tracked file is a build output (must stay ignored): {path}"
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
    for key, label in (
        ("gen_android", "apps/phone/src-tauri/gen/android"),
        ("gen_source", f"{GEN_REL}/app/src/main/AndroidManifest.xml"),
    ):
        if ignore.get(key):
            errors.append(
                f".gitignore: {label} is ignored — requirements §15: gen/android is source "
                "(only build outputs are ignored)"
            )
    if not ignore.get("gen_build"):
        errors.append(
            ".gitignore: build outputs under gen/android (app/build/…) are not ignored"
        )


def check_tracked_secrets(secret_files: list[str], errors: list[str]) -> None:
    if secret_files:
        shown = ", ".join(secret_files[:5])
        errors.append(
            "a signing key material file is tracked in git (plan §2.3 item 12 — no secret "
            f"anywhere; the keystore lives only in GitHub Secrets): {shown}"
        )


def check_all(sources: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    check_config(sources["conf"], errors)
    check_apk_job(sources["platforms"], errors)
    check_other_workflows(sources["platforms"], sources["arch"], sources["ci"], errors)
    check_gen_android(sources["tracked_android"], sources["gen_android_exists"], errors)
    check_gitignore(sources["gitignore"], sources["git_ignore"], errors)
    check_tracked_secrets(sources["tracked_secret_files"], errors)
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
      - name: Init only when absent
        env:
          NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}
        run: |
          if [ -d gen/android ]; then
            echo skip
          else
            cargo tauri android init --ci
            echo "TAURI_ANDROID_INIT_RAN=1" >> "$GITHUB_ENV"
          fi
      - run: python3 scripts/android-version.py --write apps/phone/src-tauri/gen/android/app/tauri.properties
      - name: Build APK
        env:
          NDK_HOME: ${{ steps.ndk.outputs.ndk-path }}
        run: cargo tauri android build --apk --target aarch64 --features shell,sim --ci
      - name: Assert
        run: |
          aapt2 dump badging "$APK" | tee "$BADGING"
          grep -q "^package: name='de.xy8000.statsbiker' versionCode='${VERSION_CODE}' versionName='${VERSION_NAME}'" "$BADGING"
          grep -q "^sdkVersion:'24'$" "$BADGING"
      - uses: actions/upload-artifact@v4
        with:
          name: statsbiker-${{ env.VERSION_NAME }}-android-arm64-v8a
          path: statsbiker-${VERSION_NAME}-android-arm64-v8a.apk
      - if: env.TAURI_ANDROID_INIT_RAN == '1'
        uses: actions/upload-artifact@v4
        with:
          name: android-generated-project
          path: android-generated-project
"""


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
            "bundle": {"active": False, "android": {"minSdkVersion": MIN_SDK}},
        },
        "platforms": (
            "jobs:\n"
            "  android:\n"
            "    name: android (check, aarch64-linux-android)\n"
            "    steps:\n"
            "      - run: cargo check -p sb-shell-phone --features shell --target aarch64-linux-android --locked\n"
            "      - run: cargo check -p sb-shell-phone --features shell,sim --target aarch64-linux-android --locked\n"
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
        ),
        "gitignore": "node_modules/\ndist/\nbuild/\ntarget/\n",
        "tracked_android": [],
        "gen_android_exists": False,
        "tracked_secret_files": [],
        "git_ignore": {"gen_android": False, "gen_source": False, "gen_build": True},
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
    plant("init without the absent guard", lambda s: s.__setitem__("platforms", s["platforms"].replace("if [ -d gen/android ]; then", "if false; then")), "init guard")
    plant("no android-version write", lambda s: s.__setitem__("platforms", s["platforms"].replace("scripts/android-version.py --write", "scripts/other.py")), "android-version.py --write")
    plant("sim feature lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("--features shell,sim", "--features shell")), "one-ABI sim APK build")
    plant("no aapt2 badging", lambda s: s.__setitem__("platforms", s["platforms"].replace("dump badging", "dump xmltree")), "dump badging")
    plant("identifier assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("package: name='de.xy8000.statsbiker'", "package: name='de.lpeters3.statsbiker'")), "package name assertion")
    plant("versionCode assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("versionCode='${VERSION_CODE}'", "versionCode='1'")), "versionCode assertion")
    plant("versionName assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("versionName='${VERSION_NAME}'", "versionName='1.0'")), "versionName assertion")
    plant("minSdk assertion lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("sdkVersion:'24'", "sdkVersion:'21'")), "minSdkVersion 24 assertion")
    plant("apk upload lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("statsbiker-${VERSION_NAME}-android-arm64-v8a.apk", "app.apk")), "APK asset name")
    plant("generated-project upload lost", lambda s: s.__setitem__("platforms", s["platforms"].replace("name: android-generated-project", "name: generated")), "android-generated-project")
    plant("generated upload without init guard", lambda s: s.__setitem__("platforms", s["platforms"].replace("      - if: env.TAURI_ANDROID_INIT_RAN == '1'\n        uses: actions/upload-artifact@v4", "      - uses: actions/upload-artifact@v4")), "only when init ran")
    plant("signing secret referenced", lambda s: s.__setitem__("platforms", s["platforms"].replace("run: cargo install --locked tauri-cli --version '^2'", "run: echo ${{ secrets.ANDROID_KEY_BASE64 }}")), "must not reference a signing secret")
    plant("signing alias referenced", lambda s: s.__setitem__("platforms", s["platforms"].replace("run: cargo install --locked tauri-cli --version '^2'", "run: echo $ANDROID_KEY_ALIAS")), "ANDROID_KEY")
    plant("init after build", lambda s: s.__setitem__(
        "platforms",
        s["platforms"].replace("cargo tauri android init --ci", "XXX").replace(
            "cargo tauri android build --apk --target aarch64 --features shell,sim --ci",
            "cargo tauri android init --ci\n      - run: cargo tauri android build --apk --target aarch64 --features shell,sim --ci",
        ),
    ), "must run tauri android init")

    # 4: other workflows
    plant("android (check) loses the phone check", lambda s: s.__setitem__("platforms", s["platforms"].replace("cargo check -p sb-shell-phone --features shell --target aarch64-linux-android --locked", "cargo check --workspace --target aarch64-linux-android --locked")), "android (check) lost")
    plant("shell matrix loses the phone", lambda s: s.__setitem__("arch", s["arch"].replace("sb-shell-phone", "sb-shell-other")), "shell matrix lost sb-shell-phone")
    plant("design job loses the gates", lambda s: s.__setitem__("ci", s["ci"].replace("python3 scripts/android-version.py --self-test\n", "")), "android-version.py --self-test")

    # 5: gen/android tracked state
    plant("gen/android exists but untracked", lambda s: s.__setitem__("gen_android_exists", True), "nothing under it is tracked")
    plant("gen/android tracked manifest missing", lambda s: s.__setitem__("tracked_android", [f"{GEN_REL}/app/build.gradle.kts"]), "AndroidManifest.xml is missing")
    plant("gen/android tracks tauri.properties", lambda s: s.__setitem__("tracked_android", [
        f"{GEN_REL}/app/src/main/AndroidManifest.xml",
        f"{GEN_REL}/app/build.gradle.kts",
        f"{GEN_REL}/app/tauri.properties",
    ]), "build output")
    plant("gen/android tracks app/build output", lambda s: s.__setitem__("tracked_android", [
        f"{GEN_REL}/app/src/main/AndroidManifest.xml",
        f"{GEN_REL}/app/build.gradle.kts",
        f"{GEN_REL}/app/build/outputs/apk/universal/release/app-universal-release.apk",
    ]), "build output")
    plant("gen/android tracks local.properties", lambda s: s.__setitem__("tracked_android", [
        f"{GEN_REL}/app/src/main/AndroidManifest.xml",
        f"{GEN_REL}/app/build.gradle.kts",
        f"{GEN_REL}/local.properties",
    ]), "build output")

    # 6: .gitignore
    plant("gen/android ignored", lambda s: s["git_ignore"].__setitem__("gen_android", True), "is ignored")
    plant("gen build outputs not ignored", lambda s: s["git_ignore"].__setitem__("gen_build", False), "build outputs under gen/android")
    plant("build/ not ignored", lambda s: s.__setitem__("gitignore", "dist/\n"), "build/ is not ignored")

    # 7: tracked secrets
    for secret in ("upload.jks", "release.keystore", "keystore.properties", "app.apk.idsig"):
        plant(f"tracked {secret}", lambda s, name=secret: s.__setitem__("tracked_secret_files", [f"apps/phone/{name}"]), "signing key material")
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

    for path in (CONF, PLATFORMS, ARCH, CI, GITIGNORE):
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

    errors = check_all(
        {
            "conf": conf,
            "platforms": PLATFORMS.read_text(encoding="utf-8"),
            "arch": ARCH.read_text(encoding="utf-8"),
            "ci": CI.read_text(encoding="utf-8"),
            "gitignore": GITIGNORE.read_text(encoding="utf-8"),
            "tracked_android": tracked_android,
            "gen_android_exists": (ROOT / GEN_REL).is_dir(),
            "tracked_secret_files": tracked_secret_files,
            "git_ignore": {
                "gen_android": _git_ignored(GEN_REL),
                "gen_source": _git_ignored(f"{GEN_REL}/app/src/main/AndroidManifest.xml"),
                "gen_build": _git_ignored(
                    f"{GEN_REL}/app/build/outputs/apk/universal/release/app-universal-release.apk"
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
        "minSdk 24, frontendDist -> ui/dist), the android (apk, aarch64) job steps and "
        "aapt2 assertions, android (check) + shell matrix, gen/android tracked state and "
        "no tracked keystore agree"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
