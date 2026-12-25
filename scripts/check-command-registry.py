#!/usr/bin/env python3
"""Tauri command registry gate for the shell (PLT-18, NFR-56, PLT-01).

`crates/sb-shell-core/src/commands.rs` defines the Tauri command forwarders
(behind `--features shell`) and `crates/sb-shell-core/src/lib.rs` lists every
one of them in `generate_handler![...]` inside `run(context)` — the one Tauri
builder every app root calls (BE-89, D-APK-2/D-APK-3). Tauri rejects an invoke
whose command is not in that list at runtime ("command not found"), and the
`--features sim` tests call the `Shell` methods directly, so nothing compiled
here can see a missing entry: BE-22's `start_free_ride` and `set_gear` were
defined, wrapped in `ui/src/ipc.ts` and called from `ui/src/app.ts`, yet
missing from the handler. Since BE-89 the command surface is shared by the
laptop and the phone root, so the gate also fails when an app root
(`apps/*/src-tauri/src/*.rs`) defines a second command list that would drift
from the one in the shell library.

This gate reads the source files without compiling them (the shell needs
webkit2gtk, which the workspace test job does not have) and fails when:

  1. a `#[tauri::command]` function in commands.rs is not registered in
     `generate_handler!`;
  2. `generate_handler!` names a function commands.rs does not define;
  3. a command is defined twice or registered twice;
  4. a `#[tauri::command]` function is not `async`;
  5. an app root under `apps/*/src-tauri/src/` carries a second command list
     (a `generate_handler!` or a `#[tauri::command]` definition).

    python3 scripts/check-command-registry.py
    python3 scripts/check-command-registry.py --self-test
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMMANDS = ROOT / "crates" / "sb-shell-core" / "src" / "commands.rs"
HANDLERS = ROOT / "crates" / "sb-shell-core" / "src" / "lib.rs"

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
COMMAND_ATTR_RE = re.compile(r"#\[\s*tauri::command(?:\s*\([^)]*\))?\s*\]")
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


def registered_commands(handlers_text: str) -> tuple[list[str], list[str]]:
    """Return (registered names, malformed handler entries)."""
    names: list[str] = []
    bad: list[str] = []
    for body in HANDLER_RE.findall(strip_comments(handlers_text)):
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


def second_command_lists(app_sources: list[tuple[str, str]]) -> list[str]:
    """Report every app-root source that defines its own command or handler list."""
    errors: list[str] = []
    for relpath, text in app_sources:
        code = strip_comments(text)
        if COMMAND_ATTR_RE.search(code):
            errors.append(
                f"{relpath}: app root must not define its own #[tauri::command] "
                "(the command surface lives in crates/sb-shell-core/src/commands.rs)"
            )
        if HANDLER_RE.search(code):
            errors.append(
                f"{relpath}: app root must not carry its own generate_handler![...] list "
                "(the one handler list is crates/sb-shell-core/src/lib.rs)"
            )
    return errors


def check(
    commands_text: str,
    handlers_text: str,
    app_sources: list[tuple[str, str]] | None = None,
) -> list[str]:
    errors: list[str] = []
    defined = defined_commands(commands_text)
    registered, malformed = registered_commands(handlers_text)

    if not defined:
        errors.append("commands.rs: no #[tauri::command] function found")
    if not registered and not malformed:
        errors.append("sb-shell-core lib.rs: no generate_handler![...] list found")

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
            errors.append(f"sb-shell-core lib.rs: command {name} is registered twice")
        seen_registered.add(name)

    for name in sorted(seen):
        if name not in seen_registered:
            errors.append(
                f"sb-shell-core lib.rs: command {name} is defined in commands.rs "
                "but missing from generate_handler!"
            )
    for name in sorted(seen_registered):
        if name not in seen:
            errors.append(
                f"sb-shell-core lib.rs: command {name} is registered in "
                "generate_handler! but not defined in commands.rs"
            )
    for entry in malformed:
        errors.append(
            f"sb-shell-core lib.rs: generate_handler! entry {entry!r} is not a command path"
        )
    errors.extend(second_command_lists(app_sources or []))
    return errors


def app_root_sources(root: Path = ROOT) -> list[tuple[str, str]]:
    """Return (relative path, text) for every source file of every app root."""
    sources: list[tuple[str, str]] = []
    for src in sorted(root.glob("apps/*/src-tauri/src")):
        for path in sorted(src.glob("*.rs")):
            sources.append((path.relative_to(root).as_posix(), path.read_text(encoding="utf-8")))
    return sources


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
    handlers = """
