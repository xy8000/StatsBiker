#!/usr/bin/env python3
"""Generate docs/openproject/work-packages.csv from docs/requirements.md.

The CSV is a derived artefact: capabilities become parent work packages, features
become children. Regenerate after any change to the requirements document —
never edit the CSV by hand.

Three shapes in the document produce feature rows:

* a MoSCoW row in a capability table — ``| TV-01 | should | ... |`` — the parent
  is the enclosing ``### CAP-xx:`` heading;
* the design-feature table under ``### Design features`` — ``| DSN-01 | CAP-01 |
  v0.1 — Ride | 7 features: ... |`` — which carries the parent and the version,
  because a design feature is owned by the capability of the surface it designs
  and is versioned with the features it unblocks;
* one ``#### DSN-xx · <title>`` block per design feature, holding the scope, the
  questions the design must settle and the acceptance test.

A capability carries only what the document gives it: its name and Definition from
the ``### CAP-xx:`` heading, its status from the ``(closed)`` marker on its row in
the §3 capability map, and no version — the document versions features, not
containers, so a capability row carries the file's ``–`` sentinel for "no release"
just like a withdrawn feature.

    python3 scripts/export-openproject.py            # write the CSV
    python3 scripts/export-openproject.py --check    # fail if the committed CSV is stale
    python3 scripts/export-openproject.py --self-test

Exit codes: 0 on success, 1 when the document does not parse as expected (a
capability without a Definition or missing from the §3 capability map, a map name
that disagrees with its heading, a closed capability that still carries feature
rows, a feature row outside a capability, a design feature without a block or
without an acceptance test, or a block with no table row), or when --check finds
docs/openproject/work-packages.csv differs from the regenerated rows.
"""
from __future__ import annotations

import argparse
import csv
import io
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOC = ROOT / "docs" / "requirements.md"
OUT = ROOT / "docs" / "openproject" / "work-packages.csv"

CAP_RE = re.compile(r"^### (CAP-\d{2}): (.+)$")
# Two-letter prefixes are real: CAP-09 carries TV-01…TV-11.
FEAT_RE = re.compile(r"^\| ([A-Z]{2,4}-\d{2}) \| (must|should|could|withdrawn) \| (.+) \|$")
# | DSN-01 | CAP-01 | v0.1 — Ride | 7 features: DEV-01, … |
DESIGN_ROW_RE = re.compile(r"^\| (DSN-\d{2}) \| (CAP-\d{2}) \| (.+?) \| (.+) \|$")
DESIGN_HEAD_RE = re.compile(r"^#### (DSN-\d{2}) · (.+)$")
# | CAP-05 | Analysis (closed) | Closed 2026-12-07: … | Kept as the record … |
# Four cells, so the six-column feature-count table does not match.
CAP_MAP_RE = re.compile(r"^\| (CAP-\d{2}) \| ([^|]+?) \| ([^|]+) \| ([^|]+) \|$")
HEADING_RE = re.compile(r"^#{1,4} ")
PRIORITY = {"must": "High", "should": "Normal", "could": "Low", "withdrawn": "Low"}

# Priority is a feature attribute: requirements.md carries a MoSCoW marker on every
# feature row and none at capability level. A capability is a container, so its own
# priority is the instance default rather than an invented High — a hard-coded High
# also ranked the closed, feature-less CAP-05 as urgent.
CAP_PRIORITY = "Normal"

# Status and version are not capability attributes either, and the document says so
# in two different places. A retired capability is marked in the §3 map —
# ``| CAP-05 | Analysis (closed) | … |`` — and its block opens "**Closed 2026-12-07.**";
# every other capability is live. So the status is derived from that marker rather
# than asserted as New: the tracker records CAP-05 as Closed, and a consumer of this
# file must not read it as live scope.
# No capability has a release: the document versions features (must → v1,
# should|could → v1.x), and a container's scope spans releases — CAP-08 holds three
# must and nineteen should rows, CAP-09 lands in v0.6. Deriving a release from the
# children would invent a second rule the document does not state, so a capability
# row carries the file's own "no release" sentinel, the same '–' a withdrawn feature
# carries. That is what the tracker holds on a capability row: no version at all.
CAP_CLOSED = " (closed)"
CAP_MILESTONE = "–"

# A design feature's priority is the document's rule: High while its surface sits on
# the v0.1/v0.2 critical path, Normal otherwise. The version column decides it.
DESIGN_CRITICAL = ("v0.1", "v0.2")


