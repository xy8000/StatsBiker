#!/usr/bin/env python3
"""Architecture rules for StatsBiker.

Reads `cargo metadata --no-deps` (JSON on argv[1], or "-" for stdin) and fails
with exit code 1 if the crate graph, a crate's dependency set, or a source file
violates the layer table in docs/architecture/README.md.

Three independent rules catch a bad edge, so a mistake in the table cannot hide
one in the graph:

  R1  exact allowlist   — every internal edge must be listed for that crate
  R2  layer order       — an inner crate may never depend on an outer one
  R3  dependency set    — every third-party dependency must be listed too
  R4  dev edges         — dev-dependencies may only point at sb-testkit, and a
                          third-party dev-dependency only when the crate's
                          `dev_external` entry in this table lists it (NFR-64:
                          a test-only dependency is a rules-table change, never
                          a drive-by — the domain's allowlist is not widened by
                          a test)
  R5  source tokens     — no serde/async/fs/radio in the crates that forbid it
  R6  NFR-56            — only sb-adapter-* may name a radio stack
  R7  completeness      — every workspace member must appear in the table

`--self-test` plants four violations in memory and asserts all four are caught,
so the check itself is tested and a refactor cannot quietly neuter it.
"""

from __future__ import annotations

import json
import os
import re
import sys

# --- the table -------------------------------------------------------------- #
# `internal` is the exact set of workspace crates this crate may depend on.
# `external` is the exact set of third-party crate names it may depend on.
# Layers: 0 domain, 1 ports, 2 application, 3 adapters/ipc, 4 shell.

TABLE: dict[str, dict] = {
    "sb-domain": {
        "layer": 0,
        "internal": set(),
        "external": {"thiserror"},
        "banned": [
            "serde", "Serialize", "Deserialize", "async", "tokio", "futures",
            "std::fs", "std::net", "std::env", "std::process", "std::thread",
            "SystemTime", "Instant", "chrono", "btleplug", "tauri",
        ],
        "dev_external": set(),
        "why": "the domain is pure: no I/O, no clock, no runtime, no serialiser (ADR-0002, ADR-0004, ADR-0005)",
    },
    "sb-ports": {
        "layer": 1,
        "internal": {"sb-domain"},
        "external": {"thiserror"},
        "banned": [
            "serde", "Serialize", "Deserialize", "async", "tokio", "futures",
            "std::fs", "std::net", "std::env", "std::process", "btleplug", "tauri",
        ],
        "dev_external": set(),
        "why": "a port is a trait over domain types: synchronous, serialiser-free, implementable by a Vec (ADR-0005)",
    },
    "sb-app": {
        "layer": 2,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"thiserror"},
        "banned": ["serde", "async", "tokio", "btleplug", "tauri", "reqwest", "rusqlite"],
        "dev_external": set(),
        "why": "use cases orchestrate ports and name no technology",
    },
    "sb-testkit": {
        "layer": 2,
        "internal": {"sb-domain", "sb-ports"},
        "external": set(),
        "banned": ["serde", "btleplug", "tauri", "reqwest"],
        "dev_external": set(),
        "why": "doubles implement ports and nothing else; dev-dependency only",
    },
    "sb-ipc": {
        "layer": 3,
        "internal": {"sb-domain", "sb-app"},
        "external": {"serde"},
        "banned": ["btleplug", "tauri", "reqwest", "rusqlite", "std::fs"],
        "dev_external": set(),
        "why": "the UI contract is the only place a ride becomes JSON; it may not reach an adapter",
    },
    "sb-adapter-ble": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"thiserror", "btleplug", "tokio", "tokio-stream"},
        "banned": ["tauri", "serde"],
        "dev_external": set(),
        "why": "the radio adapter: btleplug and its runtime stop here (PLT-18, NFR-56)",
    },
    "sb-adapter-store": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"thiserror", "serde", "serde_json"},
        "banned": ["btleplug", "tauri", "reqwest"],
        "dev_external": set(),
        "why": "the store owns the on-disk format; serde lives here and only here",
    },
    "sb-adapter-sync": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": set(),
        "banned": ["btleplug", "tauri", "serde"],
        "dev_external": set(),
        "why": "destination policy (ids, retry ladder) without a transport yet (v0.4)",
    },
    "sb-adapter-export": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": set(),
        "banned": ["btleplug", "tauri", "reqwest"],
        "dev_external": set(),
        "why": "exports are derived and read-only; no store, no network (v0.2)",
    },
    "sb-shell-tauri": {
        "layer": 4,
        "internal": {
            "sb-domain", "sb-ports", "sb-app", "sb-ipc",
            "sb-adapter-store", "sb-adapter-ble",
        },
        "external": {"tauri", "tauri-build"},
        "banned": ["btleplug"],
        "dev_external": set(),
        "why": "the composition root: the one place allowed to name tauri and to pick an adapter (ADR-0001)",
    },
}

