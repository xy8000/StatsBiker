#!/usr/bin/env python3
"""Linux desktop build gate for the laptop shell (PLT-02, BE-28).

The shell needs webkit2gtk to compile the window, so the workspace test job
cannot see whether the Tauri CLI configuration, the built UI bundle and the CI
`shell` job still agree with each other. This gate reads the configuration,
the Vite config, the workflows and the docs as text and fails when:

  1. `apps/laptop/src-tauri/tauri.conf.json` no longer points `frontendDist`
     at `ui/dist`, or `devUrl` / the `beforeDevCommand` / the
     `beforeBuildCommand` no longer match the `ui/` dev server and build;
  2. the Tauri CLI feature list stops building the window (`shell`) or starts
     forcing one trainer adapter, or the operator-fixed `bundle.active: false`
     / app identifier change;
  3. `ui/vite.config.ts` stops fixing the dev port (`strictPort`) the
     `devUrl` names, or `ui/package.json` loses the scripts the hooks call;
  4. the `shell` job of `architecture.yml` drops the webkit2gtk/gtk packages,
     the `ui/` build or the `--features shell` check, or the `ui` / `browser`
     jobs of `ci.yml` stop building the same `ui/dist`;
  5. `ui/dist` becomes tracked in git, or the README stops documenting the
     Tauri CLI build, the `sim` dev loop, the one bundle path and the manual
     cold-start check (`01 Home`).
  6. the plain-cargo build in `release.yml` drops the `custom-protocol`
     feature. Tauri treats a build without it as *dev* (`tauri::is_dev()` =
     `!cfg!(feature = "custom-protocol")`): the binary loads `build.devUrl`
     (http://localhost:5173) instead of the embedded `ui/dist` and opens a
     white window (v0.1.0). `cargo tauri build` enables it itself; the
     plain-cargo release path does not.
  7. `app.withGlobalTauri` is no longer `true`. The UI's only Tauri transport
     (`ui/src/ipc.ts`) reads `window.__TAURI__`, and Tauri v2 injects that
     global only when `app.withGlobalTauri` is true (default false). Without
     it the app starts into the error state "Could not reach the app shell"
     (v0.1.2, issue #157).

    python3 scripts/check-desktop-build.py
    python3 scripts/check-desktop-build.py --self-test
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
SRC_TAURI_REL = "apps/laptop/src-tauri"
CONF = ROOT / SRC_TAURI_REL / "tauri.conf.json"
VITE = ROOT / "ui" / "vite.config.ts"
UI_PKG = ROOT / "ui" / "package.json"
ARCH = ROOT / ".github" / "workflows" / "architecture.yml"
CI = ROOT / ".github" / "workflows" / "ci.yml"
RELEASE = ROOT / ".github" / "workflows" / "release.yml"
README = ROOT / "README.md"
UI_README = ROOT / "ui" / "README.md"
GITIGNORE = ROOT / ".gitignore"

APP_IDENTIFIER = "de.lpeters3.statsbiker"
FRONTEND_DIST = "../../../ui/dist"
DEV_URL = "http://localhost:5173"
DEV_PORT = "5173"
CUSTOM_PROTOCOL = "custom-protocol"
UI_DIR_REL = "../../../ui"


def job_block(workflow: str, job: str) -> str | None:
    """Return the indented body of one top-level job in a GitHub workflow."""
    match = re.search(rf"(?m)^  {re.escape(job)}:\s*$", workflow)
    if match is None:
        return None
    rest = workflow[match.end() :]
    nxt = re.search(r"(?m)^  [A-Za-z0-9_-]+:\s*$", rest)
    return rest[: nxt.start()] if nxt else rest


def js_block(text: str, key: str) -> str | None:
    """Return the brace-balanced body of a `key: { ... }` object literal."""
    match = re.search(rf"\b{re.escape(key)}\s*:\s*\{{", text)
    if match is None:
        return None
    depth = 0
    for index in range(match.end() - 1, len(text)):
        char = text[index]
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[match.end() : index]
    return None


def resolve_from_src_tauri(rel: str) -> str:
    """Resolve a path relative to `apps/laptop/src-tauri` against the repo root."""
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
            "to ui/dist from apps/laptop/src-tauri"
        )

    if build.get("devUrl") != DEV_URL:
        errors.append(f"tauri.conf.json: build.devUrl must be {DEV_URL!r}, got {build.get('devUrl')!r}")

    dev_script, dev_cwd = hook(build.get("beforeDevCommand"), "beforeDevCommand", errors)
    if "npm run dev" not in dev_script:
        errors.append("tauri.conf.json: build.beforeDevCommand must run `npm run dev`")
    if dev_cwd is None or resolve_from_src_tauri(dev_cwd) != "ui":
        errors.append(
            f"tauri.conf.json: build.beforeDevCommand.cwd must resolve to ui from "
            f"apps/laptop/src-tauri, got {dev_cwd!r}"
        )

    build_script, build_cwd = hook(build.get("beforeBuildCommand"), "beforeBuildCommand", errors)
    if "npm ci" not in build_script or "npm run build" not in build_script:
        errors.append(
            "tauri.conf.json: build.beforeBuildCommand must run `npm ci && npm run build`"
        )
    if build_cwd is None or resolve_from_src_tauri(build_cwd) != "ui":
        errors.append(
            f"tauri.conf.json: build.beforeBuildCommand.cwd must resolve to ui from "
            f"apps/laptop/src-tauri, got {build_cwd!r}"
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
            "(the operator-fixed app identifier)"
        )

    app = conf.get("app")
    if not isinstance(app, dict) or app.get("withGlobalTauri") is not True:
        errors.append(
            "tauri.conf.json: app.withGlobalTauri must be true — ui/src/ipc.ts reads "
            "window.__TAURI__, which Tauri v2 only injects with withGlobalTauri (default "
            "false); without it the app starts into the \"Could not reach the app shell\" "
            "error state (issue #157)"
        )

    bundle = conf.get("bundle")
    if not isinstance(bundle, dict) or bundle.get("active") is not False:
        errors.append(
            "tauri.conf.json: bundle.active must stay false — the runnable binary is the "
            "artifact, packages are the operator's later decision"
        )


def check_ui_toolchain(
    vite: str, ui_pkg: dict[str, Any], errors: list[str]
) -> None:
    server = js_block(vite, "server")
    if server is None:
        errors.append("ui/vite.config.ts: missing server block")
    else:
        if not re.search(rf"\bport\s*:\s*{DEV_PORT}\b", server):
            errors.append(f"ui/vite.config.ts: server.port must be {DEV_PORT} (the shell's devUrl)")
        if not re.search(r"\bstrictPort\s*:\s*true\b", server):
            errors.append(
                "ui/vite.config.ts: server.strictPort must be true so a busy port fails "
                "instead of silently moving away from devUrl"
            )

    build = js_block(vite, "build")
    if build is None or not re.search(r"""\boutDir\s*:\s*["']dist["']""", build):
        errors.append('ui/vite.config.ts: build.outDir must be "dist" (the one ui/dist bundle)')
    if not re.search(r"""\bbase\s*:\s*["']\./["']""", vite):
        errors.append('ui/vite.config.ts: base must be "./" so the shell loads dist from its own scheme')

    scripts = ui_pkg.get("scripts")
    if not isinstance(scripts, dict):
        errors.append("ui/package.json: missing scripts")
        return
    if "vite" not in str(scripts.get("dev", "")):
        errors.append("ui/package.json: scripts.dev must start the Vite dev server")
    build_cmd = str(scripts.get("build", ""))
    if "vite build" not in build_cmd or "tsc --noEmit" not in build_cmd:
        errors.append("ui/package.json: scripts.build must type-check and run vite build")


def check_workflows(arch: str, ci: str, errors: list[str]) -> None:
    shell = job_block(arch, "shell")
    if shell is None:
        errors.append("architecture.yml: shell job not found")
    else:
        for package in ("libwebkit2gtk-4.1-dev", "libgtk-3-dev"):
            if package not in shell:
                errors.append(f"architecture.yml: shell job does not install {package}")
        if "working-directory: ui" not in shell or "npm ci" not in shell or "npm run build" not in shell:
            errors.append("architecture.yml: shell job must run `npm ci && npm run build` in ui/")
        if "test -s ui/dist/index.html" not in shell:
            errors.append(
                "architecture.yml: shell job does not check the built ui/dist/index.html "
                "before compiling the shell against it"
            )
        if not re.search(r"(?m)cargo check -p .*--features shell\s*$", shell):
            errors.append("architecture.yml: shell job must run `cargo check -p … --features shell`")
        for features in ("shell,sim", "shell,ble"):
            if f"--features {features}" not in shell:
                errors.append(f"architecture.yml: shell matrix lost `--features {features}`")

    ui_job = job_block(ci, "ui")
    if ui_job is None:
        errors.append("ci.yml: ui job not found")
    else:
        if "working-directory: ui" not in ui_job:
            errors.append("ci.yml: ui job must run in ui/")
        for command in ("npm ci", "npm run check", "npm test", "npm run build"):
            if command not in ui_job:
                errors.append(f"ci.yml: ui job lost `{command}` (the one ui/dist bundle)")

    browser = job_block(ci, "browser")
    if browser is None:
        errors.append("ci.yml: browser job not found")
    else:
        if "npm ci" not in browser or "npm run build" not in browser:
            errors.append(
                "ci.yml: browser job must build ui/dist itself (own runner, same commands)"
            )


def cargo_build_features(text: str) -> list[tuple[str, list[str]]]:
    """Return (line, features) for every plain `cargo build … sb-shell-laptop` line."""
    found: list[tuple[str, list[str]]] = []
    for line in text.splitlines():
        stripped = line.strip()
        if not re.search(r"\bcargo build\b", stripped) or "sb-shell-laptop" not in stripped:
            continue
        match = re.search(r"--features\s+([A-Za-z0-9_,-]+)", stripped)
        features = match.group(1).split(",") if match else []
        found.append((stripped, features))
    return found


def check_release(release: str, readme: str, errors: list[str]) -> None:
    build = job_block(release, "build")
    if build is None:
        errors.append("release.yml: build job not found")
    else:
        builds = cargo_build_features(build)
        if not builds:
            errors.append(
                "release.yml: build job has no plain `cargo build … -p sb-shell-laptop` line"
            )
        for line, features in builds:
            if "shell" not in features or "ble" not in features:
                errors.append(
                    f"release.yml: `{line}` must build the window and the BLE trainer "
                    "(`--features shell,ble,…`)"
                )
            if CUSTOM_PROTOCOL not in features:
                errors.append(
                    f"release.yml: `{line}` is missing {CUSTOM_PROTOCOL} — without it "
                    "tauri::is_dev() is true, the binary loads build.devUrl "
                    "(http://localhost:5173) instead of the embedded ui/dist and opens a "
                    "white window"
                )

    docs = cargo_build_features(readme)
    if not docs:
        errors.append(
            "README.md: the plain-cargo release build next to `cargo tauri build` is no "
            "longer documented"
        )
    for line, features in docs:
        if CUSTOM_PROTOCOL not in features:
            errors.append(
                f"README.md: `{line}` must pass {CUSTOM_PROTOCOL} — tauri::is_dev() would "
                "load devUrl instead of the embedded ui/dist"
            )


def check_docs(readme: str, ui_readme: str, errors: list[str]) -> None:
    for needle in (
        "cargo tauri build",
        "cargo tauri dev --features sim",
        "frontendDist",
        "ui/dist",
        "01 Home",
        "L01",
        "target/release/sb-shell-laptop",
        "bundle.active",
        "npm ci && npm run build",
        "custom-protocol",
        "tauri::is_dev()",
    ):
        if needle not in readme:
            errors.append(f"README.md: does not document {needle!r}")
    for needle in ("cargo tauri build", "cargo tauri dev", DEV_PORT, "strictPort", "frontendDist", "ui/dist"):
        if needle not in ui_readme:
            errors.append(f"ui/README.md: does not document {needle!r}")


def check_git(conf_gitignore: str, tracked_ui_dist: list[str], errors: list[str]) -> None:
    lines = [
        line.strip()
        for line in conf_gitignore.splitlines()
        if line.strip() and not line.strip().startswith("#")
    ]
    if "dist/" not in lines and "ui/dist/" not in lines and "ui/dist" not in lines:
        errors.append(".gitignore: dist/ is not ignored — ui/dist must never be committed")
    if tracked_ui_dist:
        errors.append(
            "ui/dist is tracked in git (" + ", ".join(tracked_ui_dist[:3]) + ")"
        )


def check_all(sources: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    check_config(sources["conf"], errors)
    check_ui_toolchain(sources["vite"], sources["ui_pkg"], errors)
    check_workflows(sources["arch"], sources["ci"], errors)
    check_release(sources["release"], sources["readme"], errors)
    check_docs(sources["readme"], sources["ui_readme"], errors)
    check_git(sources["gitignore"], sources["tracked_ui_dist"], errors)
    return errors


def valid_sources() -> dict[str, Any]:
    return {
        "conf": {
            "identifier": APP_IDENTIFIER,
            "build": {
                "frontendDist": FRONTEND_DIST,
                "devUrl": DEV_URL,
                "beforeDevCommand": {"script": "npm run dev", "cwd": UI_DIR_REL},
                "beforeBuildCommand": {"script": "npm ci && npm run build", "cwd": UI_DIR_REL},
                "features": ["shell"],
            },
            "app": {"withGlobalTauri": True},
            "bundle": {"active": False},
        },
        "vite": (
            'export default defineConfig({\n'
            '  base: "./",\n'
            '  build: {\n    outDir: "dist",\n    emptyOutDir: true\n  },\n'
            '  server: {\n    port: 5173,\n    strictPort: true\n  },\n'
            "});\n"
        ),
        "ui_pkg": {
            "scripts": {
                "dev": "vite",
                "build": "tsc --noEmit && vite build",
            }
        },
        "arch": (
            "jobs:\n"
            "  ui:\n"  # ignored by job_block for shell
            "    steps:\n      - run: npm ci\n"
            "  shell:\n"
            "    steps:\n"
            "      - run: sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev\n"
            "      - working-directory: ui\n"
            "        run: |\n          npm ci\n          npm run build\n"
            "      - run: test -s ui/dist/index.html\n"
            "      - run: cargo check -p ${{ matrix.package }} --features shell\n"
            "      - run: cargo check -p ${{ matrix.package }} --features shell,sim\n"
            "      - run: cargo check -p ${{ matrix.package }} --features shell,ble\n"
            "  sim:\n"
            "    steps: []\n"
        ),
        "ci": (
            "jobs:\n"
            "  ui:\n"
            "    defaults:\n      run:\n        working-directory: ui\n"
            "    steps:\n"
            "      - run: npm ci\n"
            "      - run: npm run check\n"
            "      - run: npm test\n"
            "      - run: npm run build\n"
            "  browser:\n"
            "    defaults:\n      run:\n        working-directory: ui\n"
            "    steps:\n"
            "      - run: npm ci\n"
            "      - run: npm run build\n"
        ),
        "release": (
            "jobs:\n"
            "  build:\n"
            "    steps:\n"
            "      - run: cargo build --release --locked -p sb-shell-laptop "
            "--features shell,ble,custom-protocol\n"
        ),
        "readme": (
            "cargo tauri build\ncargo tauri dev --features sim\nfrontendDist\nui/dist\n"
            "01 Home\nL01\ntarget/release/sb-shell-laptop\nbundle.active\nnpm ci && npm run build\n"
            "custom-protocol\ntauri::is_dev()\n"
            "cargo build --release -p sb-shell-laptop --features shell,ble,custom-protocol\n"
        ),
        "ui_readme": (
            "cargo tauri build\ncargo tauri dev\nlocalhost:5173\nstrictPort\n"
            "frontendDist\nui/dist\n"
        ),
        "gitignore": "dist/\n",
        "tracked_ui_dist": [],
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

    plant(
        "wrong frontendDist",
        lambda s: s["conf"]["build"].__setitem__("frontendDist", "../ui/dist"),
        "frontendDist",
    )
    plant(
        "wrong devUrl",
        lambda s: s["conf"]["build"].__setitem__("devUrl", "http://localhost:1420"),
        "devUrl",
    )
    plant(
        "beforeDevCommand in the wrong cwd",
        lambda s: s["conf"]["build"]["beforeDevCommand"].__setitem__("cwd", "../ui"),
        "beforeDevCommand.cwd",
    )
    plant(
        "beforeBuildCommand without npm ci",
        lambda s: s["conf"]["build"]["beforeBuildCommand"].__setitem__("script", "npm run build"),
        "beforeBuildCommand",
    )
    plant(
        "config features forcing ble",
        lambda s: s["conf"]["build"].__setitem__("features", ["shell", "ble"]),
        "build.features",
    )
    plant(
        "changed identifier",
        lambda s: s["conf"].__setitem__("identifier", "com.example.statsbiker"),
        "identifier",
    )
    plant(
        "bundle.active turned on",
        lambda s: s["conf"]["bundle"].__setitem__("active", True),
        "bundle.active",
    )
    plant(
        "withGlobalTauri removed",
        lambda s: s["conf"].__setitem__("app", {}),
        "withGlobalTauri",
    )
    plant(
        "withGlobalTauri false",
        lambda s: s["conf"]["app"].__setitem__("withGlobalTauri", False),
        "withGlobalTauri",
    )
    plant(
        "vite port no longer matches devUrl",
        lambda s: s.__setitem__("vite", s["vite"].replace("port: 5173", "port: 1420")),
        "server.port",
    )
    plant(
        "vite strictPort off",
        lambda s: s.__setitem__("vite", s["vite"].replace("strictPort: true", "strictPort: false")),
        "strictPort",
    )
    plant(
        "ui build script without vite build",
        lambda s: s["ui_pkg"]["scripts"].__setitem__("build", "tsc --noEmit"),
        "scripts.build",
    )
    plant(
        "shell job without webkit2gtk dev package",
        lambda s: s.__setitem__("arch", s["arch"].replace("libwebkit2gtk-4.1-dev ", "")),
        "libwebkit2gtk-4.1-dev",
    )
    plant(
        "shell job without building ui",
        lambda s: s.__setitem__("arch", s["arch"].replace("          npm run build\n", "", 1)),
        "shell job must run",
    )
    plant(
        "shell job without the shell feature check",
        lambda s: s.__setitem__("arch", s["arch"].replace("--features shell\n", "--features bogus\n", 1)),
        "--features shell",
    )
    plant(
        "ui job without the bundle build",
        lambda s: s.__setitem__("ci", s["ci"].replace("      - run: npm run build\n", "", 1)),
        "ui job lost",
    )
    plant(
        "tracked ui/dist file",
        lambda s: s.__setitem__("tracked_ui_dist", ["ui/dist/index.html"]),
        "ui/dist is tracked",
    )
    plant(
        "README without sim dev loop",
        lambda s: s.__setitem__("readme", s["readme"].replace("cargo tauri dev --features sim\n", "")),
        "cargo tauri dev --features sim",
    )
    plant(
        "README without the manual cold-start check",
        lambda s: s.__setitem__("readme", s["readme"].replace("01 Home\n", "")),
        "01 Home",
    )
    plant(
        "README without the laptop start surface",
        lambda s: s.__setitem__("readme", s["readme"].replace("L01\n", "")),
        "L01",
    )
    plant(
        "release build without custom-protocol",
        lambda s: s.__setitem__(
            "release", s["release"].replace("shell,ble,custom-protocol", "shell,ble")
        ),
        "missing custom-protocol",
    )
    plant(
        "README plain-cargo build without custom-protocol",
        lambda s: s.__setitem__(
            "readme", s["readme"].replace("shell,ble,custom-protocol", "shell,ble")
        ),
        "must pass custom-protocol",
    )
    plant(
        "release build without the BLE trainer",
        lambda s: s.__setitem__(
            "release", s["release"].replace("shell,ble,custom-protocol", "shell,sim")
        ),
        "BLE trainer",
    )
    return failures


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Linux desktop build gate (BE-28)")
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
                print(f"FAIL  check-desktop-build --self-test: {failure}")
            return 1
        print(
            "PASS  check-desktop-build --self-test: 23 planted faults caught, clean fixture accepted"
        )
        return 0

    for path in (CONF, VITE, UI_PKG, ARCH, CI, RELEASE, README, UI_README, GITIGNORE):
        if not path.is_file():
            print(f"FAIL  check-desktop-build: missing {path.relative_to(ROOT)}")
            return 1

    try:
        conf = json.loads(CONF.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        print(f"FAIL  check-desktop-build: tauri.conf.json is not valid JSON ({error})")
        return 1
    try:
        ui_pkg = json.loads(UI_PKG.read_text(encoding="utf-8"))
    except json.JSONDecodeError as error:
        print(f"FAIL  check-desktop-build: ui/package.json is not valid JSON ({error})")
        return 1

    tracked = [
        line
        for line in subprocess.run(
            ["git", "-C", str(ROOT), "ls-files", "--", "ui/dist"],
            check=False,
            capture_output=True,
            text=True,
        ).stdout.splitlines()
        if line.strip()
    ]
    errors = check_all(
        {
            "conf": conf,
            "vite": VITE.read_text(encoding="utf-8"),
            "ui_pkg": ui_pkg,
            "arch": ARCH.read_text(encoding="utf-8"),
            "ci": CI.read_text(encoding="utf-8"),
            "release": RELEASE.read_text(encoding="utf-8"),
            "readme": README.read_text(encoding="utf-8"),
            "ui_readme": UI_README.read_text(encoding="utf-8"),
            "gitignore": GITIGNORE.read_text(encoding="utf-8"),
            "tracked_ui_dist": tracked,
        }
    )
    if errors:
        for error in errors:
            print(f"FAIL  check-desktop-build: {error}")
        return 1
    print(
        "PASS  check-desktop-build: tauri.conf.json frontendDist -> ui/dist, devUrl 5173 with "
        "Vite strictPort, hooks + dev/build commands, app.withGlobalTauri true, "
        "bundle.active false, shell matrix and the one ui/dist bundle path agree"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
