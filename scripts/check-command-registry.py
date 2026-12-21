#!/usr/bin/env python3
"""Tauri command registry gate for the laptop shell (PLT-18).

`apps/laptop/src-tauri/src/commands.rs` defines the Tauri command forwarders
(behind `--features shell`) and `main.rs` lists every one of them in
`generate_handler![...]`. Tauri rejects an invoke whose command is not in that
list at runtime ("command not found"), and the `--features sim` tests call the
`Shell` methods directly, so nothing compiled here can see a missing entry:
BE-22's `start_free_ride` and `set_resistance` were defined, wrapped in
`ui/src/ipc.ts` and called from `ui/src/app.ts`, yet missing from the handler.

This gate reads the two source files without compiling them (the shell needs
webkit2gtk, which the workspace test job does not have) and fails when:

  1. a `#[tauri::command]` function in commands.rs is not registered in
     `generate_handler!`;
  2. `generate_handler!` names a function commands.rs does not define;
  3. a command is defined twice or registered twice.

    python3 scripts/check-command-registry.py
    python3 scripts/check-command-registry.py --self-test
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMMANDS = ROOT / "apps" / "laptop" / "src-tauri" / "src" / "commands.rs"
MAIN = ROOT / "apps" / "laptop" / "src-tauri" / "src" / "main.rs"

# `#[tauri::command]` (optionally with arguments) followed by the function it
# annotates. Doc comments may sit between the attribute and the `fn`; they are
# stripped with the other comments before matching.
COMMAND_RE = re.compile(
    r"#\[\s*tauri::command(?:\s*\([^)]*\))?\s*\]"
    r"(?:\s*(?:pub(?:\s*\([^)]*\))?)\s+)?"
    r"(?P<async>\s*async\s+)?"
    r"fn\s+([A-Za-z_][A-Za-z0-9_]*)",
    re.S,
)
HANDLER_RE = re.compile(r"generate_handler!\s*\[(.*?)\]", re.S)
ENTRY_RE = re.compile(r"^(?:[A-Za-z_][A-Za-z0-9_]*::)*([A-Za-z_][A-Za-z0-9_]*)$")
LINE_COMMENT_RE = re.compile(r"//[^\n]*")
BLOCK_COMMENT_RE = re.compile(r"/\*.*?\*/", re.S)


def strip_comments(text: str) -> str:
    text = BLOCK_COMMENT_RE.sub("", text)
    return LINE_COMMENT_RE.sub("", text)


def defined_commands(commands_text: str) -> list[tuple[str, bool]]:
    """Return (name, is_async) for every #[tauri::command] function."""
    return [
        (match.group(2), match.group(1) is not None)
        for match in COMMAND_RE.finditer(strip_comments(commands_text))
    ]


def registered_commands(main_text: str) -> tuple[list[str], list[str]]:
    """Return (registered names, malformed handler entries)."""
    names: list[str] = []
    bad: list[str] = []
    for body in HANDLER_RE.findall(strip_comments(main_text)):
        for raw in body.split(","):
            entry = raw.strip()
            if not entry:
                continue
            match = ENTRY_RE.match(entry)
            if match is None:
                bad.append(entry)
            else:
                names.append(match.group(1))
    return names, bad