# A feature description can open with a dated note in bold — the migration note
# ``**Moved from CAP-05 to CAP-02 (2026-12-07).**`` — before the actual title
# clause. It records where the row came from; it is not the Subject. Only a bold
# lead whose inner text ends in a parenthesised date and a full stop is a note:
# ``**Withdrawn 2026-12-12: ...**``, ``**What must be designed.**`` and a purely
# bold title are part of the Subject and must stay untouched.
NOTE_RE = re.compile(r"^\*\*[^*]*\(\d{4}-\d{2}-\d{2}\)\.\*\*\s*")
# A trailing reference such as ``(DATA-13)`` belongs to the description's
# references, not to the title of a row whose migration note was skipped.
REF_RE = re.compile(r"\s*\((?:[A-Z]{2,4}-\d{2}|§[0-9.]+|NFR-\d{2})\)$")


def short(text: str, limit: int = 95) -> str:
    """First clause of a feature description, for the Subject line."""
    note = NOTE_RE.match(text)
    cleaned = re.sub(r"\*\*|`", "", text[note.end() :] if note else text)
    head = cleaned.split(" — ")[0].split(". ")[0].strip()
    if note:
        # The real title follows the migration note: it also stops at the first
        # colon, drops a trailing reference tag, and is kept whole — the tracker's
        # titles for ANA-10/11/12 are longer than the 95-character truncation.
        head = head.split(": ")[0].strip()
        return REF_RE.sub("", head).strip()
    if len(head) <= limit:
        return head
    return head[:limit].rsplit(" ", 1)[0] + "…"


# A design feature moves New → Specified only by the operator's approval: its
# Approval paragraph then carries a bold sentence naming the id and the transition
# — ``**DSN-10 approved 2026-12-29 on the operator's directive („DSN-10 freigeben“).
# Status New → Specified. …**``. An approval of one section is not an approval of the
# design feature — DSN-09's PLT-25 Error reports note stays ``New`` — so the marker
# needs both the id and the transition, never the word "approved" alone.
SPECIFIED_RE = r"\*\*{id} approved\b[^*\n]*Status New → Specified\."


def design_status(design_id: str, body: str) -> str:
    """Status of a design feature: Specified once the operator approved it."""
    return "Specified" if re.search(SPECIFIED_RE.format(id=re.escape(design_id)), body) else "New"


def render_csv(rows: list[dict[str, str]]) -> str:
    buffer = io.StringIO(newline="")
    writer = csv.DictWriter(buffer, fieldnames=list(rows[0].keys()))
    writer.writeheader()
    writer.writerows(rows)
    return buffer.getvalue()


def self_test() -> int:
    """Pin the Subject derivation: migration notes are skipped, nothing else moves."""
    cases = [
        # The migration note is not the title; a trailing (DATA-13) is not either.
        (
            "**Moved from CAP-05 to CAP-04 (2026-12-07).** Compute every zone and "
            "normalised-power figure from the values stored **in the ride** (DATA-13) — "
            "its own FTP snapshot and scaling — so a later FTP change cannot rewrite history.",
            "Compute every zone and normalised-power figure from the values stored in the ride",
        ),
        (
            "**Moved from CAP-05 to CAP-02 (2026-12-07).** Use a **seven-zone model** "
            "based on `% FTP` in every zone view — **Z1** active recovery, **Z2** endurance.",
            "Use a seven-zone model based on % FTP in every zone view",
        ),
        # The title stops at the colon and stays whole beyond the 95-char limit.
        (
            "**Moved from CAP-05 to CAP-07 (2026-12-07).** Derive **heart-rate zones always "
            "from the athlete's maximum heart rate**, never from FTP and never from a ride: "
            "**five zones** at **50–60 / 60–70 / 70–80 / 80–90 / 90–100 % of max HR**.",
            "Derive heart-rate zones always from the athlete's maximum heart rate, never "
            "from FTP and never from a ride",
        ),
        # Bold leads that are not dated notes keep their current Subject.
        (
            "**Withdrawn 2026-12-12: the metric picker.** There is one ride layout.",
            "Withdrawn 2026-12-12: the metric picker",
        ),
        (
            "**What must be designed.** The device surfaces that decide what a peripheral is.",
            "What must be designed",
        ),
        (
            "**Ship a starter library** so the first run is not empty and the three-tap path works. "
            "It fills the home screen.",
            "Ship a starter library so the first run is not empty and the three-tap path works",
        ),
        # A colon in an ordinary description is part of the existing Subject.
        (
            "Run a **setup screen before any operating-system permission dialog**: it states "
            "what the app is about to ask for and why it matters for a ride, then lists each permission.",
            "Run a setup screen before any operating-system permission dialog: it states what the app is…",
        ),
        # Default truncation is unchanged for ordinary descriptions.
        (
            "Word " * 30 + "end.",
            ("Word " * 30).strip()[:95].rsplit(" ", 1)[0] + "…",
        ),
    ]
    for text, expected in cases:
        got = short(text)
        if got != expected:
            raise AssertionError(f"short({text[:60]!r}) = {got!r}, expected {expected!r}")
    # The Status of a design feature: Specified only when the operator approved it.
    approved = (
        "Approval: operator sign-off required before implementation. Status moves New "
        "to Specified only after approval. **DSN-10 approved 2026-12-29 on the operator's "
        "directive („DSN-10 freigeben“). Status New → Specified. The session frames stay "
        "unbuilt until their own v0.5 session slice.**"
    )
    section_only = (
        "Approval: operator sign-off required before implementation. Status moves New to "
        "Specified only after approval. **Error reports section (PLT-25): approved "
        "2026-12-26 on the operator's directive (`docs/requirements.md` revision "
        "2026-12-26, §8.13).**"
    )
    pending = (
        "Approval: operator sign-off required before implementation. Status moves New to "
        "Specified only after approval."
    )
    status_cases = [
        (approved, "DSN-10", "Specified"),
        (approved, "DSN-09", "New"),
        (section_only, "DSN-09", "New"),
        (pending, "DSN-01", "New"),
    ]
    for body, design_id, expected in status_cases:
        got = design_status(design_id, body)
        if got != expected:
            raise AssertionError(f"design_status({design_id}) = {got!r}, expected {expected!r}")
    print("export-openproject: self-test PASS")
    return 0


