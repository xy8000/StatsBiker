#!/usr/bin/env python3
"""Coverage gate: 80 % line coverage enforced inside GitHub Actions (no service).

Reads one or more LCOV reports (rust: `cargo llvm-cov --workspace --lcov`,
ui: `npm run coverage` -> `ui/coverage/lcov.info`), sums the `LH` / `LF` line
records per file set and for the total, lists the worst files so a gap is
actionable, and exits non-zero when the total line coverage is below the
minimum (default 80.0 %, `--min 80`).

The gate is this script in the `coverage` job of .github/workflows/ci.yml: no
external service decides pass/fail. (Coveralls receives the same lcov reports
afterwards for reporting only; the rejected gating routes were PR #128 Codecov
and PR #129 SonarCloud coverage.)

Rules (explicit and minimal):

  - `SF:` paths are normalized to repo-relative paths. Rust records must live
    under `crates/` or `apps/`; UI records under `ui/src/` (a `src/...` path
    written relative to `ui/` by Vitest is re-rooted to `ui/src/...`). Every
    other `SF:` (cargo registry, rustup toolchain sources, ...) is ignored.
  - Generated files are excluded: `ui/src/ipc.generated.ts`,
    `ui/src/version.generated.ts` and `ui/src/theme/*.generated.css`. Nothing
    else is excluded — no product code, no test code.

    python3 scripts/check-coverage.py lcov-rust.info ui/coverage/lcov.info
    python3 scripts/check-coverage.py --min 80 lcov-rust.info ui/coverage/lcov.info
    python3 scripts/check-coverage.py --self-test
"""
from __future__ import annotations

import argparse
import re
import sys
import tempfile
from dataclasses import dataclass, field
from decimal import Decimal, InvalidOperation
from fractions import Fraction
from pathlib import Path

DEFAULT_MIN = "80"
WORST_FILES = 10
GROUP_ORDER = ("rust", "ui")

# Operator rule (2026-12-27): the domain (crates/sb-domain) is tested with
# **domain tests only** — its own unit tests, no adapter, no fake port of
# another crate — and that test set alone must reach 95 % line coverage.
# `.github/workflows/ci.yml` runs `cargo llvm-cov -p sb-domain --lcov` and this
# gate with `--domain-min 95`; a report carrying any file outside the domain
# crate is refused, so the workspace lcov can never stand in for it.
DOMAIN_ROOT = "crates/sb-domain/"
DEFAULT_DOMAIN_MIN = "95"

# Explicit, minimal exclusions: generated files only, never product code.
EXCLUDED_GENERATED = (
    "ui/src/ipc.generated.ts",
    "ui/src/version.generated.ts",
)
GENERATED_CSS_RE = re.compile(r"^ui/src/theme/[^/]+\.generated\.css$")


class CoverageError(Exception):
    """A missing or unreadable LCOV input."""


@dataclass
class FileCoverage:
    path: str
    hits: int
    lines: int

    @property
    def group(self) -> str:
        return "ui" if self.path.startswith("ui/src/") else "rust"

    @property
    def ratio(self) -> Fraction:
        return Fraction(self.hits, self.lines)


@dataclass
class Totals:
    hits: int = 0
    lines: int = 0


@dataclass
class Coverage:
    files: dict[str, FileCoverage] = field(default_factory=dict)
    ignored_outside: int = 0
    ignored_excluded: int = 0
    records: int = 0


def _classify(path: str) -> tuple[str, str] | None:
    """Return (group, repo-relative path) for a source path, or None outside roots."""
    for prefix, group in (("ui/src/", "ui"), ("crates/", "rust"), ("apps/", "rust")):
        if path.startswith(prefix):
            return group, path
    # Absolute paths (cargo-llvm-cov writes /home/runner/work/.../crates/...).
    for prefix, group in (("/ui/src/", "ui"), ("/crates/", "rust"), ("/apps/", "rust")):
        idx = path.find(prefix)
        if idx != -1:
            return group, path[idx + 1:]
    return None


def normalize_source(raw: str) -> tuple[str, str] | None:
    """Normalize an `SF:` path. Returns (kind, key); kind is rust/ui/excluded, or None to ignore."""
    path = raw.strip().replace("\\", "/")
    if not path:
        return None
    # Vitest can write paths relative to ui/ (`SF:src/app.ts`); the gate keys the
    # UI set on repo-relative `ui/src/...`.
    if path.startswith("src/"):
        path = "ui/" + path
    found = _classify(path)
    if found is None:
        return None
    group, key = found
    if key in EXCLUDED_GENERATED or GENERATED_CSS_RE.match(key):
        return "excluded", key
    return group, key