def check(commands_text: str, main_text: str) -> list[str]:
    errors: list[str] = []
    defined = defined_commands(commands_text)
    registered, malformed = registered_commands(main_text)

    if not defined:
        errors.append("commands.rs: no #[tauri::command] function found")
    if not registered and not malformed:
        errors.append("main.rs: no generate_handler![...] list found")

    seen: set[str] = set()
    for name, is_async in defined:
        if name in seen:
            errors.append(f"commands.rs: command {name} is defined twice")
        seen.add(name)
        # Review #280, A1: a synchronous #[tauri::command] runs on the Tauri
        # main thread and freezes IPC and repaint for the whole command.
        if not is_async:
            errors.append(
                f"commands.rs: command {name} is not async; every "
                "#[tauri::command] handler must be async behind run_blocking"
            )

    seen_registered: set[str] = set()
    for name in registered:
        if name in seen_registered:
            errors.append(f"main.rs: command {name} is registered twice")
        seen_registered.add(name)

    for name in sorted(seen):
        if name not in seen_registered:
            errors.append(
                f"main.rs: command {name} is defined in commands.rs but missing from generate_handler!"
            )
    for name in sorted(seen_registered):
        if name not in seen:
            errors.append(
                f"main.rs: command {name} is registered in generate_handler! but not defined in commands.rs"
            )
    for entry in malformed:
        errors.append(f"main.rs: generate_handler! entry {entry!r} is not a command path")
    return errors


def self_test() -> list[str]:
    """Plant one fault per rule and assert each is caught; also run the clean case."""
    commands = """
//! Commands.
#[tauri::command]
pub async fn alpha() -> u8 { 1 }

/// Doc comment.
#[tauri::command]
pub async fn beta(state: State<'_, AppState>, mode: String) -> Result<(), ErrorDto> { todo!() }
"""
    main = """
tauri::generate_handler![
    sb_shell_laptop::commands::alpha,
    sb_shell_laptop::commands::beta,
]
"""
    failures: list[str] = []
    if check(commands, main):
        failures.append("clean pair was rejected")

    missing = check(commands, "tauri::generate_handler![sb_shell_laptop::commands::alpha]")
    if not any("beta" in e and "missing from generate_handler" in e for e in missing):
        failures.append("a defined command missing from generate_handler! was not caught")

    phantom = check(
        commands,
        main.replace("beta,", "beta,\n    sb_shell_laptop::commands::ghost,"),
    )
    if not any("ghost" in e and "not defined" in e for e in phantom):
        failures.append("a handler entry with no command definition was not caught")

    duplicate = check(commands, main.replace("alpha,", "alpha,\n    sb_shell_laptop::commands::alpha,"))
    if not any("alpha" in e and "registered twice" in e for e in duplicate):
        failures.append("a command registered twice was not caught")

    empty = check("//! no commands here\n", "tauri::generate_handler![]")
    if not any("no #[tauri::command]" in e for e in empty):
        failures.append("an empty commands.rs was not caught")

    malformed = check(commands, main.replace("alpha,", "alpha,\n    not a path,"))
    if not any("not a command path" in e for e in malformed):
        failures.append("a malformed handler entry was not caught")

    commented = check(
        commands,
        main.replace(
            "sb_shell_laptop::commands::beta,",
            "// sb_shell_laptop::commands::beta,",
        ),
    )
    if not any("beta" in e and "missing from generate_handler" in e for e in commented):
        failures.append("a commented-out handler entry was counted as registered")

    sync = commands.replace(
        "#[tauri::command]\npub async fn alpha",
        "#[tauri::command]\npub fn alpha",
    )
    sync_errors = check(sync, main)
    if not any("alpha" in e and "not async" in e for e in sync_errors):
        failures.append("a synchronous #[tauri::command] function was not caught")
    return failures


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Tauri command registry gate")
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
                print(f"FAIL  check-command-registry --self-test: {failure}")
            return 1
        print("PASS  check-command-registry --self-test: 7 planted faults caught, clean pair accepted")
        return 0

    if not COMMANDS.is_file() or not MAIN.is_file():
        print(f"FAIL  check-command-registry: missing source file (commands.rs or main.rs)")
        return 1
    errors = check(
        COMMANDS.read_text(encoding="utf-8"),
        MAIN.read_text(encoding="utf-8"),
    )
    if errors:
        for error in errors:
            print(f"FAIL  check-command-registry: {error}")
        return 1
    defined = defined_commands(COMMANDS.read_text(encoding="utf-8"))
    print(
        f"PASS  check-command-registry: all {len(defined)} #[tauri::command] functions "
        "are async and in generate_handler!"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
