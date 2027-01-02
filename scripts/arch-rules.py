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
  R4  dev edges         — dev-dependencies may only point at sb-testkit
  R5  source tokens     — no serde/async/fs/radio in the crates that forbid it
  R6  NFR-56            — only sb-adapter-* may name a radio stack
  R7  completeness      — every workspace member must appear in the table

`--self-test` plants violations in memory and asserts every one is caught, and
audits the banned-token table (D-V4-15: `ureq` banned in every crate except
`sb-adapter-sync`, `std::net` in every crate except `sb-adapter-sync`,
`sb-cluster` and `sb-testkit`), so the check itself is tested and a refactor
cannot quietly neuter it.
"""

from __future__ import annotations

import json
import os
import re
import sys

# --- the table -------------------------------------------------------------- #
# `internal` is the exact set of workspace crates this crate may depend on.
# `external` is the exact set of third-party crate names it may depend on.
# Layers: 0 domain, 1 ports, 2 application, 3 adapters/ipc, 4 shell library,
# 5 shell app root (D-APK-2, BE-88).

TABLE: dict[str, dict] = {
    "sb-domain": {
        "layer": 0,
        "internal": set(),
        "external": {"thiserror"},
        "banned": [
            "serde", "Serialize", "Deserialize", "async", "tokio", "futures",
            "std::fs", "std::net", "TcpStream", "std::env", "std::process", "std::thread",
            "SystemTime", "Instant", "chrono", "btleplug", "tauri", "ureq", "keyring",
        ],
        "why": "the domain is pure: no I/O, no clock, no runtime, no serialiser (ADR-0002, ADR-0004, ADR-0005)",
    },
    "sb-ports": {
        "layer": 1,
        "internal": {"sb-domain"},
        "external": {"thiserror"},
        "banned": [
            "serde", "Serialize", "Deserialize", "async", "tokio", "futures",
            "std::fs", "std::net", "TcpStream", "std::env", "std::process", "btleplug", "tauri",
            "ureq", "keyring",
        ],
        "why": "a port is a trait over domain types: synchronous, serialiser-free, implementable by a Vec (ADR-0005)",
    },
    "sb-app": {
        "layer": 2,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"thiserror"},
        "banned": [
            "serde", "async", "tokio", "btleplug", "tauri", "reqwest", "rusqlite",
            "std::fs", "std::path", "std::net", "TcpStream", "ureq", "keyring",
        ],
        "why": "use cases orchestrate ports and name no technology",
    },
    "sb-testkit": {
        "layer": 2,
        "internal": {"sb-domain", "sb-ports"},
        "external": set(),
        "banned": ["serde", "btleplug", "tauri", "reqwest", "ureq", "keyring"],
        "why": "doubles implement ports and nothing else; dev-dependency only",
    },
    "sb-ipc": {
        "layer": 3,
        "internal": {"sb-domain", "sb-app"},
        "external": {"serde", "serde_json", "ts-rs"},
        "banned": ["btleplug", "tauri", "reqwest", "rusqlite", "std::fs", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the UI contract is the only place a ride becomes JSON; it may not reach an adapter",
    },
    "sb-adapter-ble": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"thiserror", "btleplug", "tokio", "tokio-stream", "jni"},
        "banned": ["tauri", "serde", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the radio adapter: btleplug and its runtime stop here (PLT-18, NFR-56)",
    },
    "sb-adapter-sim": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": set(),
        "banned": ["btleplug", "tauri", "serde", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the deterministic fault simulator (NFR-26): ports only, no radio, no clock, no I/O (W2)",
    },
    "sb-adapter-store": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"rusqlite", "serde", "serde_json"},
        "banned": ["btleplug", "tauri", "reqwest", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the store owns the on-disk format: the SQLite database and the native template files behind the ports (Q20, ADR-0007, WKT-02, BE-23)",
    },
    "sb-adapter-sync": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"ureq", "fitparser", "flate2"},
        "banned": ["btleplug", "tauri", "serde", "std::net", "TcpStream", "keyring"],
        "why": "the destination policy and the sync clients (BE-55, D-V4-4): `ureq` 3.6 with its default rustls TLS is the whole transport of the Intervals.icu and Strava uploads and of the Garmin Connect import — no HTTP source written by hand (PLT-20, NFR-60), no serde (every answer is read with the crate's own scanner); BE-83 adds the two crates the Garmin activity file needs: `fitparser` decodes the FIT file (never hand-written) and `flate2` inflates the ZIP the file endpoint answers; and this is the only crate outside sb-testkit that may open a socket (D-V4-15)",
    },
    "sb-adapter-secret": {
        "layer": 3,
        "internal": {"sb-ports"},
        "external": {"keyring", "keyring-core", "android-native-keyring-store", "jni"},
        "banned": ["ureq", "btleplug", "tauri", "serde", "std::net", "TcpStream"],
        "why": "the keystore adapter (BE-59, D-V4-5, Q41 = a, BE-96, Q57 = b, D-APK-7): the OS keystore behind SecretPort — `keyring` 4.2 (`v1`: Secret Service via zbus on Linux, Keychain on macOS, Credential Manager on Windows) on the laptop, and on `cfg(target_os = \"android\")` `keyring-core` 1 + `android-native-keyring-store` 2.0.0 (SharedPreferences ciphertext, key in the Android Keystore; `jni` 0.21 for the `Secrets.init(applicationContext)` entry) — this is the one crate that may name the keyring ecosystem (R5); no plain-text fallback, no network, no HTTP client",
    },
    "sb-adapter-android": {
        "layer": 3,
        "internal": {"sb-ports"},
        "external": {"jni"},
        "banned": ["btleplug", "tauri", "serde", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the Android host probe behind HostCapabilitiesPort (BE-94, PLT-21, PLT-12): the OS permission rows the setup screen lists, the one dialog a row raises (`ask_permission`) and the OS-settings route of a denied row (`open_settings`), mapped in Rust over a crate-private bridge — the JNI call into the phone's Kotlin `Probe` (`gen/android/app/src/main/java/de/xy8000/statsbiker/Probe.kt`) is the one crate that may name `jni` 0.22 (R3/R5); Android target only, so no Android crate enters the laptop's or the `sim` graph; no radio stack, no network, no store. BE-100 adds `AndroidBackground` behind `sb_ports::RideRecordingPort` and `sb_ports::ClusterKeepAlivePort` — the background foreground service control over JNI into the Kotlin `RideRecordingService` (`applyState(ride, cluster)`, issue #694) in `gen/android/app/src/main/java/de/xy8000/statsbiker/RideRecordingService.kt`, selected by `sb-shell-core` under `cfg(target_os = android)` — and makes `background_recording` (API 26+ and the Bluetooth runtime prerequisite, D-APK-12 (2), plus the two background rows — background activity and the battery-optimisation exemption, BE-104) and `notifications` (`NotificationManagerCompat.areNotificationsEnabled()`) real OS answers. BE-104 adds the radio-signal bridge (`radio`): the Kotlin `Radio` object reports `BluetoothAdapter.ACTION_STATE_CHANGED` and the activity's `onStop`/`onResume` over one JNI entry; `deliver_word` maps the words onto `sb_ports::OsRadioSignal` and forwards them to the `sb_ports::RadioSignalSink` the shell registers",
    },
    "sb-adapter-export": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {"rustyfit", "embedded-io"},
        "banned": ["btleplug", "tauri", "reqwest", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "exports are derived and read-only; no store, no network (W4); the FIT writer uses the `rustyfit` encoder with a local `embedded-io` sink (BE-37)",
    },
    "sb-cluster": {
        "layer": 3,
        "internal": {"sb-domain", "sb-ports"},
        "external": {
            "mdns-sd", "rcgen", "rustls", "serde", "serde_json", "spake2", "sha2", "hkdf",
            "getrandom", "openraft", "openraft-rt-tokio", "loro", "tokio", "futures-util",
            "socket2",
        },
        "banned": [
            "ureq", "btleplug", "tauri", "reqwest", "rusqlite", "keyring", "std::process",
        ],
        "why": "the LAN cluster adapter (Cluster-Sync-MVP, CLU-01, CLU-02, CLU-22, PLT-08, PLT-13, PLT-20): mDNS discovery (`mdns-sd`), the TCP+rustls trust transport, the rcgen device certificate, the SPAKE2 code pairing and the trust store port behind `sb_ports::cluster` — the trust and replication path is synchronous and blocking; Cluster-Session (plan §4.4, Q62 = a, Q63 = a) adds the session lane behind the `session` feature (default): `openraft` 0.10 (the maintained Raft implementation, §13.1), `loro` 1.21 (the CRDT that carries the replicated session state, §13.2) and the lane's own private executor (`tokio` + `openraft-rt-tokio`, `futures-util` for the trait vocabulary) — the async ban is lifted for this crate only, `sb-ports`/`sb-app`/`sb-ipc` stay synchronous and the `sim` graph never enables `sb-cluster` so it stays runtime-free; no HTTP client, no radio, no keystore, no store; the second layer-3 crate beside sb-adapter-sync that may open a socket (R5, D-V4-15); `socket2` binds the IPv6 wildcard with `IPV6_V6ONLY` beside the IPv4 listener on the one port (issue 780 Card B, dual-stack listener)",
    },
    "sb-shell-core": {
        "layer": 4,
        "internal": {
            "sb-domain", "sb-ports", "sb-app", "sb-ipc",
            "sb-adapter-store", "sb-adapter-export", "sb-adapter-sync", "sb-adapter-secret",
            "sb-adapter-ble", "sb-adapter-sim", "sb-adapter-android", "sb-cluster",
        },
        "external": {"chrono", "rustix", "tauri", "tauri-plugin-dialog", "zbus"},
        "banned": ["btleplug", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the shared shell library at layer 4 (BE-88, BE-89, D-APK-2): the composition root (`wire()`), the session owner (`service.rs`), the device I/O lanes (`io.rs`), the clock (`clock.rs`), the app start path (`startup.rs`), the Tauri command forwarders (`commands.rs`, behind `--features shell`) and the one `run<R: tauri::Runtime>(context)` builder every app shell calls — one home below the app shells so the laptop and the phone share it instead of copying it; library only, no binary target, no `tauri::generate_context!()` (that stays in the app root, D-APK-3); `tauri` (optional, `shell`) and `tauri-plugin-dialog` (optional, `shell`: the native OS save/open dialog, Q32 = c, BE-38, UI-44) are the framework the shared command surface names; `--features sim` wires sb-adapter-sim and `--features ble` the radio, mutually exclusive; `sb-adapter-android` is an Android-target dependency only and `select_probe()` picks the Android probe there in every feature build (BE-94, PLT-21, PLT-12); BE-101 adds `set_screen_awake { awake }` behind `ScreenAwakePort` and BE-104 adds `Shell::os_radio_signal(OsRadioSignal)` with the Android session-lane sink (`sb_ports::RadioSignalSink`), forwarding the OS radio signals to the core's `note_os_suspended`/`note_os_resumed` and stating the suspension on a background resume with no sample in between; `chrono` is the local calendar date (WKT-20, BE-24) and `rustix` the safe statvfs read of the diagnostics storage facts (BE-78, PLT-10); the upload seam (BE-57) wires sb-adapter-sync's IntervalsUpload — ureq and std::net stay banned here (R5, D-V4-15: sb-adapter-sync is the only crate that may open a socket), and so does keyring (sb-adapter-secret is the only crate that names it); Cluster-Sync-MVP (CLU-01, CLU-02, PLT-05, PLT-07, PLT-08, PLT-13, PLT-20) adds `sb-cluster` (optional, under the `cluster` feature the `shell` feature enables): `wire::open_cluster` opens the `sb-cluster` service over the store, the keystore and the platform discovery (`mdns-sd` on the desktop, `sb-adapter-android`'s Android NSD bridge on the phone), `cluster.rs` is the runtime's own `sb-cluster` lane (never the session lane, PLT-05) behind the seven Tauri commands `cluster_state`, `cluster_start_pairing`, `cluster_cancel_pairing`, `cluster_pair_with_code`, `cluster_connect`, `cluster_disconnect`, `cluster_unpair`; the `sim` build wires the deterministic in-process cluster port (no sockets, no thread) and the default library build wires none; issue 659 adds `zbus` (5.19, MIT, already in the Linux graph as `keyring`'s Secret Service store) as the Linux-target, `shell`-feature dependency of the laptop's screen-awake control: `screen_awake.rs` asks the desktop session's `org.freedesktop.ScreenSaver`, then `org.gnome.SessionManager` (`Inhibit`/`UnInhibit`, the idle flag bit 8), behind `ScreenAwakePort`, releases the inhibition on `awake = false` and on drop, and `wire::select_screen_awake` picks it under `cfg(target_os = \"linux\")` — the phone keeps `sb-adapter-android`'s JNI bridge and every other desktop `NoScreenAwake`",
    },
    "sb-shell-laptop": {
        "layer": 5,
        "internal": {
            "sb-shell-core", "sb-domain", "sb-ports", "sb-app", "sb-ipc",
            "sb-adapter-store", "sb-adapter-export", "sb-adapter-sync",
            "sb-adapter-sim",
        },
        "external": {"tauri", "tauri-build", "chrono"},
        "banned": ["btleplug", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the laptop app root at layer 5 (BE-88, BE-89, D-APK-2): `lib.rs` with its own `run()` over `sb_shell_core::run(tauri::generate_context!())` (the macro stays in the app crate, D-APK-3), `main.rs` (the desktop entry and `--version`) and the laptop's Tauri window — the command surface (`commands.rs`) and the window builder moved to the shared shell library `sb-shell-core` at layer 4 in BE-89; `tauri` here is the app root's own for `generate_context!()` and `mobile_entry_point`, `tauri-build` its build script, and `x11`/`dbus` its platform's windowing backend; the adapters and `sb-domain`/`sb-ports`/`sb-app` it still names are what its integration tests in `tests/` drive over the sim adapter and the store, export and sync adapters; `ble` forwards to `sb-shell-core/ble`, `sim` selects `sb-adapter-sim` and `sb-shell-core/sim`; ureq and std::net stay banned here (R5, D-V4-15: sb-adapter-sync is the only crate that may open a socket)",
    },
    "sb-shell-phone": {
        "layer": 5,
        "internal": {"sb-shell-core"},
        "external": {"tauri", "tauri-build", "tauri-plugin-dialog"},
        "banned": ["btleplug", "std::net", "TcpStream", "ureq", "keyring"],
        "why": "the phone (Android) app root at layer 5 (BE-90, D-APK-2, PLT-01): `lib.rs` with its own `run()` over `sb_shell_core::run(tauri::generate_context!())` and the `mobile_entry_point` the generated Android project calls (the macro stays in the app crate, D-APK-3), a desktop-shaped `main.rs` for a local `cargo tauri dev` preview (no `--version` on Android: the version comes from `tauri.properties`, D-APK-5), the window behind `--features shell` and `tauri.conf.json` (identifier `de.xy8000.statsbiker`, Q55 = c, `frontendDist` -> `ui/dist`, `bundle.active: false`, `bundle.android.minSdkVersion 24`, no `version`); the crate is a `cdylib`/`staticlib`/`rlib` library so Tauri's mobile build can load it; `tauri` here is the app root's own for `generate_context!()` and `mobile_entry_point` (`wry` on Android, `wry`, `x11`, `dbus` on a desktop preview build) and `tauri-build` its build script; `shell` forwards to `sb-shell-core/shell`, `sim` to `sb-shell-core/sim` and `ble` to `sb-shell-core/ble` — the phone names no adapter, no radio stack and no upload client itself (R5, D-V4-15: ureq and std::net stay banned here); `tauri-plugin-dialog` is the one direct plugin dependency (optional, under `shell`) because `tauri-build::mobile::generate_gradle_files` builds `tauri.settings.gradle`/`app/tauri.build.gradle.kts` from the `DEP_<links>_ANDROID_LIBRARY_PATH` metadata of the app root's own direct dependencies — Cargo passes no transitive metadata, so declared in `sb-shell-core` alone the plugin's gradle project (Kotlin `app.tauri.dialog.DialogPlugin`) never reached the APK and the app died in `WryActivity.getAppClass` with `ClassNotFoundException` before the first frame; the registration and command bodies stay in `sb-shell-core`",
    },
}

# Crates that may name a radio stack at all (NFR-56, rule R6).
RADIO_CRATE_PREFIX = "sb-adapter-"
RADIO_NAMES = {"btleplug", "bluez-async", "bluez", "corebluetooth", "btle", "ant-plus"}

# The whole keyring ecosystem (BE-96, Q57 = b, D-APK-7): a crate whose table
# bans `keyring` may name no member of it — not the facade, not the shared
# API crate, not the Android store (R5: only sb-adapter-secret names them).
KEYRING_ECOSYSTEM = (
    "keyring_core",
    "keyring-core",
    "android_native_keyring_store",
    "android-native-keyring-store",
)

# Externals a dev-dependency may add beyond the crate's own allowlist.
DEV_EXTERNAL_ALLOW = {"thiserror", "serde", "serde_json", "tempfile"}

# Externals a dev-dependency may add for one crate only (R4, NFR-64).
# `fitparser` is the independent FIT decoder of the BE-37 round-trip test; it
# is never linked into the product. `rustyfit` is the same pattern's decoder
# for the BE-44 end-to-end rehearsal in the shell (its FIT export is decoded
# and CRC-checked inside `tests/history_export.rs`).
DEV_EXTERNAL_CRATE_ALLOW = {
    "sb-adapter-export": {"fitparser"},
    # `rusqlite` lets the #282 slow-start test hold a real SQLite write lock
    # from a second connection (the store adapter already uses it); never
    # linked into the product.
    "sb-shell-laptop": {"rustyfit", "rusqlite"},
}


def _fmt(names) -> str:
    return ", ".join(sorted(names))


# --- docs check (Q14 = b) --------------------------------------------------- #

DOCS_TABLE_HEADER = "| Crate | Layer | Responsibility | Allowed internal deps | Third-party deps (pinned) | Baseline |"
DOCS_CRATE_SKIP = {"ui/"}


def _backticked(cell: str) -> set[str]:
    return {name.strip() for name in re.findall(r"`([^`]+)`", cell)}


def parse_docs_table(path: str) -> tuple[dict[str, dict], list[str]]:
    """Parse the crate table of docs/architecture/README.md."""
    rows: dict[str, dict] = {}
    errors: list[str] = []
    with open(path, encoding="utf-8") as handle:
        lines = handle.read().splitlines()
    start = None
    for index, line in enumerate(lines):
        if line.strip() == DOCS_TABLE_HEADER:
            start = index + 2  # skip the separator row
            break
    if start is None:
        return rows, [f"docs: crate table header not found in {path}"]
    for line in lines[start:]:
        if not line.lstrip().startswith("|"):
            break
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 5:
            errors.append(f"docs: malformed table row: {line!r}")
            continue
        crate = cells[0].strip("`").strip()
        if not crate or crate in DOCS_CRATE_SKIP:
            continue
        layer_text = cells[1].strip()
        if not re.fullmatch(r"\d+", layer_text):
            # Non-crate rows and placeholders carry an em dash (e.g. ui/).
            if layer_text in {"—", "-", "–", ""}:
                continue
            errors.append(f"docs: {crate}: layer {layer_text!r} is not a number")
            continue
        internal_cell = cells[3].strip()
        internal = set() if "none" in internal_cell.lower() else _backticked(internal_cell)
        external = set() if cells[4].strip() in {"—", "-", "–", ""} else _backticked(cells[4])
        rows[crate] = {
            "layer": int(layer_text),
            "internal": internal,
            "external": external,
        }
    return rows, errors


def check_docs(docs_path: str) -> int:
    rows, errors = parse_docs_table(docs_path)
    if errors:
        print("architecture docs check: FAIL", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1

    for crate in sorted(TABLE):
        entry = TABLE[crate]
        if crate not in rows:
            errors.append(f"{crate}: in TABLE but missing from the README crate table")
            continue
        row = rows[crate]
        if row["layer"] != entry["layer"]:
            errors.append(
                f"{crate}: README layer {row['layer']} != TABLE layer {entry['layer']}"
            )
        if row["internal"] != entry["internal"]:
            errors.append(
                f"{crate}: README internal deps {{{_fmt(row['internal'])}}} != "
                f"TABLE internal {{{_fmt(entry['internal'])}}}"
            )
        if row["external"] != entry["external"]:
            errors.append(
                f"{crate}: README third-party deps {{{_fmt(row['external'])}}} != "
                f"TABLE external {{{_fmt(entry['external'])}}}"
            )
    for crate in sorted(set(rows) - set(TABLE)):
        errors.append(f"{crate}: in the README crate table but not in TABLE")

    if errors:
        print("architecture docs check: FAIL", file=sys.stderr)
        for error in errors:
            print(f"  [docs] {error}", file=sys.stderr)
        print(
            "\nThe README crate table and TABLE in scripts/arch-rules.py must change "
            "in the same commit (Q14 = b).",
            file=sys.stderr,
        )
        return 1
    print(f"architecture docs check: PASS — {len(rows)} README crate rows match TABLE")
    return 0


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

        # R4: dev edges are test-only and may only reach the testkit.
        for name, _ in ws.deps(crate, kind="dev"):
            if name in member_names and name != "sb-testkit":
                ws.fail("R4", f"{crate} dev-depends on {name}; dev edges may only point at sb-testkit")
            if name not in member_names and name not in (
                DEV_EXTERNAL_ALLOW
                | DEV_EXTERNAL_CRATE_ALLOW.get(crate, set())
                | allowed_external
            ):
                ws.fail("R4", f"{crate}: dev-dependency '{name}' is not allowed")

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
        # BE-96 (Q57 = b): banning `keyring` bans the whole keyring ecosystem
        # in that crate — the facade, keyring-core and the Android store.
        tokens = list(banned)
        if "keyring" in tokens:
            tokens.extend(token for token in KEYRING_ECOSYSTEM if token not in tokens)
        for path in _rust_files(crate_dir):
            rel = os.path.relpath(path, ws.root)
            for number, code in _code_lines(path):
                for token in tokens:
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

    # 5. a source file outside sb-adapter-sync naming the upload client
    os.makedirs("/tmp/arch-selftest/crates/sb-app/src", exist_ok=True)
    with open("/tmp/arch-selftest/crates/sb-app/src/lib.rs", "w", encoding="utf-8") as handle:
        handle.write("use ureq::Agent;\n")
    ws = _synthetic({"sb-app": []})
    check_sources(ws)
    cases.append(("upload client named above the sync adapter", ws, "R5"))

    # 6. a raw socket in sb-adapter-sync (the transport must be ureq, D-V4-4)
    os.makedirs("/tmp/arch-selftest/crates/sb-adapter-sync/src", exist_ok=True)
    with open(
        "/tmp/arch-selftest/crates/sb-adapter-sync/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use std::net::TcpStream;\n")
    ws = _synthetic({"sb-adapter-sync": []})
    check_sources(ws)
    cases.append(("hand-written HTTP in the sync adapter", ws, "R5"))

    # 7. the keystore crate named outside sb-adapter-secret (BE-59, D-V4-5)
    with open("/tmp/arch-selftest/crates/sb-app/src/lib.rs", "w", encoding="utf-8") as handle:
        handle.write("use keyring::Entry;\n")
    ws = _synthetic({"sb-app": []})
    check_sources(ws)
    cases.append(("keystore named above the secret adapter", ws, "R5"))

    # 7b. the Android store named outside sb-adapter-secret (BE-96, Q57 = b,
    #     D-APK-7): `keyring` is banned in the crate, and with it the whole
    #     keyring ecosystem — keyring-core and the Android store crate.
    with open("/tmp/arch-selftest/crates/sb-app/src/lib.rs", "w", encoding="utf-8") as handle:
        handle.write("use android_native_keyring_store::Store;\n")
    ws = _synthetic({"sb-app": []})
    check_sources(ws)
    cases.append(("Android keystore store named above the secret adapter", ws, "R5"))

    # 7c. keyring-core named outside sb-adapter-secret (BE-96, Q57 = b)
    with open("/tmp/arch-selftest/crates/sb-app/src/lib.rs", "w", encoding="utf-8") as handle:
        handle.write("use keyring_core::Entry;\n")
    ws = _synthetic({"sb-app": []})
    check_sources(ws)
    cases.append(("keyring-core named above the secret adapter", ws, "R5"))

    # 8. a raw socket in a use case (BE-76, D-V4-15, PLT-11: only
    #    sb-adapter-sync may open a socket; sb-testkit's fake server is the
    #    test-only exception)
    with open("/tmp/arch-selftest/crates/sb-app/src/lib.rs", "w", encoding="utf-8") as handle:
        handle.write("use std::net::TcpListener;\n")
    ws = _synthetic({"sb-app": []})
    check_sources(ws)
    cases.append(("raw socket in a use case", ws, "R5"))

    # 9. the upload client named in the composition root (BE-76, D-V4-15, R5)
    os.makedirs("/tmp/arch-selftest/crates/sb-shell-laptop/src", exist_ok=True)
    with open(
        "/tmp/arch-selftest/crates/sb-shell-laptop/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use ureq::Agent;\n")
    ws = _synthetic({"sb-shell-laptop": []})
    check_sources(ws)
    cases.append(("upload client named in the shell", ws, "R5"))

    # 10. a raw socket in the shell (BE-76, D-V4-15, R5)
    with open(
        "/tmp/arch-selftest/crates/sb-shell-laptop/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use std::net::TcpStream;\n")
    ws = _synthetic({"sb-shell-laptop": []})
    check_sources(ws)
    cases.append(("raw socket in the shell", ws, "R5"))

    # 11. a store in the cluster adapter (R5: only sb-adapter-store may name
    #     `rusqlite`; the async ban was lifted for sb-cluster by Q63 = a, so the
    #     `tokio` case is one of the allowed checks below)
    os.makedirs("/tmp/arch-selftest/crates/sb-cluster/src", exist_ok=True)
    with open(
        "/tmp/arch-selftest/crates/sb-cluster/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use rusqlite::Connection;\n")
    ws = _synthetic({"sb-cluster": []})
    check_sources(ws)
    cases.append(("store named in the cluster adapter", ws, "R5"))

    # 12. the upload client named in the cluster adapter (R5: only
    #     sb-adapter-sync may name ureq)
    with open(
        "/tmp/arch-selftest/crates/sb-cluster/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use ureq::Agent;\n")
    ws = _synthetic({"sb-cluster": []})
    check_sources(ws)
    cases.append(("upload client named in the cluster adapter", ws, "R5"))

    failed = 0
    planted_missed = 0
    for name, ws, rule in cases:
        hit = [e for e in ws.errors if e.startswith(f"[{rule}]")]
        if hit:
            print(f"  caught: {name} ({rule})")
        else:
            print(f"  MISSED: {name} expected {rule}, got {ws.errors or 'no errors'}", file=sys.stderr)
            failed += 1
            planted_missed += 1

    # The ban table itself (BE-76, D-V4-15, PLT-11): `ureq` is banned in every
    # crate except sb-adapter-sync and `std::net`/`TcpStream` in every crate
    # except sb-adapter-sync, sb-testkit (whose FakeIntervalsServer is the
    # test-only socket) and sb-cluster (the LAN cluster transport of the
    # Cluster-Sync-MVP, CLU-01/CLU-02). A table edit that drops a token fails
    # the self-test.
    table_checks = 0
    for crate in sorted(TABLE):
        banned = TABLE[crate]["banned"]
        if crate != "sb-adapter-sync":
            table_checks += 1
            if "ureq" not in banned:
                print(f"  MISSED: {crate} does not ban ureq", file=sys.stderr)
                failed += 1
        if crate not in {"sb-adapter-sync", "sb-testkit", "sb-cluster"}:
            for token in ("std::net", "TcpStream"):
                table_checks += 1
                if token not in banned:
                    print(f"  MISSED: {crate} does not ban {token}", file=sys.stderr)
                    failed += 1
    print(f"  audited: the token ban table ({table_checks} crate/token pairs)")

    # And the two allowed homes stay allowed: ureq in sb-adapter-sync and
    # std::net in sb-testkit are the exceptions D-V4-15 names.
    allowed_checks = 0
    with open(
        "/tmp/arch-selftest/crates/sb-adapter-sync/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use ureq::Agent;\n")
    ws = _synthetic({"sb-adapter-sync": []})
    check_sources(ws)
    allowed_checks += 1
    if ws.errors:
        print(f"  MISSED: ureq refused in sb-adapter-sync: {ws.errors}", file=sys.stderr)
        failed += 1
    os.makedirs("/tmp/arch-selftest/crates/sb-testkit/src", exist_ok=True)
    with open(
        "/tmp/arch-selftest/crates/sb-testkit/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use std::net::TcpListener;\n")
    ws = _synthetic({"sb-testkit": []})
    check_sources(ws)
    allowed_checks += 1
    if ws.errors:
        print(f"  MISSED: std::net refused in sb-testkit: {ws.errors}", file=sys.stderr)
        failed += 1
    os.makedirs("/tmp/arch-selftest/crates/sb-cluster/src", exist_ok=True)
    with open(
        "/tmp/arch-selftest/crates/sb-cluster/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use std::net::TcpStream;\n")
    ws = _synthetic({"sb-cluster": []})
    check_sources(ws)
    allowed_checks += 1
    if ws.errors:
        print(f"  MISSED: std::net refused in sb-cluster: {ws.errors}", file=sys.stderr)
        failed += 1
    # Q63 = a (2026-12-29): the async ban is lifted for sb-cluster alone — the
    # session lane runs openraft on its own private current-thread tokio
    # runtime, so a planted async lane must pass. Any other crate that names
    # `tokio` still fails R5 (case 11's crate list is the table itself).
    with open(
        "/tmp/arch-selftest/crates/sb-cluster/src/lib.rs", "w", encoding="utf-8"
    ) as handle:
        handle.write("use tokio::runtime::Builder;\nasync fn lane() {}\n")
    ws = _synthetic({"sb-cluster": []})
    check_sources(ws)
    allowed_checks += 1
    if ws.errors:
        print(f"  MISSED: the session lane refused in sb-cluster: {ws.errors}", file=sys.stderr)
        failed += 1
    print(
        f"  allowed: {allowed_checks} exceptions "
        f"(D-V4-15 sockets, the sb-cluster session lane of Q63 = a)"
    )

    print(
        f"architecture self-test: {len(cases) - planted_missed}/{len(cases)} "
        f"planted violations caught"
    )
    return 0 if failed == 0 else 1


def main(argv: list[str]) -> int:
    if len(argv) == 2 and argv[1] == "--self-test":
        return self_test()
    if len(argv) >= 2 and argv[1] == "--check-docs":
        if len(argv) > 3:
            print("usage: arch-rules.py --check-docs [docs/architecture/README.md]", file=sys.stderr)
            return 2
        docs = argv[2] if len(argv) == 3 else os.path.join(
            os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
            "docs", "architecture", "README.md",
        )
        return check_docs(docs)
    if len(argv) != 2:
        print("usage: arch-rules.py <cargo-metadata.json|-> | --self-test | --check-docs [README.md]", file=sys.stderr)
        return 2
    raw = sys.stdin.read() if argv[1] == "-" else open(argv[1], encoding="utf-8").read()
    ws = Workspace(json.loads(raw))
    check_graph(ws)
    check_sources(ws)
    return report(ws)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
