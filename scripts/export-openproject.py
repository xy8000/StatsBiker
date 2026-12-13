#!/usr/bin/env python3
"""Generate docs/openproject/work-packages.csv from docs/requirements.md.

The CSV is a derived artefact: capabilities become parent work packages, features
become children. Regenerate after any change to the requirements document —
never edit the CSV by hand.

    python3 scripts/export-openproject.py

Exit codes: 0 on success, 1 when the document does not parse as expected (a
capability without a Definition, or a feature row outside a capability).
"""
from __future__ import annotations

import csv
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOC = ROOT / "docs" / "requirements.md"
OUT = ROOT / "docs" / "openproject" / "work-packages.csv"

CAP_RE = re.compile(r"^### (CAP-\d{2}): (.+)$")
FEAT_RE = re.compile(r"^\| ([A-Z]{3,4}-\d{2}) \| (must|should|could|withdrawn) \| (.+) \|$")
PRIORITY = {"must": "High", "should": "Normal", "could": "Low", "withdrawn": "Low"}

# Priority is a feature attribute: requirements.md carries a MoSCoW marker on every
# feature row and none at capability level. A capability is a container, so its own
# priority is the instance default rather than an invented High — a hard-coded High
# also ranked the closed, feature-less CAP-05 as urgent.
CAP_PRIORITY = "Normal"


def short(text: str, limit: int = 95) -> str:
    """First clause of a feature description, for the Subject line."""
    cleaned = re.sub(r"\*\*|`", "", text)
    head = cleaned.split(" — ")[0].split(". ")[0].strip()
    if len(head) <= limit:
        return head
    return head[:limit].rsplit(" ", 1)[0] + "…"


def main() -> int:
    source = DOC.read_text(encoding="utf-8")
    caps: dict[str, str] = {}
    defs: dict[str, str] = {}
    features: list[dict[str, str]] = []
    current: str | None = None

    for line in source.splitlines():
        m = CAP_RE.match(line)
        if m:
            cap_id = m.group(1)
            current = cap_id
            caps[cap_id] = m.group(2).strip()
            continue
        m = FEAT_RE.match(line)
        if m:
            if current is None:
                print(f"feature {m.group(1)} appears outside any capability", file=sys.stderr)
                return 1
            features.append(
                {"cap": current, "id": m.group(1), "pri": m.group(2), "text": m.group(3)}
            )

    for cap in caps:
        start = source.find(f"### {cap}:")
        match = re.search(r"\*\*Definition:\*\* (.+?)\n\n", source[start : start + 1200], re.S)
        defs[cap] = " ".join(match.group(1).split()) if match else ""
        if not defs[cap]:
            print(f"{cap} has no Definition paragraph", file=sys.stderr)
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
                "Status": "New",
                "Milestone": "v1",
                "Labels": cap.lower(),
                "References": cap,
            }
        )

    for feature in features:
        refs = sorted(
            set(
                re.findall(
                    r"NFR-\d{2}|§[0-9]+(?:\.[0-9]+)*|DATA-\d{2}", feature["text"]
                )
            )
        )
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
                "References": ", ".join(refs),
            }
        )

    OUT.parent.mkdir(parents=True, exist_ok=True)
    with OUT.open("w", newline="", encoding="utf-8") as handle:
        writer = csv.DictWriter(handle, fieldnames=list(rows[0].keys()))
        writer.writeheader()
        writer.writerows(rows)

    print(f"{len(caps)} capabilities, {len(features)} features -> {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
