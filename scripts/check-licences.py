#!/usr/bin/env python3
"""Licence gate for StatsBiker (NFR-60, PLT-20, Q12 = a).

Checks, without a network call of its own:

  1. the product licence: `Cargo.toml` declares `MIT OR Apache-2.0` and both
     `LICENSE-MIT` and `LICENSE-APACHE` are present at the repository root;
  2. every workspace crate inherits that licence;
  3. every third-party package in `Cargo.lock` carries a licence in its
     registry metadata (the inventory is printed: name, version, licence);
  4. the candidate rows of `docs/requirements.md` §13 are printed with the
     licence and release recorded there, and matched against the lockfile
     where a candidate is already a dependency. Candidates that are not yet
     pinned are reported, not failed: the cluster work (W6) is what turns
     them into dependencies.

Exit code 0 prints one PASS line; any failure prints one line per violation.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXPECTED_LICENCE = "MIT OR Apache-2.0"


def fail(errors: list[str], message: str) -> None:
    errors.append(message)


def check_repo_licence(errors: list[str]) -> None:
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^license\s*=\s*"([^"]+)"', cargo, flags=re.M)
    found = match.group(1) if match else None
    if found != EXPECTED_LICENCE:
        fail(
            errors,
            f"Cargo.toml: [workspace.package] license is {found!r}, expected {EXPECTED_LICENCE!r}",
        )
    else:
        print(f"product licence: {found}")

    mit = ROOT / "LICENSE-MIT"
    apache = ROOT / "LICENSE-APACHE"
    if not mit.is_file() or not mit.read_text(encoding="utf-8").strip():
        fail(errors, "LICENSE-MIT is missing or empty")
    else:
        text = mit.read_text(encoding="utf-8")
        if "Permission is hereby granted, free of charge" not in text:
            fail(errors, "LICENSE-MIT does not contain the MIT permission notice")
        else:
            print(f"  LICENSE-MIT: present ({mit.stat().st_size} bytes)")
    if not apache.is_file() or not apache.read_text(encoding="utf-8").strip():
        fail(errors, "LICENSE-APACHE is missing or empty")
    else:
        text = apache.read_text(encoding="utf-8")
        if "Apache License" not in text or "Version 2.0" not in text:
            fail(errors, "LICENSE-APACHE does not contain the Apache License 2.0 text")
        else:
            print(f"  LICENSE-APACHE: present ({apache.stat().st_size} bytes)")


def cargo_metadata(errors: list[str]) -> dict | None:
    try:
        proc = subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--all-features"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        )
    except FileNotFoundError:
        fail(errors, "cargo is required for the dependency inventory")
        return None
    except subprocess.CalledProcessError as exc:
        detail = (exc.stderr or exc.stdout or "").strip().splitlines()
        tail = " | ".join(detail[-3:]) if detail else "no detail"
        fail(errors, f"cargo metadata --locked failed (Cargo.lock is stale?): {tail}")
        return None
    return json.loads(proc.stdout)


def check_inventory(meta: dict, errors: list[str]) -> tuple[int, list[dict]]:
    workspace_ids = set(meta.get("workspace_members", []))
    packages = meta.get("packages", [])
    workspace_packages = [p for p in packages if p["id"] in workspace_ids]
    third_party = [p for p in packages if p["id"] not in workspace_ids]

    for package in sorted(workspace_packages, key=lambda p: p["name"]):
        if package.get("license") != EXPECTED_LICENCE:
            fail(
                errors,
                f"workspace crate {package['name']}: license is {package.get('license')!r}, "
                f"expected {EXPECTED_LICENCE!r}",
            )
    print(f"workspace crates: {len(workspace_packages)} (all {EXPECTED_LICENCE})")

    # Every locked package must carry licence metadata; the direct set is the
    # readable inventory, the full count proves nothing in the graph is blank.
    for package in sorted(third_party, key=lambda p: (p["name"], p["version"])):
        if not package.get("license"):
            fail(errors, f"{package['name']} {package['version']}: no licence metadata")

    direct: dict[str, dict] = {}
    for package in workspace_packages:
        for dep in package.get("dependencies", []):
            for candidate in third_party:
                if candidate["name"] == dep["name"]:
                    direct[candidate["id"]] = candidate
    print(f"direct dependencies: {len(direct)}")
    for package in sorted(direct.values(), key=lambda p: p["name"]):
        print(f"  {package['name']} {package['version']} — {package.get('license') or 'MISSING'}")
    print(f"locked third-party packages: {len(third_party)} (all carry licence metadata)")
    return len(workspace_packages), third_party


def parse_section_13() -> list[dict]:
    text = (ROOT / "docs/requirements.md").read_text(encoding="utf-8")
    match = re.search(r"^## 13\..*?^## 14\.", text, flags=re.M | re.S)
    if not match:
        return []
    section = match.group(0)
    rows: list[dict] = []
    headers: list[str] | None = None
    for line in section.splitlines():
        stripped = line.strip()
        if not stripped.startswith("|"):
            headers = None
            continue
        cells = [c.strip() for c in stripped.strip("|").split("|")]
        if all(set(c) <= {"-", ":", " "} for c in cells):
            continue
        if headers is None:
            headers = [c.lower() for c in cells]
            continue
        if not cells or "**" not in cells[0]:
            continue
        name = cells[0].replace("**", "").replace("`", "").strip()
        licence_idx = next((i for i, h in enumerate(headers) if "licence" in h), None)
        release_idx = next((i for i, h in enumerate(headers) if "release" in h), None)
        licence = cells[licence_idx] if licence_idx is not None and licence_idx < len(cells) else "—"
        release = cells[release_idx] if release_idx is not None and release_idx < len(cells) else "—"
        rows.append(
            {
                "name": name,
                "licence": licence.replace("**", "").replace("`", "").strip(),
                "release": release.replace("**", "").replace("`", "").strip(),
            }
        )
    return rows


def check_section_13(third_party: list[dict]) -> None:
    rows = parse_section_13()
    by_name: dict[str, list[dict]] = {}
    for package in third_party:
        by_name.setdefault(package["name"].lower(), []).append(package)

    print(f"§13 rows: {len(rows)} candidates recorded in docs/requirements.md")
    for row in rows:
        key = row["name"].lower()
        candidates = by_name.get(key) or by_name.get(key.rsplit("/", 1)[-1]) or []
        if candidates:
            pinned = ", ".join(f"{p['name']} {p['version']}" for p in candidates)
            status = f"lockfile: {pinned}"
        else:
            status = "not pinned yet"
        print(f"  {row['name']} — {row['licence']} — {row['release']} — {status}")


def main() -> int:
    errors: list[str] = []
    check_repo_licence(errors)
    meta = cargo_metadata(errors)
    if meta is not None:
        _, third_party = check_inventory(meta, errors)
        check_section_13(third_party)
    if errors:
        print("licences check: FAIL", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1
    print("licences check: PASS — licence files present, inventory complete, §13 candidates reported")
    return 0


if __name__ == "__main__":
    sys.exit(main())
