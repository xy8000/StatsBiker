#!/usr/bin/env python3
"""Export docs/design-system/tokens.json to ui/src/theme/tokens.generated.css.

The token catalog is the Penpot V01.1 export (Q6 = b, generated layer); the
hand-written semantic layer lives beside it in ui/src/theme/semantic.css and is
never touched by this generator. The union of both files is the code token set
that scripts/check-token-usage.py validates.

    python3 scripts/export-tokens.py            # write tokens.generated.css
    python3 scripts/export-tokens.py --check    # fail if the committed file is stale
    python3 scripts/export-tokens.py --out PATH

Naming (docs/project-structure.md §7): token name, dots -> dashes, no prefix.
`color.text.primary` -> `--color-text-primary`; `space.4` -> `--space-4`.

Renames applied on the way out (Q6 = b):
  scrim -> color.overlay.scrim
The Penpot catalog ships the dialog backdrop as `scrim` (#000000) plus
`opacity.scrim`; the style guide names it `color.overlay.scrim` and requires an
rgba colour. The exporter composes the two catalog entries into the rgba value
so the code-facing token has the style-guide name and is usable as-is.

Unit types: fontSizes, spacing and borderRadius carry bare numbers in Penpot;
CSS needs a unit, so they are emitted with `px` (0 stays 0). Values of type
color and opacity are emitted verbatim.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOKENS_FILE = ROOT / "docs" / "design-system" / "tokens.json"
OUT_FILE = ROOT / "ui" / "src" / "theme" / "tokens.generated.css"

# Catalog name -> code-facing token name (dots kept here, dashed on output).
RENAMES = {"scrim": "color.overlay.scrim"}

# Token types whose authored value is a bare number of CSS pixels.
PX_TYPES = {"fontSizes", "spacing", "borderRadius"}
THEME_ATTR = {"Dark": "dark", "Light": "light"}


def load_catalog(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def token_types(catalog: dict) -> dict[str, str]:
    """Name -> Penpot token type from every set (theme sets win over core)."""
    types: dict[str, str] = {}
    for set_name in ("zone", "core", "theme.dark", "theme.light"):
        block = (catalog.get("sets") or {}).get(set_name) or {}
        for name, tok in (block.get("tokens") or {}).items():
            types[name] = tok.get("type", "")
    return types


def dashed(name: str) -> str:
    return "--" + name.replace(".", "-")


def format_value(name: str, type_name: str, value: str) -> str:
    if name == "scrim":
        return value
    if type_name in PX_TYPES:
        try:
            if float(value) == 0:
                return "0"
        except ValueError:
            pass
        return f"{value}px"
    return value


def theme_tokens(catalog: dict, theme: str, types: dict[str, str]) -> dict[str, str]:
    resolved = (catalog.get("resolved") or {}).get(theme)
    if not isinstance(resolved, dict):
        raise SystemExit(f"tokens.json has no resolved view for theme {theme!r}")
    opacity = resolved.get("opacity.scrim", "")
    out: dict[str, str] = {}
    for name, value in resolved.items():
        out_name: str = RENAMES.get(name) or name
        if name == "scrim":
            hex_colour = value.lstrip("#")
            if len(hex_colour) == 6:
                r, g, b = (int(hex_colour[i : i + 2], 16) for i in (0, 2, 4))
                value = f"rgba({r}, {g}, {b}, {float(opacity):.2f})"
        type_name = types.get(name, "")
        out[out_name] = format_value(name, type_name, value)
    return out


def render(catalog: dict) -> str:
    types = token_types(catalog)
    themes = [t.get("name") for t in (catalog.get("themes") or [])]
    if not themes:
        raise SystemExit("tokens.json has no themes")
    by_theme = {theme: theme_tokens(catalog, theme, types) for theme in themes}

    lines = [
        "/* Generated file - do not edit by hand.",
        " * Source: docs/design-system/tokens.json"
        f" (Penpot {catalog.get('file', '?')}, generated {catalog.get('generatedAt', '?')})",
        " * Regenerate: python3 scripts/export-tokens.py",
        " * Layer: generated Penpot catalog only; semantic additions live in semantic.css.",
        " * Naming: dots -> dashes, no prefix (docs/project-structure.md section 7).",
        " */",
        "",
    ]
    for index, theme in enumerate(themes):
        attr = THEME_ATTR.get(theme, theme.lower())
        tokens = by_theme[theme]
        if index == 0:
            lines.append(":root,")
        lines.append(f'[data-theme="{attr}"] {{')
        for name in sorted(tokens):
            lines.append(f"  {dashed(name)}: {tokens[name]};")
        lines.append("}")
        lines.append("")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--tokens", default=str(TOKENS_FILE), help="tokens.json path")
    ap.add_argument("--out", default=str(OUT_FILE), help="output CSS path")
    ap.add_argument("--check", action="store_true", help="do not write; fail on difference")
    args = ap.parse_args(argv)

    tokens_path = Path(args.tokens)
    if not tokens_path.is_file():
        print(f"missing {tokens_path}", file=sys.stderr)
        return 2
    catalog = load_catalog(tokens_path)
    rendered = render(catalog)
    out_path = Path(args.out)

    if args.check:
        if not out_path.is_file():
            print(f"STALE {out_path}: missing; run python3 scripts/export-tokens.py", file=sys.stderr)
            return 1
        current = out_path.read_text(encoding="utf-8")
        if current != rendered:
            print(
                f"STALE {out_path}: differs from docs/design-system/tokens.json; "
                "run python3 scripts/export-tokens.py",
                file=sys.stderr,
            )
            return 1
        count = len(catalog.get("resolved", {}).get("Dark", {}))
        print(f"OK {out_path.relative_to(ROOT)} matches tokens.json ({count} tokens per theme)")
        return 0

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(rendered, encoding="utf-8")
    count = len(catalog.get("resolved", {}).get("Dark", {}))
    print(f"wrote {out_path.relative_to(ROOT) if out_path.is_relative_to(ROOT) else out_path} ({count} tokens per theme)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