# Crates that may name a radio stack at all (NFR-56, rule R6).
RADIO_CRATE_PREFIX = "sb-adapter-"
RADIO_NAMES = {"btleplug", "bluez-async", "bluez", "corebluetooth", "btle", "ant-plus"}

# Test-only third-party dependencies live in each crate's `dev_external` set in
# TABLE. There is no global allowance: a test-only dependency — in the domain
# above all — is a rules-table change in the same commit (NFR-64). Every crate's
# set is empty today; a future test dependency (e.g. proptest for sb-domain) is
# added here, with its reason in `why`, and in the crate table of
# docs/architecture/README.md, or R4 fails the build.


def _fmt(names) -> str:
    return ", ".join(sorted(names))


class Workspace:
    def __init__(self, meta: dict):
        self.root = meta["workspace_root"]
        self.members: dict[str, dict] = {
            p["name"]: p for p in meta["packages"] if p["name"] in _member_names(meta)
        }
        self.errors: list[str] = []

    def fail(self, rule: str, message: str) -> None:
        self.errors.append(f"[{rule}] {message}")

    def deps(self, crate: str, kind: str | None = None):
        """Yield (name, optional) for direct dependencies of `crate`.

        `kind` selects one dependency kind; `"normal"` selects everything that
        is not a dev- or build-dependency (cargo reports those as null/"build").
        """
        for dep in self.members[crate]["dependencies"]:
            if kind == "normal" and dep["kind"] == "dev":
                continue
            if kind not in (None, "normal") and dep["kind"] != kind:
                continue
            yield dep["name"], bool(dep.get("optional"))


def _member_names(meta: dict) -> set[str]:
    return {
        os.path.basename(p["manifest_path"]).replace("Cargo.toml", "")
        for p in meta["packages"]
    } | {p["name"] for p in meta["packages"]}


def check_graph(ws: Workspace) -> None:
    member_names = set(ws.members)

    for crate in sorted(ws.members):
        if crate not in TABLE:
            ws.fail("R7", f"{crate}: workspace member is not in the architecture table")
            continue

        rule_entry = TABLE[crate]
        allowed_internal = rule_entry["internal"]
        allowed_external = rule_entry["external"]

        for name, optional in ws.deps(crate, kind="normal"):
            internal = name in member_names
            if internal:
                if name not in allowed_internal:
                    ws.fail(
                        "R1",
                        f"{crate} -> {name}: edge not in the allowlist "
                        f"(allowed: {_fmt(allowed_internal) or 'none'})",
                    )
                other = TABLE.get(name)
                if other and other["layer"] >= rule_entry["layer"]:
                    ws.fail(
                        "R2",
                        f"{crate} (layer {rule_entry['layer']}) depends on "
                        f"{name} (layer {other['layer']}): a crate may only depend inwards",
                    )
            else:
                if name not in allowed_external:
                    ws.fail(
                        "R3",
                        f"{crate}: dependency '{name}' is not in the allowlist "
                        f"(allowed: {_fmt(allowed_external) or 'none'}) — "
                        f"{rule_entry['why']}",
                    )
                if name in RADIO_NAMES and not crate.startswith(RADIO_CRATE_PREFIX):
                    ws.fail(
                        "R6",
                        f"{crate}: names the radio stack '{name}'; only sb-adapter-* may (PLT-18, NFR-56)",
                    )

        # R4: dev edges are test-only. Internally they may only reach the
        # testkit; a third-party dev-dependency must be listed in this crate's
        # `dev_external` entry in the rules table (NFR-64). It never widens the
        # normal dependency set, which R3 checks separately.
        dev_external = rule_entry.get("dev_external", set())
        for name, _ in ws.deps(crate, kind="dev"):
            if name in member_names:
                if name != "sb-testkit":
                    ws.fail("R4", f"{crate} dev-depends on {name}; dev edges may only point at sb-testkit")
            elif name not in dev_external:
                ws.fail(
                    "R4",
                    f"{crate}: dev-dependency '{name}' is not in its dev_external allowlist "
                    f"(allowed: {_fmt(dev_external) or 'none'}) — add an entry to the rules "
                    "table in scripts/arch-rules.py and the crate table in "
                    "docs/architecture/README.md in the same commit, with the reason (NFR-64)",
                )

        # R6 for the reverse hole: a radio crate may not be a dev edge elsewhere.
        for name, _ in ws.deps(crate, kind="dev"):
            if name in RADIO_NAMES and not crate.startswith(RADIO_CRATE_PREFIX):
                ws.fail("R6", f"{crate}: dev-depends on the radio stack '{name}'")


def check_sources(ws: Workspace) -> None:
    for crate in sorted(ws.members):
        entry = TABLE.get(crate)
        if not entry:
            continue
        crate_dir = os.path.dirname(ws.members[crate]["manifest_path"])
        banned = entry["banned"]
        if not banned:
            continue
        for path in _rust_files(crate_dir):
            rel = os.path.relpath(path, ws.root)
            for number, code in _code_lines(path):
                for token in banned:
                    if re.search(rf"(?<![\w:]){re.escape(token)}(?![\w])", code):
                        ws.fail(
                            "R5",
                            f"{rel}:{number}: '{token}' is banned in {crate} — {entry['why']}",
                        )


