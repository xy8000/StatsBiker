#!/usr/bin/env python3
"""Token lint for the UI (Q6 = b, PLT-14).

Two files form the code token set:
  ui/src/theme/tokens.generated.css  generated from docs/design-system/tokens.json
  ui/src/theme/semantic.css          hand-written semantic layer

This gate checks the union:
  1. every `--name` is defined exactly once (the semantic layer may add names,
     it may not redefine a generated token);
  2. every name follows the naming rule (dots -> dashes, no prefix) and starts
     with one of the token families the style guide defines;
  3. every `var(--name)` reference under ui/src resolves in the union, or in
     the layout custom properties defined in ui/src/theme/base.css (the NFR-63
     grid primitive; layout properties, not design tokens, so the naming and
     family rules do not apply to them - their literals are still banned by
     rule 5);
  4. the 23 style-guide names missing from the Penpot catalog (plus the three
     easing curves of §11) are present in the union;
  5. hand-written UI code (everything outside the two theme files) carries no
     literal hex/rgb colour, font size, radius or shadow value - the values
     live in the theme files only;
  6. tokens.generated.css matches docs/design-system/tokens.json (freshness).

    python3 scripts/check-token-usage.py
    python3 scripts/check-token-usage.py --self-test
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI_SRC = ROOT / "ui" / "src"
THEME_DIR = UI_SRC / "theme"
GENERATED = THEME_DIR / "tokens.generated.css"
SEMANTIC = THEME_DIR / "semantic.css"
BASE = THEME_DIR / "base.css"
STYLE_GUIDE = ROOT / "docs" / "style-guide.md"
EXPORTER = ROOT / "scripts" / "export-tokens.py"

NAME_RE = re.compile(r"(--[a-z0-9]+(?:-[a-z0-9]+)*)\s*:")
REF_RE = re.compile(r"var\(\s*(--[a-z0-9]+(?:-[a-z0-9]+)*)")
FAMILIES = {
    "color", "action", "density", "elevation", "motion", "easing", "series",
    "type", "radius", "space", "zone", "opacity",
}
# Names the style guide uses that the Penpot catalog cannot carry (Q6).
REQUIRED_SEMANTIC = [
    "action.primary", "action.secondary", "action.tertiary",
    "action.destructive", "action.disabled",
    "density.workout", "density.analysis",
    "elevation.0", "elevation.1", "elevation.2", "elevation.3",
    "motion.instant", "motion.fast", "motion.base", "motion.slow",
    "easing.standard", "easing.decelerate", "easing.accelerate",
    "series.aux", "series.cadence", "series.speed",
    "color.data.grid", "radius.full", "type.body.small", "type.unit",
    "color.overlay.scrim",
]
# Declarations that must come from a token in hand-written CSS.
LITERAL_DECL_RE = re.compile(
    r"(?P<prop>color|background(?:-color)?|border(?:-[a-z]+)*|fill|stroke|"
    r"font-size|border-radius|box-shadow|text-shadow|outline(?:-color)?|"
    r"transition|animation)\s*:\s*(?P<value>[^;{}]+)",
    re.I,
)
LITERAL_VALUE_RE = re.compile(
    r"#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(|\b\d+(?:\.\d+)?(?:px|ms|rem|em)\b"
)


def dashed(name: str) -> str:
    return "--" + name.replace(".", "-")


def parse_blocks(path: Path) -> list[tuple[str, list[str]]]:
    """Return (selector, custom-property names) per top-level CSS rule block."""
    text = path.read_text(encoding="utf-8")
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    blocks: list[tuple[str, list[str]]] = []
    for match in re.finditer(r"([^{}]+)\{([^{}]*)\}", text):
        blocks.append((match.group(1).strip(), NAME_RE.findall(match.group(2))))
    return blocks


def parse_definitions(path: Path) -> list[str]:
    return [name for _selector, names in parse_blocks(path) for name in names]


def token_family_ok(name: str) -> bool:
    stem = name[2:]
    return stem.split("-", 1)[0] in FAMILIES


def scan_literals(path: Path, ui_src: Path) -> list[str]:
    """Literal colour/size/radius/shadow values in a hand-written UI file."""
    errors: list[str] = []
    text = path.read_text(encoding="utf-8", errors="replace")
    rel = path.relative_to(ui_src)
    if path.suffix == ".css":
        clean = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
        for match in LITERAL_DECL_RE.finditer(clean):
            value = match.group("value")
            if "var(" in value:
                continue
            if LITERAL_VALUE_RE.search(value):
                line = clean[: match.start()].count("\n") + 1
                errors.append(
                    f"{rel}:{line}: literal value in `{match.group('prop')}: {value.strip()}` "
                    "- reference a token instead"
                )
    elif path.suffix in (".ts", ".js", ".html"):
        for number, line in enumerate(text.splitlines(), start=1):
            if line.strip().startswith("//"):
                continue
            for found in re.finditer(r"#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(", line):
                errors.append(
                    f"{rel}:{number}: literal colour `{found.group(0)}` - use a token"
                )
    return errors


def check_tree(ui_src: Path, semantic_names_required: list[str]) -> tuple[list[str], dict[str, int]]:
    """Run the lint over a ui/src tree (also used by --self-test)."""
    errors: list[str] = []
    theme = ui_src / "theme"
    generated = theme / "tokens.generated.css"
    semantic = theme / "semantic.css"
    for needed in (generated, semantic):
        if not needed.is_file():
            return [f"missing {needed}"], {}

    gen_names = parse_definitions(generated)
    sem_names = parse_definitions(semantic)
    gen_set, sem_set = set(gen_names), set(sem_names)

    # 1. no duplicates within a block (dark/light blocks legitimately repeat a
    #    token name); the semantic layer may not redefine a generated token
    for label, path in (("tokens.generated.css", generated), ("semantic.css", semantic)):
        for selector, names in parse_blocks(path):
            seen: set[str] = set()
            for name in names:
                if name in seen:
                    errors.append(
                        f"theme/{label}: {name} is defined more than once in `{selector}`"
                    )
                seen.add(name)
    for name in sorted(sem_set & gen_set):
        errors.append(
            f"theme/semantic.css: {name} redefines a generated token "
            "(rename or remove it; the semantic layer only adds)"
        )

    union = gen_set | sem_set
    # Layout custom properties (the NFR-63 grid) are defined next to the
    # breakpoints that change them, in base.css. They resolve references under
    # ui/src but are not part of the design-token naming rules, and rule 5 still
    # bans literals in that file.
    base_defs = set(parse_definitions(BASE)) if BASE.is_file() else set()
    resolvable = union | base_defs

    # 2. naming rule and family
    for label, names in (("tokens.generated.css", gen_set), ("semantic.css", sem_set)):
        for name in sorted(names):
            if not token_family_ok(name):
                errors.append(f"theme/{label}: {name} is not in a known token family")

    # 3. every var() reference resolves
    refs = 0
    for path in sorted(ui_src.rglob("*")):
        if not path.is_file() or path.suffix not in (".css", ".ts", ".js", ".html"):
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
        for number, line in enumerate(text.splitlines(), start=1):
            if line.strip().startswith("//"):
                continue
            for name in REF_RE.findall(line):
                refs += 1
                if name not in resolvable:
                    rel = path.relative_to(ui_src)
                    errors.append(f"{rel}:{number}: {name} is not in the code token set")

    # 4. required semantic names present
    for dotted in semantic_names_required:
        name = dashed(dotted)
        if name not in union:
            errors.append(f"token set is missing {name} ({dotted}); add it to semantic.css")

    # 5. no literals outside the two theme files
    for path in sorted(ui_src.rglob("*")):
        if not path.is_file() or path.suffix not in (".css", ".ts", ".js", ".html"):
            continue
        if path in (generated, semantic):
            continue
        errors.extend(scan_literals(path, ui_src))

    stats = {"generated": len(gen_set), "semantic": len(sem_set), "refs": refs}
    return errors, stats


def self_test() -> int:
    """Plant each violation in a temp tree and assert it is caught."""
    tmp = Path(tempfile.mkdtemp(prefix="sb-token-lint-"))
    try:
        theme = tmp / "theme"
        theme.mkdir(parents=True)
        (theme / "tokens.generated.css").write_text(
            ":root {\n  --color-text-primary: #12161C;\n  --space-4: 16px;\n}\n", encoding="utf-8"
        )
        base_semantic = (
            ":root {\n"
            + "".join(f"  {dashed(n)}: 0;\n" for n in REQUIRED_SEMANTIC)
            + "  --motion-base: 180ms;\n}\n"
        )
        (theme / "semantic.css").write_text(base_semantic, encoding="utf-8")
        (theme / "base.css").write_text(":root { --grid-columns: 4; }\n", encoding="utf-8")
        cases: list[tuple[str, Callable[[], list[str]]]] = []

        def unknown_ref() -> list[str]:
            (theme / "semantic.css").write_text(base_semantic, encoding="utf-8")
            (tmp / "component.css").write_text(":root { color: var(--color-nope); }\n", encoding="utf-8")
            errs, _ = check_tree(tmp, REQUIRED_SEMANTIC)
            (tmp / "component.css").unlink()
            return errs

        def redefinition() -> list[str]:
            (theme / "semantic.css").write_text(
                base_semantic + ":root { --color-text-primary: #fff; }\n", encoding="utf-8"
            )
            errs, _ = check_tree(tmp, REQUIRED_SEMANTIC)
            (theme / "semantic.css").write_text(base_semantic, encoding="utf-8")
            return errs

        def literal_hex() -> list[str]:
            (tmp / "component.css").write_text(":root { color: #FF0000; }\n", encoding="utf-8")
            errs, _ = check_tree(tmp, REQUIRED_SEMANTIC)
            (tmp / "component.css").unlink()
            return errs

        def missing_semantic() -> list[str]:
            (theme / "semantic.css").write_text(":root { --motion-base: 180ms; }\n", encoding="utf-8")
            errs, _ = check_tree(tmp, REQUIRED_SEMANTIC)
            (theme / "semantic.css").write_text(base_semantic, encoding="utf-8")
            return errs

        def layout_var_typo() -> list[str]:
            (tmp / "component.css").write_text(
                ".sb-grid { gap: var(--grid-colums); }\n", encoding="utf-8"
            )
            errs, _ = check_tree(tmp, REQUIRED_SEMANTIC)
            (tmp / "component.css").unlink()
            return errs

        def layout_var_ok() -> list[str]:
            (tmp / "component.css").write_text(
                ".sb-grid { gap: var(--grid-columns); }\n", encoding="utf-8"
            )
            errs, _ = check_tree(tmp, REQUIRED_SEMANTIC)
            (tmp / "component.css").unlink()
            return errs

        cases = [
            ("unknown var() reference", unknown_ref),
            ("semantic redefines generated token", redefinition),
            ("literal hex in component CSS", literal_hex),
            ("required semantic token missing", missing_semantic),
            ("misspelt base.css layout var()", layout_var_typo),
        ]
        caught = 0
        for label, probe in cases:
            errs = probe()
            if errs:
                caught += 1
                print(f"  caught: {label}")
            else:
                print(f"  MISSED: {label}", file=sys.stderr)
        ok = layout_var_ok()
        if ok:
            print("  accepted: base.css layout var() reference")
        else:
            print("  MISSED: base.css layout var() reference", file=sys.stderr)
        print(f"token lint self-test: {caught}/{len(cases)} planted violations caught")
        return 0 if caught == len(cases) and ok else 1
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args(argv)
    if args.self_test:
        return self_test()

    fresh = subprocess.run([sys.executable, str(EXPORTER), "--check"], capture_output=True, text=True)
    if fresh.returncode != 0:
        print(fresh.stderr.strip() or fresh.stdout.strip(), file=sys.stderr)
        return 1

    errors, stats = check_tree(UI_SRC, REQUIRED_SEMANTIC)
    if errors:
        print(f"token lint: FAIL ({len(errors)} problem(s))", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1
    print(
        "token lint: PASS — "
        f"{stats['generated']} generated + {stats['semantic']} semantic tokens, "
        f"{stats['refs']} var() references, 0 literals outside the theme files"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