def _parse_int(value: str, what: str, source: str) -> int:
    try:
        return int(value.strip())
    except ValueError as error:
        raise CoverageError(f"{source}: bad {what} value {value!r}") from error


def parse_lcov(paths: list[str]) -> Coverage:
    """Parse LCOV files and aggregate LH/LF per normalized source file."""
    cov = Coverage()
    for path in paths:
        file_path = Path(path)
        if not file_path.is_file():
            raise CoverageError(f"lcov file not found: {path}")
        try:
            text = file_path.read_text(encoding="utf-8", errors="replace")
        except OSError as error:
            raise CoverageError(f"cannot read lcov file {path}: {error}") from error

        current: tuple[str, str] | None = None
        lh: int | None = None
        lf: int | None = None
        da_total = 0
        da_hit = 0

        def commit() -> None:
            nonlocal current, lh, lf, da_total, da_hit
            if current is not None:
                cov.records += 1
                kind, key = current
                if kind == "out":
                    cov.ignored_outside += 1
                elif kind == "excluded":
                    cov.ignored_excluded += 1
                else:
                    if lf is None:
                        total, hits = da_total, da_hit
                    else:
                        total, hits = lf, lh if lh is not None else 0
                    if total > 0:
                        cov.files[key] = FileCoverage(key, hits, total)
            current = None
            lh = None
            lf = None
            da_total = 0
            da_hit = 0

        for raw_line in text.splitlines():
            line = raw_line.strip()
            if line.startswith("SF:"):
                # A new record without a closing end_of_record: commit the old one.
                commit()
                normalized = normalize_source(line[3:])
                current = normalized if normalized is not None else ("out", "")
            elif line == "end_of_record":
                commit()
            elif current is not None and current[0] != "out":
                if line.startswith("LH:"):
                    lh = _parse_int(line[3:], "LH", str(file_path))
                elif line.startswith("LF:"):
                    lf = _parse_int(line[3:], "LF", str(file_path))
                elif line.startswith("DA:"):
                    parts = line[3:].split(",")
                    if len(parts) >= 2:
                        count = _parse_int(parts[1], "DA count", str(file_path))
                        da_total += 1
                        if count > 0:
                            da_hit += 1
        commit()
    return cov


def percent_text(hits: int, lines: int) -> str:
    """Two-decimal percentage rounded down, so 79.999 never prints as 80.00."""
    if lines <= 0:
        return "n/a"
    hundredths = (hits * 10000) // lines
    return f"{hundredths // 100}.{hundredths % 100:02d} %"


def min_text(min_pct: Decimal) -> str:
    normalized = min_pct.normalize()
    plain = format(normalized, "f")
    return f"{plain} %"


def summarize(cov: Coverage) -> tuple[dict[str, Totals], Totals, list[FileCoverage]]:
    group_totals = {group: Totals() for group in GROUP_ORDER}
    total = Totals()
    files = sorted(cov.files.values(), key=lambda f: (f.ratio, -f.lines, f.path))
    for item in files:
        bucket = group_totals.setdefault(item.group, Totals())
        bucket.hits += item.hits
        bucket.lines += item.lines
        total.hits += item.hits
        total.lines += item.lines
    return group_totals, total, files


def evaluate(cov: Coverage, min_pct: Decimal) -> tuple[bool, list[str]]:
    group_totals, total, files = summarize(cov)
    out: list[str] = ["coverage by file set (line coverage, LH/LF sums):"]

    if total.lines == 0:
        out.append(
            f"FAIL  coverage gate: no line-coverage records under crates/, apps/ or ui/src/ "
            f"({cov.records} record(s) seen, {cov.ignored_outside} outside the listed roots, "
            f"{cov.ignored_excluded} generated files excluded)"
        )
        return False, out

    for group in GROUP_ORDER:
        bucket = group_totals.get(group, Totals())
        if bucket.lines > 0:
            out.append(
                f"  {group:<6} {bucket.hits:>8} / {bucket.lines:<8} {percent_text(bucket.hits, bucket.lines)}"
            )
    out.append(
        f"  {'total':<6} {total.hits:>8} / {total.lines:<8} {percent_text(total.hits, total.lines)}"
    )
    if cov.ignored_excluded:
        out.append(f"  (excluded {cov.ignored_excluded} generated file record(s))")
    if cov.ignored_outside:
        out.append(f"  (ignored {cov.ignored_outside} record(s) outside crates/, apps/ and ui/src/)")

    out.append("")
    out.append(f"worst files (lowest line coverage, top {WORST_FILES}):")
    for rank, item in enumerate(files[:WORST_FILES], start=1):
        out.append(
            f"  {rank:>2}. {percent_text(item.hits, item.lines):>8}  "
            f"{item.hits:>6} / {item.lines:<6}  {item.path}"
        )

    passed = Decimal(total.hits) * 100 >= min_pct * total.lines
    verdict = "PASS" if passed else "FAIL"
    relation = ">=" if passed else "<"
    out.append("")
    out.append(
        f"{verdict}  coverage gate: {percent_text(total.hits, total.lines)} line coverage "
        f"{relation} {min_text(min_pct)} minimum"
    )
    return passed, out