def _rust_files(root: str):
    for base, _dirs, files in os.walk(root):
        for name in sorted(files):
            if name.endswith(".rs"):
                yield os.path.join(base, name)


def _code_lines(path: str):
    """Yield (line number, code without comments).

    Doc comments are excluded on purpose: this tree *documents* the bans, so a
    naive grep would fail on its own documentation.
    """
    try:
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
    except OSError:
        return
    # Strip block comments (nested one level is enough for this tree).
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    for number, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if stripped.startswith("//"):
            continue
        code = line.split("//", 1)[0]
        yield number, code


def report(ws: Workspace) -> int:
    if ws.errors:
        print("architecture check: FAIL", file=sys.stderr)
        for error in ws.errors:
            print(f"  {error}", file=sys.stderr)
        print(
            f"\n{len(ws.errors)} violation(s). The table is docs/architecture/README.md §1;\n"
            "change it in the same commit as the code that needs the new edge.",
            file=sys.stderr,
        )
        return 1
    members = len(ws.members)
    edges = sum(1 for c in ws.members for _ in ws.deps(c))
    print(f"architecture check: PASS — {members} crates, {edges} dependency edges, 7 rules")
    return 0


# --- self-test -------------------------------------------------------------- #
def _synthetic(edges: dict[str, list[tuple[str, str | None]]], sources: dict[str, str] | None = None) -> Workspace:
    """Build a Workspace without cargo, for the self-test."""
    packages = []
    for crate, deps in edges.items():
        packages.append(
            {
                "name": crate,
                "manifest_path": f"/tmp/arch-selftest/crates/{crate}/Cargo.toml",
                "dependencies": [
                    {"name": name, "kind": kind, "optional": False} for name, kind in deps
                ],
            }
        )
    ws = Workspace({"workspace_root": "/tmp/arch-selftest", "packages": packages})
    if sources:
        for crate, body in sources.items():
            path = os.path.join(ws.root, "crates", crate, "src", "lib.rs")
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as handle:
                handle.write(body)
    return ws


def self_test() -> int:
    cases: list[tuple[str, Workspace, str]] = []

    # 1. an inner crate depending on an outer one
    ws = _synthetic({"sb-domain": [("sb-ports", None)], "sb-ports": [("sb-domain", None)]})
    check_graph(ws)
    cases.append(("inner depends on outer", ws, "R2"))

    # 2. sb-domain's dependency set grows beyond the allowlist
    ws = _synthetic({"sb-domain": [("serde", None)]})
    check_graph(ws)
    cases.append(("sb-domain gains serde", ws, "R3"))

    # 3. an outer crate imported by the application layer
    ws = _synthetic({"sb-app": [("sb-adapter-store", None)], "sb-adapter-store": []})
    check_graph(ws)
    cases.append(("sb-app depends on an adapter", ws, "R1"))

    # 4. a source file in sb-app naming the radio stack
    os.makedirs("/tmp/arch-selftest/crates/sb-app/src", exist_ok=True)
    with open("/tmp/arch-selftest/crates/sb-app/src/lib.rs", "w", encoding="utf-8") as handle:
        handle.write("use btleplug::platform::Manager;\n")
    ws = _synthetic({"sb-app": []})
    check_sources(ws)
    cases.append(("radio named above the port", ws, "R5"))

    # 5. a test-only dependency added to sb-domain without a rules-table entry:
    #    the domain's allowlist is not widened by a test (NFR-64).
    ws = _synthetic({"sb-domain": [("proptest", "dev")], "sb-ports": []})
    check_graph(ws)
    cases.append(("sb-domain gains a test-only dependency", ws, "R4"))

    failed = 0
    for name, ws, rule in cases:
        hit = [e for e in ws.errors if e.startswith(f"[{rule}]")]
        if hit:
            print(f"  caught: {name} ({rule})")
        else:
            print(f"  MISSED: {name} expected {rule}, got {ws.errors or 'no errors'}", file=sys.stderr)
            failed += 1
    print(f"architecture self-test: {len(cases) - failed}/{len(cases)} planted violations caught")
    return 0 if failed == 0 else 1


def main(argv: list[str]) -> int:
    if len(argv) == 2 and argv[1] == "--self-test":
        return self_test()
    if len(argv) != 2:
        print("usage: arch-rules.py <cargo-metadata.json|-> | --self-test", file=sys.stderr)
        return 2
    raw = sys.stdin.read() if argv[1] == "-" else open(argv[1], encoding="utf-8").read()
    ws = Workspace(json.loads(raw))
    check_graph(ws)
    check_sources(ws)
    return report(ws)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
