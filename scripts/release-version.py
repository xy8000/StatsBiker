#!/usr/bin/env python3
"""The release version rule of StatsBiker (operator rule, 2026-12-16).

Versioning: the laptop app starts at 0.0.1 and counts UP patch by patch —
0.0.2, 0.0.3, … The PATCH number increments automatically on every release;
MINOR and MAJOR are never touched automatically. A minor bump is a manual
dispatch (``bump=minor`` or an explicit ``version``); a MAJOR bump is refused
unless the dispatcher passed explicit operator approval (``approve_major``).

The ONE version source is ``[workspace.package] version`` in the root
Cargo.toml. Everything else is derived from it:

  - every workspace member inherits it (``version.workspace = true``), so
    ``env!("CARGO_PKG_VERSION")`` — the Tauri ``package_info.version`` and the
    ``--version`` flag — reports it;
  - apps/laptop/src-tauri/tauri.conf.json has no ``version`` of its own;
  - Cargo.lock repeats the version of every workspace member: ``set`` rewrites
    those lines too (verified against ``cargo metadata`` in the PR);
  - ui/src/version.generated.ts is written by scripts/export-version.py.

    python3 scripts/release-version.py current
    python3 scripts/release-version.py compute --current 0.0.1 [--bump patch]
    python3 scripts/release-version.py compute --current 0.0.1 --version 0.1.0
    python3 scripts/release-version.py compute --current 0.0.1 --bump major --approve-major
    python3 scripts/release-version.py set 0.0.2 [--cargo-toml PATH] [--cargo-lock PATH]
    python3 scripts/release-version.py check --tag v0.0.2
    python3 scripts/release-version.py --self-test

``compute`` prints the next version on stdout and exits 0, or prints the
refusal on stderr and exits 1. ``set`` rewrites the manifest and the lockfile
in place. ``check`` asserts that a tag names the manifest version.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO_TOML = ROOT / "Cargo.toml"
CARGO_LOCK = ROOT / "Cargo.lock"

BUMP_KINDS = ("patch", "minor", "major")
PATCH = "patch"
MINOR = "minor"
MAJOR = "major"

# Strict MAJOR.MINOR.PATCH: no leading zeros, no pre-release, no build metadata.
VERSION_RE = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")
TAG_RE = re.compile(r"^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")


class VersionError(ValueError):
    """A refused version request — the message is shown to the operator."""


def parse_version(text: str, what: str = "version") -> tuple[int, int, int]:
    match = VERSION_RE.match(text)
    if not match:
        raise VersionError(
            f"{what} {text!r} is not a MAJOR.MINOR.PATCH version (e.g. 0.0.2)"
        )
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def fmt(version: tuple[int, int, int]) -> str:
    return f"{version[0]}.{version[1]}.{version[2]}"


def read_manifest_version(cargo_toml: Path) -> str:
    data = tomllib.loads(cargo_toml.read_text(encoding="utf-8"))
    package = (data.get("workspace") or {}).get("package") or {}
    version = package.get("version")
    if not isinstance(version, str):
        raise VersionError(f"{cargo_toml} has no [workspace.package] version")
    parse_version(version, f"{cargo_toml} [workspace.package] version")
    return version


def compute(
    current_text: str,
    bump: str | None = None,
    version: str | None = None,
    approve_major: bool = False,
) -> str:
    """Return the next version, or raise VersionError naming the refusal."""
    current = parse_version(current_text, "current version")
    bump = bump or None
    version = version or None

    if bump is not None and bump not in BUMP_KINDS:
        raise VersionError(f"unknown bump {bump!r}; expected one of {', '.join(BUMP_KINDS)}")
    if version is not None and bump not in (None, PATCH):
        raise VersionError(
            f"--version {version} and --bump {bump} contradict each other; give one"
        )
    if version is None and bump is None:
        bump = PATCH

    if version is not None:
        target = parse_version(version, "--version")
        if target <= current:
            raise VersionError(
                f"{fmt(target)} is not greater than the current version {fmt(current)}"
            )
        if target[0] != current[0] and not approve_major:
            raise VersionError(
                f"{fmt(target)} crosses a MAJOR boundary (current {fmt(current)}): "
                "a MAJOR bump needs explicit operator approval "
                "(dispatch with approve_major=true); it is never automatic"
            )
        return fmt(target)

    if bump == PATCH:
        return fmt((current[0], current[1], current[2] + 1))
    if bump == MINOR:
        # Manual only: the minor moves, the patch restarts at 0.
        return fmt((current[0], current[1] + 1, 0))
    # MAJOR: never automatic, and refused without the explicit approval flag.
    if not approve_major:
        raise VersionError(
            f"a MAJOR bump from {fmt(current)} needs explicit operator approval "
            "(dispatch with approve_major=true); it is never automatic"
        )
    return fmt((current[0] + 1, 0, 0))


def _workspace_members(cargo_toml: Path) -> list[tuple[str, Path]]:
    """(package name, member Cargo.toml) for every member using the workspace version."""
    root = cargo_toml.resolve().parent
    data = tomllib.loads(cargo_toml.read_text(encoding="utf-8"))
    patterns = (data.get("workspace") or {}).get("members") or []
    if not isinstance(patterns, list) or not patterns:
        raise VersionError(f"{cargo_toml} lists no [workspace] members")
    members: list[tuple[str, Path]] = []
    for pattern in patterns:
        for manifest in sorted(root.glob(str(pattern))):
            candidate = manifest if manifest.is_file() else manifest / "Cargo.toml"
            if not candidate.is_file():
                continue
            text = candidate.read_text(encoding="utf-8")
            if "version.workspace = true" not in text:
                continue
            name = (tomllib.loads(text).get("package") or {}).get("name")
            if not isinstance(name, str):
                raise VersionError(f"{candidate} has no [package] name")
            members.append((name, candidate))
    if not members:
        raise VersionError("no workspace member inherits [workspace.package] version")
    return members


def _rewrite_manifest(cargo_toml: Path, new: str, expected_old: str) -> None:
    lines = cargo_toml.read_text(encoding="utf-8").splitlines(keepends=True)
    in_section = False
    replaced = 0
    for index, line in enumerate(lines):
        stripped = line.strip()
        if stripped.startswith("["):
            in_section = stripped == "[workspace.package]"
            continue
        if not in_section:
            continue
        match = re.match(r'^(\s*version\s*=\s*)"([^"]+)"(\s*)$', line.rstrip("\r\n"))
        if match:
            if match.group(2) != expected_old:
                raise VersionError(
                    f"{cargo_toml}: [workspace.package] version is {match.group(2)!r}, "
                    f"expected {expected_old!r}"
                )
            ending = line[len(line.rstrip("\r\n")) :]
            lines[index] = f'{match.group(1)}"{new}"{match.group(3)}{ending}'
            replaced += 1
            break
    if replaced != 1:
        raise VersionError(f"{cargo_toml} has no version line in [workspace.package]")
    cargo_toml.write_text("".join(lines), encoding="utf-8")


def _rewrite_lock(cargo_lock: Path, new: str, expected_old: str, names: set[str]) -> int:
    """Rewrite the version line of every workspace member block in Cargo.lock."""
    lines = cargo_lock.read_text(encoding="utf-8").splitlines(keepends=True)
    current_name: str | None = None
    replaced = 0
    for index, line in enumerate(lines):
        if line.strip() == "[[package]]":
            current_name = None
            continue
        name_match = re.match(r'^name = "([^"]+)"\s*$', line)
        if name_match:
            current_name = name_match.group(1)
            continue
        version_match = re.match(r'^version = "([^"]+)"\s*$', line)
        if version_match and current_name in names:
            if version_match.group(1) != expected_old:
                raise VersionError(
                    f"{cargo_lock}: {current_name} is pinned to {version_match.group(1)!r}, "
                    f"expected {expected_old!r}"
                )
            lines[index] = f'version = "{new}"\n'
            replaced += 1
    if replaced != len(names):
        missing = len(names) - replaced
        raise VersionError(
            f"{cargo_lock}: {missing} workspace member(s) have no package entry; "
            "run cargo metadata to refresh the lockfile"
        )
    cargo_lock.write_text("".join(lines), encoding="utf-8")
    return replaced


def set_version(cargo_toml: Path, cargo_lock: Path, new_text: str) -> str:
    new = parse_version(new_text, "new version")
    old_text = read_manifest_version(cargo_toml)
    old = parse_version(old_text)
    if new <= old:
        raise VersionError(f"{fmt(new)} is not greater than the current version {old_text}")
    members = _workspace_members(cargo_toml)
    names = {name for name, _ in members}
    _rewrite_manifest(cargo_toml, fmt(new), old_text)
    rewritten = _rewrite_lock(cargo_lock, fmt(new), old_text, names)
    return f"{old_text} -> {fmt(new)} ({rewritten} workspace members in Cargo.lock)"


def check_tag(cargo_toml: Path, tag: str) -> str:
    if not TAG_RE.match(tag):
        raise VersionError(f"tag {tag!r} is not a vMAJOR.MINOR.PATCH tag (e.g. v0.0.2)")
    version = read_manifest_version(cargo_toml)
    if tag[1:] != version:
        raise VersionError(
            f"tag {tag} names {tag[1:]} but Cargo.toml [workspace.package] version "
            f"is {version} — the tag and the one version source must agree"
        )
    return version


def self_test() -> int:
    failures: list[str] = []

    def expect_ok(label: str, want: str, **kwargs: object) -> None:
        try:
            got = compute(**kwargs)  # type: ignore[arg-type]
        except VersionError as error:
            failures.append(f"{label}: refused ({error})")
            return
        if got != want:
            failures.append(f"{label}: got {got}, want {want}")

    def expect_refused(label: str, fragment: str, **kwargs: object) -> None:
        try:
            got = compute(**kwargs)  # type: ignore[arg-type]
        except VersionError as error:
            if fragment not in str(error):
                failures.append(f"{label}: refusal did not mention {fragment!r}: {error}")
            return
        failures.append(f"{label}: accepted, returned {got}")

    # patch is the default and only the patch number moves.
    expect_ok("patch default 0.0.1", "0.0.2", current_text="0.0.1")
    expect_ok("patch carries 0.0.9", "0.0.10", current_text="0.0.9", bump="patch")
    expect_ok("patch leaves minor/major", "0.2.4", current_text="0.2.3", bump="patch")
    expect_ok("patch after a minor", "0.1.1", current_text="0.1.0")
    # minor is manual, explicit.
    expect_ok("bump minor", "0.1.0", current_text="0.0.3", bump="minor")
    expect_ok("explicit minor version", "0.1.0", current_text="0.0.1", version="0.1.0")
    expect_ok("explicit version with default bump", "0.0.5", current_text="0.0.1", bump="patch", version="0.0.5")
    # major is refused without approval, granted with it.
    expect_refused("bump major unapproved", "MAJOR", current_text="0.0.1", bump="major")
    expect_ok("bump major approved", "1.0.0", current_text="0.0.1", bump="major", approve_major=True)
    expect_refused("explicit major unapproved", "MAJOR", current_text="0.0.1", version="1.0.0")
    expect_ok("explicit major approved", "1.0.0", current_text="0.0.1", version="1.0.0", approve_major=True)
    expect_refused("major from 1.x needs approval", "MAJOR", current_text="1.0.0", bump="major")
    expect_ok("patch after a major", "1.0.1", current_text="1.0.0")
    # same, lower and malformed requests are refused.
    expect_refused("same version", "not greater", current_text="0.0.2", version="0.0.2")
    expect_refused("lower version", "not greater", current_text="0.0.2", version="0.0.1")
    expect_refused("short version", "MAJOR.MINOR.PATCH", current_text="0.0.1", version="0.1")
    expect_refused("leading zero", "MAJOR.MINOR.PATCH", current_text="0.0.1", version="0.0.01")
    expect_refused("tag as version", "MAJOR.MINOR.PATCH", current_text="0.0.1", version="v0.0.2")
    expect_refused("pre-release", "MAJOR.MINOR.PATCH", current_text="0.0.1", version="0.0.2-rc.1")
    expect_refused("unknown bump", "unknown bump", current_text="0.0.1", bump="hotfix")
    expect_refused("contradicting bump", "contradict", current_text="0.0.1", bump="minor", version="0.1.0")

    # set / check on throwaway manifests.
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "crates" / "sb-a").mkdir(parents=True)
        (root / "crates" / "sb-b").mkdir(parents=True)
        manifest = root / "Cargo.toml"
        manifest.write_text(
            '[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n\n'
            '[workspace.package]\nversion = "0.0.1"\nedition = "2024"\n\n'
            '[workspace.dependencies]\nserde = { version = "1" }\n',
            encoding="utf-8",
        )
        for name in ("sb-a", "sb-b"):
            (root / "crates" / name / "Cargo.toml").write_text(
                f'[package]\nname = "{name}"\nversion.workspace = true\n', encoding="utf-8"
            )
        lock = root / "Cargo.lock"
        lock.write_text(
            'version = 4\n\n[[package]]\nname = "sb-a"\nversion = "0.0.1"\n\n'
            '[[package]]\nname = "serde"\nversion = "1.0.228"\n\n'
            '[[package]]\nname = "sb-b"\nversion = "0.0.1"\n',
            encoding="utf-8",
        )
        summary = set_version(manifest, lock, "0.0.2")
        if "0.0.1 -> 0.0.2 (2 workspace members" not in summary:
            failures.append(f"set summary: {summary}")
        if read_manifest_version(manifest) != "0.0.2":
            failures.append("set: Cargo.toml not rewritten")
        lock_text = lock.read_text(encoding="utf-8")
        if 'name = "serde"\nversion = "1.0.228"' not in lock_text:
            failures.append("set: a third-party lock entry was touched")
        if lock_text.count('version = "0.0.2"') != 2 or 'version = "0.0.1"' in lock_text:
            failures.append("set: workspace lock entries not rewritten")
        if '[workspace.dependencies]\nserde = { version = "1" }' not in manifest.read_text(encoding="utf-8"):
            failures.append("set: touched a version outside [workspace.package]")
        try:
            set_version(manifest, lock, "0.0.2")
        except VersionError:
            pass
        else:
            failures.append("set: accepted a non-increasing version")
        if check_tag(manifest, "v0.0.2") != "0.0.2":
            failures.append("check: matching tag refused")
        for bad_tag in ("0.0.2", "v0.0.3", "v0.1.0", "v0.0.2-rc1"):
            try:
                check_tag(manifest, bad_tag)
            except VersionError:
                continue
            failures.append(f"check: accepted tag {bad_tag!r}")

    if failures:
        for failure in failures:
            print(f"FAIL {failure}", file=sys.stderr)
        return 1
    print("release-version: self-test PASS")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--self-test", action="store_true", help="run the built-in checks and exit")
    sub = ap.add_subparsers(dest="command")

    p_current = sub.add_parser("current", help="print the [workspace.package] version")
    p_current.add_argument("--cargo-toml", default=str(CARGO_TOML))

    p_compute = sub.add_parser("compute", help="print the next version")
    p_compute.add_argument("--current", required=True, help="the current version, X.Y.Z")
    p_compute.add_argument("--bump", default=None, help="patch (default), minor or major")
    p_compute.add_argument("--version", default=None, help="explicit next version, X.Y.Z")
    p_compute.add_argument(
        "--approve-major",
        action="store_true",
        help="explicit operator approval for a MAJOR bump",
    )

    p_set = sub.add_parser("set", help="rewrite Cargo.toml and Cargo.lock to a version")
    p_set.add_argument("version", help="the new version, X.Y.Z")
    p_set.add_argument("--cargo-toml", default=str(CARGO_TOML))
    p_set.add_argument("--cargo-lock", default=str(CARGO_LOCK))

    p_check = sub.add_parser("check", help="assert a tag names the manifest version")
    p_check.add_argument("--tag", required=True)
    p_check.add_argument("--cargo-toml", default=str(CARGO_TOML))

    args = ap.parse_args(argv)
    if args.self_test:
        return self_test()
    if args.command is None:
        ap.print_help(sys.stderr)
        return 2

    try:
        if args.command == "current":
            print(read_manifest_version(Path(args.cargo_toml)))
        elif args.command == "compute":
            print(
                compute(
                    args.current,
                    bump=args.bump,
                    version=args.version,
                    approve_major=args.approve_major,
                )
            )
        elif args.command == "set":
            print(set_version(Path(args.cargo_toml), Path(args.cargo_lock), args.version))
        elif args.command == "check":
            print(f"OK {args.tag} names Cargo.toml version {check_tag(Path(args.cargo_toml), args.tag)}")
    except VersionError as error:
        message = f"::error::{error}" if os.environ.get("GITHUB_ACTIONS") == "true" else str(error)
        print(message, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
