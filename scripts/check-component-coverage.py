#!/usr/bin/env python3
"""Component coverage gate: contract <-> ui/src/components <-> code tokens (Q8 = a).

Reads the generated contract (docs/design-system/component-contract.json) and
checks:

  1. every contract codeName has a module ui/src/components/<CodeName>.ts
     (or .tsx/.js; *.test.ts is a test, not a module);
  2. every module in ui/src/components is in the contract;
  3. every token a component names - in the contract record or in the module
     source - exists in the code token set (tokens.generated.css + semantic.css);
  4. the pending baseline is a ratchet: a component may be listed in
     scripts/component-coverage-baseline.json while its UI card has not landed,
     but a baseline entry whose module now exists is a failure (remove it in the
     same commit), and a baseline entry that is not in the contract fails.

No Penpot access: pure repo read, safe for CI (Q7 = a).

    python3 scripts/check-component-coverage.py
    python3 scripts/check-component-coverage.py --self-test
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTRACT = ROOT / "docs" / "design-system" / "component-contract.json"
COMPONENTS = ROOT / "ui" / "src" / "components"
BASELINE = ROOT / "scripts" / "component-coverage-baseline.json"
THEME = ROOT / "ui" / "src" / "theme"

NAME_RE = re.compile(r"(--[a-z0-9]+(?:-[a-z0-9]+)*)\s*:")
VAR_RE = re.compile(r"--[a-z0-9]+(?:-[a-z0-9]+)*")


def token_set(theme_dir: Path) -> set[str]:
    names: set[str] = set()
    for filename in ("tokens.generated.css", "semantic.css"):
        path = theme_dir / filename
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
        names.update(NAME_RE.findall(text))
    return names


def dashed(name: str) -> str:
    return "--" + name.replace(".", "-")


def load_baseline(path: Path) -> dict[str, str]:
    if not path.is_file():
        return {}
    data = json.loads(path.read_text(encoding="utf-8"))
    pending = data.get("pending", data)
    if not isinstance(pending, dict):
        raise SystemExit(f"{path}: expected an object of codeName -> reason")
    return {str(k): str(v) for k, v in pending.items()}


def module_files(components_dir: Path) -> dict[str, Path]:
    modules: dict[str, Path] = {}
    if not components_dir.is_dir():
        return modules
    for path in sorted(components_dir.iterdir()):
        if not path.is_file():
            continue
        if path.suffix not in (".ts", ".tsx", ".js"):
            continue
        if path.name.endswith(".test.ts") or path.name.endswith(".test.tsx"):
            continue
        if path.name.endswith(".d.ts"):
            continue
        modules[path.stem] = path
    return modules


def check_tree(
    contract_path: Path,
    components_dir: Path,
    baseline_path: Path,
    tokens: set[str],
) -> tuple[list[str], dict[str, int]]:
    errors: list[str] = []
    contract = json.loads(contract_path.read_text(encoding="utf-8"))
    components = contract.get("components") or []
    code_names = [str(c.get("codeName", "")) for c in components]
    if len(code_names) != len(set(code_names)):
        errors.append("contract.json: duplicate codeName values")
    known = set(code_names)
    baseline = load_baseline(baseline_path)
    modules = module_files(components_dir)

    for code_name in sorted(known):
        module = modules.get(code_name)
        if module is None:
            if code_name not in baseline:
                errors.append(
                    f"{code_name}: contract component has no ui/src/components/{code_name}.ts "
                    "and is not in the pending baseline"
                )
        else:
            if code_name in baseline:
                errors.append(
                    f"{code_name}: module exists but the codeName is still in "
                    "component-coverage-baseline.json - remove the baseline entry"
                )
            text = module.read_text(encoding="utf-8", errors="replace")
            for token in sorted(set(VAR_RE.findall(text))):
                if token not in tokens:
                    errors.append(
                        f"{module.name}: references {token} which is not in the code token set"
                    )

    for code_name in sorted(set(modules) - known):
        errors.append(
            f"{modules[code_name].name}: component module is not a contract codeName"
        )
    for code_name in sorted(set(baseline) - known):
        errors.append(
            f"{code_name}: listed in component-coverage-baseline.json but not in the contract"
        )

    tokens_checked = 0
    for component in components:
        code_name = component.get("codeName", "?")
        for token_name in component.get("tokens") or []:
            tokens_checked += 1
            css_name = dashed(str(token_name))
            if css_name not in tokens:
                errors.append(
                    f"{code_name}: contract token {token_name} ({css_name}) is not in the code token set"
                )

    stats = {
        "contract": len(known),
        "modules": len(modules),
        "pending": len(baseline),
        "tokens": len(tokens),
        "tokens_checked": tokens_checked,
    }
    return errors, stats


def self_test() -> int:
    tmp = Path(tempfile.mkdtemp(prefix="sb-coverage-"))
    try:
        theme = tmp / "theme"
        theme.mkdir()
        (theme / "tokens.generated.css").write_text(
            ":root { --color-bg-surface: #161B22; }\n", encoding="utf-8"
        )
        (theme / "semantic.css").write_text(":root { --motion-fast: 120ms; }\n", encoding="utf-8")
        tokens = token_set(theme)
        comp_dir = tmp / "components"
        comp_dir.mkdir()
        (comp_dir / "Alpha.ts").write_text("export const css = 'var(--motion-fast)';\n", encoding="utf-8")
        contract = tmp / "contract.json"
        contract.write_text(
            json.dumps(
                {
                    "components": [
                        {"codeName": "Alpha", "tokens": ["color.bg.surface"]},
                        {"codeName": "Beta", "tokens": ["color.bg.surface"]},
                    ]
                }
            ),
            encoding="utf-8",
        )
        baseline = tmp / "baseline.json"
        baseline.write_text(json.dumps({"pending": {"Beta": "pending UI card"}}), encoding="utf-8")

        baseline_errs, _ = check_tree(contract, comp_dir, baseline, tokens)
        assert not baseline_errs, baseline_errs

        def run() -> list[str]:
            errs, _ = check_tree(contract, comp_dir, baseline, tokens)
            return errs

        def reset() -> None:
            for path in comp_dir.glob("*"):
                path.unlink()
            (comp_dir / "Alpha.ts").write_text(
                "export const css = 'var(--motion-fast)';\n", encoding="utf-8"
            )
            baseline.write_text(json.dumps({"pending": {"Beta": "pending UI card"}}), encoding="utf-8")
            contract.write_text(
                json.dumps(
                    {
                        "components": [
                            {"codeName": "Alpha", "tokens": ["color.bg.surface"]},
                            {"codeName": "Beta", "tokens": ["color.bg.surface"]},
                        ]
                    }
                ),
                encoding="utf-8",
            )

        def unknown_module() -> list[str]:
            reset()
            (comp_dir / "Gamma.ts").write_text("export {};\n", encoding="utf-8")
            return run()

        def missing_unbaselined() -> list[str]:
            reset()
            baseline.write_text(json.dumps({"pending": {}}), encoding="utf-8")
            return run()

        def stale_baseline() -> list[str]:
            reset()
            (comp_dir / "Beta.ts").write_text("export {};\n", encoding="utf-8")
            return run()

        def unknown_token_in_module() -> list[str]:
            reset()
            (comp_dir / "Alpha.ts").write_text(
                "export const css = 'var(--color-nope)';\n", encoding="utf-8"
            )
            return run()

        def contract_token_missing() -> list[str]:
            reset()
            contract.write_text(
                json.dumps(
                    {
                        "components": [
                            {"codeName": "Alpha", "tokens": ["color.nope"]},
                            {"codeName": "Beta", "tokens": ["color.bg.surface"]},
                        ]
                    }
                ),
                encoding="utf-8",
            )
            return run()

        cases = [
            ("module not in contract", unknown_module),
            ("contract component missing and not baselined", missing_unbaselined),
            ("stale baseline entry (module exists)", stale_baseline),
            ("module references unknown token", unknown_token_in_module),
            ("contract component names unknown token", contract_token_missing),
        ]
        caught = 0
        for label, probe in cases:
            errs = probe()
            if errs:
                caught += 1
                print(f"  caught: {label}")
            else:
                print(f"  MISSED: {label}", file=sys.stderr)
        print(f"component coverage self-test: {caught}/{len(cases)} planted violations caught")
        return 0 if caught == len(cases) else 1
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--contract", default=str(CONTRACT))
    ap.add_argument("--components", default=str(COMPONENTS))
    ap.add_argument("--baseline", default=str(BASELINE))
    args = ap.parse_args(argv)
    if args.self_test:
        return self_test()

    tokens = token_set(THEME)
    if not tokens:
        print("component coverage: FAIL — no code token set under ui/src/theme", file=sys.stderr)
        return 1
    errors, stats = check_tree(
        Path(args.contract), Path(args.components), Path(args.baseline), tokens
    )
    if errors:
        print(f"component coverage: FAIL ({len(errors)} problem(s))", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1
    print(
        "component coverage: PASS — "
        f"{stats['contract']} contract codeNames, {stats['modules']} component modules, "
        f"{stats['pending']} baselined pending, {stats['tokens_checked']} contract token "
        f"references checked against {stats['tokens']} code tokens"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