def design_blocks(source: str) -> dict[str, str]:
    """Body of every ``#### DSN-xx · <title>`` block, keyed by id."""
    blocks: dict[str, str] = {}
    current: str | None = None
    buffer: list[str] = []

    def flush() -> None:
        if current is not None:
            blocks[current] = "\n".join(buffer).strip()

    for line in source.splitlines():
        m = DESIGN_HEAD_RE.match(line)
        if m:
            flush()
            current, buffer = m.group(1), []
            continue
        if current is None:
            continue
        if HEADING_RE.match(line) or line.strip() == "---":
            flush()
            current, buffer = None, []
            continue
        buffer.append(line)
    flush()
    return blocks


def design_titles(source: str) -> dict[str, str]:
    titles: dict[str, str] = {}
    for line in source.splitlines():
        m = DESIGN_HEAD_RE.match(line)
        if m:
            titles[m.group(1)] = m.group(2).strip()
    return titles


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--check", action="store_true", help="do not write; fail if the CSV differs")
    ap.add_argument("--self-test", action="store_true", help="run the built-in checks and exit")
    args = ap.parse_args(argv)

    if args.self_test:
        return self_test()

    source = DOC.read_text(encoding="utf-8")
    caps: dict[str, str] = {}
    defs: dict[str, str] = {}
    cap_map: dict[str, tuple[str, bool]] = {}
    features: list[dict[str, str]] = []
    design_rows: list[dict[str, str]] = []
    current: str | None = None

    for line in source.splitlines():
        m = CAP_RE.match(line)
        if m:
            cap_id = m.group(1)
            current = cap_id
            caps[cap_id] = m.group(2).strip()
            continue
        m = CAP_MAP_RE.match(line)
        if m:
            name = m.group(2).strip()
            retired = name.endswith(CAP_CLOSED)
            cap_map[m.group(1)] = (name[: -len(CAP_CLOSED)].strip() if retired else name, retired)
            continue
        m = FEAT_RE.match(line)
        if m:
            if current is None:
                print(f"feature {m.group(1)} appears outside any capability", file=sys.stderr)
                return 1
            features.append(
                {"cap": current, "id": m.group(1), "pri": m.group(2), "text": m.group(3)}
            )
            continue
        m = DESIGN_ROW_RE.match(line)
        if m:
            design_rows.append(
                {"id": m.group(1), "cap": m.group(2), "version": m.group(3), "gates": m.group(4)}
            )

    for cap in caps:
        start = source.find(f"### {cap}:")
        match = re.search(r"\*\*Definition:\*\* (.+?)\n\n", source[start : start + 1200], re.S)
        defs[cap] = " ".join(match.group(1).split()) if match else ""
        if not defs[cap]:
            print(f"{cap} has no Definition paragraph", file=sys.stderr)
            return 1

    # The §3 map and the headings must agree, or the marker (and with it the status)
    # is read off the wrong row; a closed capability may not carry feature rows.
    closed: set[str] = set()
    for cap, heading in caps.items():
        if cap not in cap_map:
            print(f"{cap} is missing from the §3 capability map", file=sys.stderr)
            return 1
        map_name, is_closed = cap_map[cap]
        if map_name != heading:
            print(f"{cap} is '{heading}' in its heading but '{map_name}' in the map", file=sys.stderr)
            return 1
        if is_closed:
            closed.add(cap)
    for cap in sorted(closed):
        if any(feature["cap"] == cap for feature in features):
            print(f"{cap} is marked closed in the §3 map but has feature rows", file=sys.stderr)
            return 1

    blocks = design_blocks(source)
    titles = design_titles(source)
    errors = 0
    for row in design_rows:
        if row["id"] not in titles:
            print(f"{row['id']} has no '#### {row['id']} · <title>' block", file=sys.stderr)
            errors += 1
            continue
        body = blocks.get(row["id"], "")
        if "**Acceptance.**" not in body:
            print(f"{row['id']} block has no '**Acceptance.**' paragraph", file=sys.stderr)
            errors += 1
        if row["cap"] not in caps:
            print(f"{row['id']} names unknown capability {row['cap']}", file=sys.stderr)
            errors += 1
    for identified in titles:
        if identified not in {row["id"] for row in design_rows}:
            print(f"block {identified} has no row in the design table", file=sys.stderr)
            errors += 1
    if errors:
        return 1

    rows: list[dict[str, str]] = []
    for cap, name in sorted(caps.items()):
        rows.append(
            {
                "Type": "Capability",
                "ID": cap,
                "Subject": f"{cap} — {name}",
                "Parent": "",
                "Description": defs[cap],
                "Priority": CAP_PRIORITY,
                "Status": "Closed" if cap in closed else "New",
                "Milestone": CAP_MILESTONE,
                "Labels": cap.lower(),
                "References": cap,
            }
        )

    def refs_of(text: str) -> set[str]:
        return set(re.findall(r"NFR-\d{2}|§[0-9]+(?:\.[0-9]+)*|DATA-\d{2}", text))

    def gated_by(cell: str) -> set[str]:
        """The feature ids a design feature blocks, e.g. '7 features: DEV-01, DEV-02'."""
        return set(re.findall(r"[A-Z]{2,4}-\d{2}", cell))

    for feature in features:
        withdrawn = feature["pri"] == "withdrawn"
        rows.append(
            {
                "Type": "Feature",
                "ID": feature["id"],
                "Subject": f"{feature['id']} — {short(feature['text'])}",
                "Parent": feature["cap"],
                "Description": feature["text"],
                "Priority": PRIORITY[feature["pri"]],
                "Status": "Rejected" if withdrawn else "New",
                "Milestone": "–" if withdrawn else ("v1" if feature["pri"] == "must" else "v1.x"),
                "Labels": f"{feature['cap'].lower()}, {feature['pri']}",
                "References": ", ".join(sorted(refs_of(feature["text"]))),
            }
        )

    for design in design_rows:
        body = blocks[design["id"]]
        version = design["version"].strip()
        rows.append(
            {
                "Type": "Feature",
                "ID": design["id"],
                "Subject": f"{design['id']} — {titles[design['id']]}",
                "Parent": design["cap"],
                "Description": body,
                "Priority": "High" if version.startswith(DESIGN_CRITICAL) else "Normal",
                "Status": design_status(design["id"], body),
                "Milestone": version,
                "Labels": f"{design['cap'].lower()}, design",
                "References": ", ".join(sorted(refs_of(body) | gated_by(design["gates"]))),
            }
        )

    rendered = render_csv(rows)
    relative = OUT.relative_to(ROOT)
    if args.check:
        if OUT.is_file():
            with OUT.open("r", encoding="utf-8", newline="") as handle:
                current = handle.read()
        else:
            current = ""
        if current != rendered:
            print(
                f"STALE {relative}: does not match docs/requirements.md; "
                "run python3 scripts/export-openproject.py",
                file=sys.stderr,
            )
            return 1
        print(f"OK {relative} matches docs/requirements.md")
        return 0

    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", newline="", encoding="utf-8") as handle:
        handle.write(rendered)

    print(
        f"{len(caps)} capabilities, {len(features)} features + {len(design_rows)} design features"
        f" = {len(features) + len(design_rows)} feature rows -> {relative}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