def evaluate_domain(cov: Coverage, min_pct: Decimal) -> tuple[bool, list[str]]:
    """Domain-only gate: the lcov must hold crates/sb-domain/ files and nothing else."""
    files = sorted(cov.files.values(), key=lambda f: (f.ratio, -f.lines, f.path))
    outside = [item.path for item in files if not item.path.startswith(DOMAIN_ROOT)]
    out: list[str] = ["domain coverage (crates/sb-domain, domain tests only):"]
    if outside:
        out.append(
            f"FAIL  domain coverage gate: the report carries {len(outside)} file(s) outside "
            f"{DOMAIN_ROOT} (e.g. {outside[0]}) — pass the lcov of "
            f"`cargo llvm-cov -p sb-domain --lcov`, never the workspace report"
        )
        return False, out
    total = Totals()
    for item in files:
        total.hits += item.hits
        total.lines += item.lines
    if total.lines == 0:
        out.append(f"FAIL  domain coverage gate: no line-coverage records under {DOMAIN_ROOT}")
        return False, out
    out.append(f"  {'domain':<6} {total.hits:>8} / {total.lines:<8} {percent_text(total.hits, total.lines)}")
    out.append("")
    out.append(f"worst domain files (lowest line coverage, top {WORST_FILES}):")
    for rank, item in enumerate(files[:WORST_FILES], start=1):
        out.append(
            f"  {rank:>2}. {percent_text(item.hits, item.lines):>8}  "
            f"{item.hits:>6} / {item.lines:<6}  {item.path}"
        )
    passed = Decimal(total.hits) * 100 >= min_pct * total.lines
    out.append("")
    out.append(
        f"{'PASS' if passed else 'FAIL'}  domain coverage gate: "
        f"{percent_text(total.hits, total.lines)} line coverage "
        f"{'>=' if passed else '<'} {min_text(min_pct)} minimum (crates/sb-domain, domain tests only)"
    )
    return passed, out


def lcov_text(records: list[tuple[str, int, int]]) -> str:
    blocks = []
    for sf, lh, lf in records:
        blocks.append(f"TN:\nSF:{sf}\nDA:1,1\nLH:{lh}\nLF:{lf}\nend_of_record")
    return "\n".join(blocks) + "\n"


