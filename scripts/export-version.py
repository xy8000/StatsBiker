#!/usr/bin/env python3
"""Export the one version source to ui/src/version.generated.ts.

The app version lives in exactly one place: ``[workspace.package] version`` in
the root Cargo.toml:

  - every crate inherits it with ``version.workspace = true``, so
    ``env!("CARGO_PKG_VERSION")`` (the Tauri ``package_info.version``, the
    ``--version`` flag) reports it;
  - apps/laptop/src-tauri/tauri.conf.json carries no ``version`` of its own —
    Tauri falls back to the Cargo.toml version (tauri-utils Config::version:
    "If removed the version number from Cargo.toml is used");
  - this script exports it to the web UI, so the shell footer shows the same
    number the release tag names.

    python3 scripts/export-version.py            # write ui/src/version.generated.ts
    python3 scripts/export-version.py --check    # fail if the committed file is stale
    python3 scripts/export-version.py --out PATH
    python3 scripts/export-version.py --self-test

Version format: strict MAJOR.MINOR.PATCH with no pre-release or build suffix
(the operator's rule: 0.0.X, patch increments automatically). An invalid
version in Cargo.toml is a hard error, never a best-effort guess.
"""
from __future__ import annotations

import argparse
import re
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO_TOML = ROOT / "Cargo.toml"
OUT_FILE = ROOT / "ui" / "src" / "version.generated.ts"

# Strict MAJOR.MINOR.PATCH: no leading zeros, no pre-release, no build metadata.
VERSION_RE = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")


def read_version(cargo_toml: Path) -> str:
    """Return [workspace.package] version from the root Cargo.toml."""
    data = tomllib.loads(cargo_toml.read_text(encoding="utf-8"))
    package = (data.get("workspace") or {}).get("package") or {}
    version = package.get("version")
    if not isinstance(version, str):
        raise ValueError(f"{cargo_toml} has no [workspace.package] version")
    if not VERSION_RE.match(version):
        raise ValueError(
            f"{cargo_toml} [workspace.package] version {version!r} is not MAJOR.MINOR.PATCH"
        )
    return version


def render(version: str) -> str:
    return "\n".join(
        [
            "// Generated file - do not edit by hand.",
            "// Source: Cargo.toml [workspace.package] version (the one version source).",
            "// Regenerate: python3 scripts/export-version.py",
            "//",
            "// The shell footer renders this string. The release tag v<version>",
            '// names the same number and the Tauri package_info.version is',
            '// env!("CARGO_PKG_VERSION") from the same manifest.',
            f'export const APP_VERSION = "{version}";',
            "",
        ]
    )


def self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        manifest = Path(tmp) / "Cargo.toml"
        manifest.write_text(
            '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\n'
            'version = "0.0.7"\nedition = "2024"\n',
            encoding="utf-8",
        )
        assert read_version(manifest) == "0.0.7"
        assert 'export const APP_VERSION = "0.0.7";' in render("0.0.7")
        # A slice of the table must not be read as the table itself.
        manifest.write_text(
            '[workspace]\nmembers = []\n\n[workspace.package]\n'
            'edition = "2024"\n\n[workspace.dependencies]\nserde = { version = "1" }\n',
            encoding="utf-8",
        )
        try:
            read_version(manifest)
        except ValueError:
            pass
        else:
            raise AssertionError("a missing [workspace.package] version was accepted")
        for bad in ("0.0", "0.0.01", "v0.0.1", "0.0.1-rc1", "0.0.1+build"):
            manifest.write_text(
                f'[workspace.package]\nversion = "{bad}"\n', encoding="utf-8"
            )
            try:
                read_version(manifest)
            except ValueError:
                continue
            raise AssertionError(f"an invalid version was accepted: {bad!r}")
    print("export-version: self-test PASS")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--cargo-toml", default=str(CARGO_TOML), help="root Cargo.toml path")
    ap.add_argument("--out", default=str(OUT_FILE), help="output TypeScript path")
    ap.add_argument("--check", action="store_true", help="do not write; fail on difference")
    ap.add_argument("--self-test", action="store_true", help="run the built-in checks and exit")
    args = ap.parse_args(argv)

    if args.self_test:
        return self_test()

    manifest = Path(args.cargo_toml)
    if not manifest.is_file():
        print(f"missing {manifest}", file=sys.stderr)
        return 2
    try:
        version = read_version(manifest)
    except ValueError as error:
        print(f"::error::{error}" if _on_github_actions() else str(error), file=sys.stderr)
        return 1
    rendered = render(version)
    out_path = Path(args.out)

    if args.check:
        if not out_path.is_file():
            print(
                f"STALE {out_path}: missing; run python3 scripts/export-version.py",
                file=sys.stderr,
            )
            return 1
        if out_path.read_text(encoding="utf-8") != rendered:
            print(
                f"STALE {out_path}: does not match Cargo.toml version {version}; "
                "run python3 scripts/export-version.py",
                file=sys.stderr,
            )
            return 1
        print(f"OK {_label(out_path)} matches Cargo.toml version {version}")
        return 0

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(rendered, encoding="utf-8")
    print(f"wrote {_label(out_path)} (APP_VERSION {version})")
    return 0


def _on_github_actions() -> bool:
    import os

    return os.environ.get("GITHUB_ACTIONS") == "true"


def _label(path: Path) -> str:
    return str(path.relative_to(ROOT)) if path.is_relative_to(ROOT) else str(path)


if __name__ == "__main__":
    sys.exit(main())