tauri::generate_handler![
    commands::alpha,
    commands::beta,
]
"""
    app_root = """
//! The laptop app root. `#[tauri::command]` and generate_handler! live in
//! sb-shell-core, so this comment names them and must not trip the gate.
#[cfg(feature = "shell")]
pub fn run() {
    let context: tauri::Context<tauri::Wry> = tauri::generate_context!();
    let _ = sb_shell_core::run(context);
}
"""
    clean_roots = [("apps/laptop/src-tauri/src/lib.rs", app_root)]
    failures: list[str] = []
    if check(commands, handlers, clean_roots):
        failures.append("clean pair was rejected")

    missing = check(commands, "tauri::generate_handler![commands::alpha]", clean_roots)
    if not any("beta" in e and "missing from generate_handler" in e for e in missing):
        failures.append("a defined command missing from generate_handler! was not caught")

    phantom = check(
        commands,
        handlers.replace("commands::beta,", "commands::beta,\n    commands::ghost,"),
        clean_roots,
    )
    if not any("ghost" in e and "not defined" in e for e in phantom):
        failures.append("a handler entry with no command definition was not caught")

    duplicate = check(
        commands,
        handlers.replace("commands::alpha,", "commands::alpha,\n    commands::alpha,"),
        clean_roots,
    )
    if not any("alpha" in e and "registered twice" in e for e in duplicate):
        failures.append("a command registered twice was not caught")

    empty = check("//! no commands here\n", "tauri::generate_handler![]", clean_roots)
    if not any("no #[tauri::command]" in e for e in empty):
        failures.append("an empty commands.rs was not caught")

    malformed = check(
        commands,
        handlers.replace("commands::alpha,", "commands::alpha,\n    not a path,"),
        clean_roots,
    )
    if not any("not a command path" in e for e in malformed):
        failures.append("a malformed handler entry was not caught")

    commented = check(
        commands,
        handlers.replace("commands::beta,", "// commands::beta,"),
        clean_roots,
    )
    if not any("beta" in e and "missing from generate_handler" in e for e in commented):
        failures.append("a commented-out handler entry was counted as registered")

    sync = commands.replace(
        "#[tauri::command]\npub async fn alpha",
        "#[tauri::command]\npub fn alpha",
    )
    sync_errors = check(sync, handlers, clean_roots)
    if not any("alpha" in e and "not async" in e for e in sync_errors):
        failures.append("a synchronous #[tauri::command] function was not caught")

    second_list = check(
        commands,
        handlers,
        [(
            "apps/laptop/src-tauri/src/lib.rs",
            "pub fn run() {\n    tauri::generate_handler![commands::alpha];\n}\n",
        )],
    )
    if not any(
        "apps/laptop/src-tauri/src/lib.rs" in e and "own generate_handler!" in e
        for e in second_list
    ):
        failures.append("a second generate_handler! list in an app root was not caught")

    second_command = check(
        commands,
        handlers,
        [(
            "apps/phone/src-tauri/src/lib.rs",
            "#[tauri::command]\npub async fn extra() -> u8 { 0 }\n",
        )],
    )
    if not any(
        "apps/phone/src-tauri/src/lib.rs" in e and "#[tauri::command]" in e
        for e in second_command
    ):
        failures.append("a second #[tauri::command] in an app root was not caught")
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
        print(
            "PASS  check-command-registry --self-test: 9 planted faults caught, "
            "clean pair accepted"
        )
        return 0

    if not COMMANDS.is_file() or not HANDLERS.is_file():
        print(
            "FAIL  check-command-registry: missing source file "
            "(crates/sb-shell-core/src/commands.rs or crates/sb-shell-core/src/lib.rs)"
        )
        return 1
    commands_text = COMMANDS.read_text(encoding="utf-8")
    sources = app_root_sources()
    if not sources:
        print(
            "FAIL  check-command-registry: no app root under apps/*/src-tauri/src "
            "to check for a second command list"
        )
        return 1
    errors = check(
        commands_text,
        HANDLERS.read_text(encoding="utf-8"),
        sources,
    )
    if errors:
        for error in errors:
            print(f"FAIL  check-command-registry: {error}")
        return 1
    defined = defined_commands(commands_text)
    print(
        f"PASS  check-command-registry: all {len(defined)} #[tauri::command] functions "
        "are async and in generate_handler!; no app root carries a second command list"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