def self_test() -> int:
    failures: list[str] = []
    clean = 0
    faults = 0
    counter = 0

    with tempfile.TemporaryDirectory(prefix="sb-check-coverage-") as tmp_name:
        tmp = Path(tmp_name)

        def run(inputs: list[list[tuple[str, int, int]]], min_pct: str = "80") -> tuple[bool | None, str]:
            nonlocal counter
            counter += 1
            paths = []
            for index, records in enumerate(inputs):
                fixture = tmp / f"lcov-{counter}-{index}.info"
                fixture.write_text(lcov_text(records), encoding="utf-8")
                paths.append(str(fixture))
            try:
                cov = parse_lcov(paths)
            except CoverageError as error:
                return None, str(error)
            passed, lines = evaluate(cov, Decimal(min_pct))
            return passed, "\n".join(lines)

        def case(label: str, ok: bool, detail: str) -> None:
            if not ok:
                failures.append(f"{label}: {detail}")

        # --- clean fixtures: the gate passes ---------------------------------
        clean += 1
        ok, text = run([[("crates/sb-domain/src/lib.rs", 80, 100)], [("ui/src/app.ts", 80, 100)]])
        case(
            "80.0 % total passes",
            ok is True
            and "PASS  coverage gate: 80.00 % line coverage >= 80 % minimum" in text
            and "rust" in text
            and "ui" in text,
            text,
        )

        clean += 1
        ok, text = run(
            [
                [
                    ("crates/sb-domain/src/lib.rs", 80, 100),
                    ("/opt/data/.cargo/registry/src/index/index/src/lib.rs", 0, 4000),
                    ("/rustc/1234/library/core/src/lib.rs", 0, 900),
                    ("/home/runner/work/StatsBiker/StatsBiker/target/debug/build/out.rs", 0, 500),
                ]
            ]
        )
        case(
            "files outside crates/, apps/ and ui/src/ are ignored",
            ok is True and "80.00 %" in text and "registry" not in text and "80 / 100" in text,
            text,
        )

        clean += 1
        ok, text = run(
            [
                [
                    ("ui/src/app.ts", 80, 100),
                    ("ui/src/ipc.generated.ts", 0, 500),
                    ("ui/src/version.generated.ts", 0, 300),
                    ("ui/src/theme/tokens.generated.css", 0, 200),
                ]
            ]
        )
        case(
            "generated files are excluded (ipc, version, theme/*.generated.css)",
            ok is True and "80 / 100" in text and "excluded 3" in text,
            text,
        )

        clean += 1
        ok, text = run([[("src/app.ts", 80, 100)]])
        case(
            "Vitest `src/...` paths are re-rooted to ui/src/...",
            ok is True and "ui/src/app.ts" in text and "80.00 %" in text,
            text,
        )

        clean += 1
        ok, text = run(
            [
                [
                    ("/home/runner/work/StatsBiker/StatsBiker/crates/sb-domain/src/x.rs", 80, 100),
                    ("/home/runner/work/StatsBiker/StatsBiker/apps/laptop/src-tauri/src/y.rs", 80, 100),
                ]
            ]
        )
        case(
            "absolute runner paths for crates/ and apps/ form the rust set",
            ok is True
            and "crates/sb-domain/src/x.rs" in text
            and "apps/laptop/src-tauri/src/y.rs" in text
            and "160 / 200" in text
            and "80.00 %" in text,
            text,
        )

        clean += 1
        ok, text = run([[("crates/a/src/lib.rs", 950, 1000)]], min_pct="90")
        case(
            "--min 90 passes at 95 %",
            ok is True and "95.00 % line coverage >= 90 % minimum" in text,
            text,
        )

        clean += 1
        ok, text = run([[("crates/a/src/lib.rs", 10, 10)]])
        case("100 % file passes", ok is True and "100.00 %" in text, text)

        # --- planted faults: the gate fails ----------------------------------
        faults += 1
        ok, text = run([[("crates/a/src/lib.rs", 799, 1000)]])
        case(
            "79.9 % fails",
            ok is False and "FAIL  coverage gate: 79.90 %" in text and "< 80 % minimum" in text,
            text,
        )

        faults += 1
        ok, text = run(
            [[("crates/a/src/ok.rs", 100, 100), ("ui/src/app.ts", 0, 100)]]
        )
        case(
            "one uncovered file pulls the total under the gate",
            ok is False and "50.00 %" in text and "worst files" in text,
            text,
        )

        faults += 1
        ok, text = run(
            [[("ui/src/app.ts", 80, 100), ("ui/src/theme/semantic.css", 0, 100)]]
        )
        case(
            "non-generated CSS is product code and stays in scope",
            ok is False and "40.00 %" in text,
            text,
        )

        faults += 1
        ok, text = run([[("crates/a/src/lib.rs", 850, 1000)]], min_pct="90")
        case(
            "--min 90 fails at 85 %",
            ok is False and "85.00 % line coverage < 90 % minimum" in text,
            text,
        )

        faults += 1
        ok, text = run([[("/opt/data/.cargo/registry/src/index/index/src/lib.rs", 0, 100)]])
        case(
            "no records under the listed roots fails (no division by zero)",
            ok is False and "no line-coverage records" in text,
            text,
        )

        faults += 1
        try:
            parse_lcov([str(tmp / "missing-lcov.info")])
            case("missing lcov file raises", False, "no error raised")
        except CoverageError as error:
            case("missing lcov file raises", "lcov file not found" in str(error), str(error))

        faults += 1
        ok, text = run(
            [
                [
                    ("crates/a/src/bad.rs", 20, 100),
                    ("ui/src/mid.ts", 50, 100),
                    ("crates/a/src/good.rs", 90, 100),
                ]
            ]
        )
        worst_order = (
            "crates/a/src/bad.rs" in text
            and "ui/src/mid.ts" in text
            and "crates/a/src/good.rs" in text
            and text.index("crates/a/src/bad.rs")
            < text.index("ui/src/mid.ts")
            < text.index("crates/a/src/good.rs")
        )
        case("worst files are listed lowest coverage first", ok is False and worst_order, text)

        faults += 1
        ok, text = run([[("crates/a/src/lib.rs", 7999, 10000)]])
        case(
            "79.99 % fails and prints 79.99 % (never rounded up to 80.00)",
            ok is False and "79.99 %" in text and "80.00 % line coverage" not in text,
            text,
        )

        # --- domain-only gate (--domain-min, operator rule 2026-12-27) --------
        def run_domain(records: list[tuple[str, int, int]], min_pct: str = "95") -> tuple[bool, str]:
            nonlocal counter
            counter += 1
            fixture = tmp / f"lcov-{counter}.info"
            fixture.write_text(lcov_text(records), encoding="utf-8")
            cov = parse_lcov([str(fixture)])
            passed, lines = evaluate_domain(cov, Decimal(min_pct))
            return passed, "\n".join(lines)

        clean += 1
        ok, text = run_domain([("crates/sb-domain/src/reconnect.rs", 950, 1000)])
        case(
            "domain 95.00 % passes",
            ok is True and "PASS  domain coverage gate: 95.00 %" in text and "domain tests only" in text,
            text,
        )

        faults += 1
        ok, text = run_domain([("crates/sb-domain/src/reconnect.rs", 9499, 10000)])
        case(
            "domain 94.99 % fails and prints 94.99 %",
            ok is False and "94.99 %" in text and "95.00 % line coverage" not in text,
            text,
        )

        faults += 1
        ok, text = run_domain(
            [
                ("crates/sb-domain/src/reconnect.rs", 100, 100),
                ("crates/sb-app/src/flow.rs", 100, 100),
            ]
        )
        case(
            "domain gate refuses a report carrying files outside crates/sb-domain/",
            ok is False and "outside crates/sb-domain/" in text and "crates/sb-app/src/flow.rs" in text,
            text,
        )

        faults += 1
        ok, text = run_domain([])
        case("domain gate refuses an empty report", ok is False and "no line-coverage records" in text, text)

    if failures:
        for failure in failures:
            print(f"FAIL  check-coverage --self-test: {failure}")
        return 1
    print(
        f"PASS  check-coverage --self-test: {faults} planted faults caught, "
        f"{clean} clean fixtures accepted"
    )
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="80 % line coverage gate over LCOV reports (no external service)."
    )
    parser.add_argument(
        "--min",
        dest="min_pct",
        default=DEFAULT_MIN,
        help=f"minimum total line coverage in percent (default {DEFAULT_MIN})",
    )
    parser.add_argument(
        "--domain-min",
        dest="domain_min",
        default=None,
        help=(
            "domain-only gate: minimum line coverage of crates/sb-domain from its own "
            f"tests alone (CI: {DEFAULT_DOMAIN_MIN}); the report must contain only "
            "crates/sb-domain files"
        ),
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="run fixture checks (80.0 passes, 79.9 fails, ignored roots, exclusions)",
    )
    parser.add_argument("lcov", nargs="*", help="LCOV reports (lcov-rust.info, ui/coverage/lcov.info)")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    if not args.lcov:
        parser.error("no lcov files given (or pass --self-test)")

    try:
        min_pct = Decimal(args.domain_min if args.domain_min is not None else args.min_pct)
    except InvalidOperation:
        value = args.domain_min if args.domain_min is not None else args.min_pct
        print(f"FAIL  coverage gate: --min/--domain-min {value!r} is not a number")
        return 2
    if not (Decimal(0) < min_pct <= Decimal(100)):
        value = args.domain_min if args.domain_min is not None else args.min_pct
        print(f"FAIL  coverage gate: --min/--domain-min must be > 0 and <= 100 (got {value})")
        return 2

    try:
        cov = parse_lcov(args.lcov)
    except CoverageError as error:
        print(f"FAIL  coverage gate: {error}")
        return 2

    if args.domain_min is not None:
        passed, out = evaluate_domain(cov, min_pct)
    else:
        passed, out = evaluate(cov, min_pct)
    print("\n".join(out))
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
