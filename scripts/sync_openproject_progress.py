#!/usr/bin/env python3
"""Sync the OpenProject status of v0.1 features with the execution board.

Source of truth for the mapping is the coverage table in
``docs/planning/v0.1-implementation-plan.md`` §4 ("Coverage — every v0.1
feature has a card"): every v0.1 feature is listed with the cards that deliver
it, and ``main`` counts as done.  The board database
(``/opt/data/kanban/boards/statsbiker/kanban.db`` by default) says which of
those cards are ``done`` today.  A feature whose cards are all done is set to
the tracker's terminal status (``Closed``); a feature with an open card — or a
v0.1 feature the coverage table does not list — stays ``New`` and is reported
with its reason.

Only the status is ever sent: the PATCH body carries ``lockVersion`` and
``_links.status`` and nothing else.  Rejected and Closed rows are left alone.
The script is dry-run by default; ``--apply`` writes, holding an exclusive
flock so only one writer runs at a time.  A second run changes nothing.

On this instance the terminal ``Closed`` transition is accepted directly from
``New`` one PATCH per row with the fresh ``lockVersion`` (verified 2026-12-19;
the empty workflow listing and the form schema do not expose that transition).
If a future workflow refuses the direct jump, the script walks the statuses
between the current state and ``Closed`` in the instance's own status order,
one PATCH per step.

    export OP_HOST=<openproject service name>   # kept out of the repository
    python3 scripts/sync_openproject_progress.py            # dry-run: counts only
    python3 scripts/sync_openproject_progress.py --apply    # write Closed
    python3 scripts/sync_openproject_progress.py --self-test

Exit codes: 0 on success, 1 on a failed write or an unreadable input, 2 when
the instance has no terminal ``Closed`` status, 3 when the write lock is held.
"""
from __future__ import annotations

import argparse
import fcntl
import json
import os
import re
import sqlite3
import subprocess
import sys
import tempfile
import time
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PLAN = ROOT / "docs" / "planning" / "v0.1-implementation-plan.md"
BOARD_DB = Path("/opt/data/kanban/boards/statsbiker/kanban.db")
TOKEN_FILE = Path("/opt/data/secrets/openproject-token")
LAN_IP = "192.168.0.251"
PROJECT_ID = 135
VERSION = "v0.1 — Ride"

CARD_RE = re.compile(r"\b((?:BE|UI|RC|PW)-\d{2})\b")
RANGE_RE = re.compile(r"\b((?:BE|UI|RC|PW))-(\d{2})\s*…\s*\1-(\d{2})\b")
ROW_RE = re.compile(r"^\|\s*(CAP-\d{2})\s*\|\s*([A-Z]{2,4}-\d{2})\s*\|\s*(.*?)\s*\|\s*$")
IMPL_RE = re.compile(r"^Impl:\s*((?:BE|UI|RC|PW)-\d{2})\b")
SUBJECT_ID_RE = re.compile(r"^\[[A-Z]{2,4}-\d{2}\]\s+([A-Z]{2,4}-\d{2})\b")
BARE_ID_RE = re.compile(r"^([A-Z]{2,4}-\d{2})\b")


# --------------------------------------------------------------------------
# Coverage table (§4)
# --------------------------------------------------------------------------

def parse_coverage(text: str) -> list[dict]:
    """Return the §4 coverage rows in document order.

    Each row: capability, feature id, explicit card ids, whether the cell says
    "every screen card", whether ``main`` is named, whether it is withdrawn.
    """
    lines = text.splitlines()
    start = end = None
    for i, line in enumerate(lines):
        if line.startswith("## 4. Coverage"):
            start = i + 1
        elif start is not None and line.startswith("## "):
            end = i
            break
    if start is None:
        raise ValueError("§4 'Coverage' heading not found in the plan")
    section = lines[start:end]
    rows: list[dict] = []
    for line in section:
        m = ROW_RE.match(line)
        if not m:
            continue
        cap, feat, cell = m.group(1), m.group(2), m.group(3)
        withdrawn = "withdrawn" in cell.lower()
        cards: list[str] = []
        if not withdrawn:
            # Explicit ranges ("UI-02, UI-03 … UI-21, UI-22") expand in place.
            for rm in RANGE_RE.finditer(cell):
                prefix, lo, hi = rm.group(1), int(rm.group(2)), int(rm.group(3))
                for n in range(lo, hi + 1):
                    cards.append(f"{prefix}-{n:02d}")
            for cm in CARD_RE.finditer(cell):
                cards.append(cm.group(1))
            seen: set[str] = set()
            cards = [c for c in cards if not (c in seen or seen.add(c))]
        rows.append({
            "cap": cap,
            "feature": feat,
            "cards": cards,
            "screen_cards": (not withdrawn) and "every screen card" in cell,
            "main": (not withdrawn) and bool(re.search(r"\bmain\b", cell)),
            "withdrawn": withdrawn,
        })
    if not rows:
        raise ValueError("§4 coverage table has no rows")
    return rows


# --------------------------------------------------------------------------
# Board state
# --------------------------------------------------------------------------

def read_board(db_path: Path) -> dict[str, list[str]]:
    """Map card id (``BE-01`` …) to the statuses of its ``Impl:`` board cards."""
    if not db_path.is_file():
        raise ValueError(f"board database not found: {db_path}")
    con = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    try:
        rows = con.execute("SELECT title, status FROM tasks").fetchall()
    finally:
        con.close()
    impl: dict[str, list[str]] = defaultdict(list)
    for title, status in rows:
        m = IMPL_RE.match(title or "")
        if m:
            impl[m.group(1)].append(status or "")
    return dict(impl)


def evaluate(rows: list[dict], impl: dict[str, list[str]]) -> list[dict]:
    """Decide done/open/no-cards/withdrawn for every coverage row."""
    # "every screen card" means every UI card this plan's §4 table names — not
    # the cards of a later release that happen to sit on the board already.
    screen_cards = sorted({c for row in rows for c in row["cards"] if c.startswith("UI-")})
    out = []
    for row in rows:
        entry = dict(row)
        if row["withdrawn"]:
            entry.update(state="withdrawn", open_cards=[])
            out.append(entry)
            continue
        cards = list(row["cards"])
        if row["screen_cards"]:
            cards += [c for c in screen_cards if c not in cards]
        if not cards and not row["main"]:
            entry.update(state="no-cards", open_cards=[])
            out.append(entry)
            continue
        open_cards: list[str] = []
        for card in cards:
            statuses = impl.get(card)
            if not statuses:
                open_cards.append(f"{card} (no card on board)")
                continue
            pending = sorted({s for s in statuses if s != "done"})
            if pending:
                open_cards.append(f"{card} ({', '.join(pending)})")
        entry.update(
            state="done" if not open_cards else "open",
            open_cards=open_cards,
            resolved_cards=cards,
        )
        out.append(entry)
    return out


def feature_id_from_subject(subject: str) -> str | None:
    """Feature id from a tracker subject (never the ``[CAP-NN]`` prefix)."""
    m = SUBJECT_ID_RE.match(subject or "")
    if m:
        return m.group(1)
    m = BARE_ID_RE.match(subject or "")
    return m.group(1) if m else None


# --------------------------------------------------------------------------
# REST client (curl, LAN address + --resolve, netrc, token never on argv)
# --------------------------------------------------------------------------

class OpenProject:
    def __init__(self, host: str, lan: str, token_file: Path, timeout: int = 10) -> None:
        if not host:
            raise ValueError("OpenProject host missing: pass --host or set OP_HOST")
        if not token_file.is_file():
            raise ValueError(f"token file not found: {token_file}")
        self.host = host
        self.base = f"https://{host}"
        self.lan = lan
        self.timeout = str(timeout)
        token = token_file.read_text().strip()
        fd, name = tempfile.mkstemp(prefix="op-netrc-", dir=str(Path(tempfile.gettempdir())))
        os.close(fd)
        os.chmod(name, 0o600)
        Path(name).write_text(f"machine {host}\n  login apikey\n  password {token}\n")
        self._netrc = name

    def close(self) -> None:
        try:
            os.unlink(self._netrc)
        except FileNotFoundError:
            pass

    def __enter__(self) -> "OpenProject":
        return self

    def __exit__(self, *exc) -> None:
        self.close()

    def call(self, method: str, path: str, payload: dict | None = None, attempts: int = 6) -> dict:
        args = [
            "curl", "-4", "-k", "-s", "-g",
            "--resolve", f"{self.host}:443:{self.lan}",
            "-X", method, self.base + path,
            "-H", "Content-Type: application/json",
            "--netrc-file", self._netrc,
            "--connect-timeout", "3", "--max-time", self.timeout,
        ]
        if payload is not None:
            args += ["-d", json.dumps(payload)]
        last = ""
        for attempt in range(attempts):
            r = subprocess.run(args, capture_output=True, text=True)
            out = r.stdout.strip()
            if out:
                try:
                    return json.loads(out)
                except ValueError:
                    last = out[:300]
            else:
                last = f"empty reply (curl exit {r.returncode})"
            time.sleep(1.5)
        raise RuntimeError(f"{method} {path} never answered: {last}")

    def statuses(self) -> list[dict]:
        return self.call("GET", "/api/v3/statuses").get("_embedded", {}).get("elements", [])

    def snapshot(self, project: int) -> dict:
        import urllib.parse
        filt = urllib.parse.quote('[{"status":{"operator":"*","values":[""]}}]', safe="")
        d = self.call("GET", f"/api/v3/projects/{project}/work_packages?pageSize=500&filters={filt}")
        els = d.get("_embedded", {}).get("elements", [])
        total = d.get("total")
        if total is None or len(els) != total or d.get("count") != total:
            raise RuntimeError(
                f"incomplete snapshot: len={len(els)} count={d.get('count')} total={total}")
        return d

    def get_wp(self, wp_id: int) -> dict:
        return self.call("GET", f"/api/v3/work_packages/{wp_id}")

    def patch_status(self, wp: dict, status_href: str) -> dict:
        return self.call("PATCH", f"/api/v3/work_packages/{wp['id']}",
                         {"lockVersion": wp["lockVersion"],
                          "_links": {"status": {"href": status_href}}})


def is_transition_refusal(resp: dict) -> bool:
    msg = json.dumps(resp)
    return "no valid transition" in msg or resp.get("errorIdentifier", "").endswith("PropertyConstraintViolation")


def set_closed(op: OpenProject, wp_id: int, closed_href: str, closed_title: str,
               status_order: list[str]) -> dict:
    """Set one work package to the terminal status with fresh lockVersions.

    Direct PATCH first (accepted on this instance).  If the workflow refuses
    the jump, walk the instance's status order from the current status to the
    terminal one, one PATCH per step.
    """
    wp = op.get_wp(wp_id)
    if wp.get("_links", {}).get("status", {}).get("title") == closed_title:
        return wp
    resp = op.patch_status(wp, closed_href)
    if resp.get("_links", {}).get("status", {}).get("title") == closed_title:
        return resp
    if not is_transition_refusal(resp):
        raise RuntimeError(f"PATCH #{wp_id} refused: {json.dumps(resp)[:300]}")
    current = wp["_links"]["status"].get("title")
    try:
        start = status_order.index(current)
        goal = status_order.index(closed_title)
    except ValueError:
        raise RuntimeError(f"PATCH #{wp_id} refused and no status path found: {json.dumps(resp)[:200]}")
    if goal < start:
        raise RuntimeError(f"PATCH #{wp_id} refused: terminal '{closed_title}' precedes '{current}'")
    for title in status_order[start + 1:goal + 1]:
        wp = op.get_wp(wp_id)
        statuses = {s["name"]: s for s in op.statuses()}
        href = f"/api/v3/statuses/{statuses[title]['id']}"
        resp = op.patch_status(wp, href)
        if resp.get("_links", {}).get("status", {}).get("title") == title:
            if title == closed_title:
                return resp
        else:
            raise RuntimeError(f"PATCH #{wp_id} step '{title}' refused: {json.dumps(resp)[:200]}")
    raise RuntimeError(f"PATCH #{wp_id} did not reach '{closed_title}'")


# --------------------------------------------------------------------------
# Planning / reporting
# --------------------------------------------------------------------------

def build_plan(wps: list[dict], evaluated: list[dict], closed_title: str) -> dict:
    """Classify every Feature work package of the requested state."""
    by_feature = {e["feature"]: e for e in evaluated}
    moves: list[dict] = []
    stayed_new: list[tuple[dict, str]] = []
    untouched_closed: list[dict] = []
    rejected: list[dict] = []
    already_closed: list[dict] = []
    for wp in sorted(wps, key=lambda w: w["id"]):
        status = wp["_links"]["status"].get("title")
        fid = feature_id_from_subject(wp.get("subject", ""))
        if status == "Rejected":
            rejected.append(wp)
            continue
        if status == closed_title:
            already_closed.append(wp)
            continue
        if status != "New":
            stayed_new.append((wp, f"status '{status}' left alone"))
            continue
        if fid is None:
            stayed_new.append((wp, "no feature id in subject (umbrella row, not in §4)"))
            continue
        row = by_feature.get(fid)
        if row is None:
            stayed_new.append((wp, "no §4 coverage row"))
            continue
        if row["state"] == "withdrawn":
            stayed_new.append((wp, "§4 marks the row withdrawn"))
        elif row["state"] == "no-cards":
            stayed_new.append((wp, "§4 coverage row lists no cards (and no `main`)"))
        elif row["state"] == "open":
            stayed_new.append((wp, "open card: " + ", ".join(row["open_cards"])))
        else:
            moves.append({"wp": wp, "feature": fid, "cards": row.get("resolved_cards", [])})
    return {
        "moves": moves,
        "stayed_new": stayed_new,
        "rejected": rejected,
        "already_closed": already_closed,
    }


def status_counts(elements: list[dict]) -> dict[str, int]:
    counts: dict[str, int] = defaultdict(int)
    for wp in elements:
        counts[wp["_links"]["status"].get("title", "?")] += 1
    return dict(sorted(counts.items()))


def print_plan(plan: dict, evaluated: list[dict], elements: list[dict], closed_title: str) -> None:
    print(f"work packages: {len(elements)} — {status_counts(elements)}")
    withdrawn = sum(1 for e in evaluated if e["state"] == "withdrawn")
    open_rows = sum(1 for e in evaluated if e["state"] == "open")
    done_rows = sum(1 for e in evaluated if e["state"] == "done")
    print(f"coverage rows: {len(evaluated)} "
          f"({done_rows} all cards done, {open_rows} with an open card, "
          f"{withdrawn} withdrawn, {sum(1 for e in evaluated if e['state'] == 'no-cards')} no card)")
    print(f"set to {closed_title}: {len(plan['moves'])}")
    print(f"already {closed_title}: {len(plan['already_closed'])}")
    print(f"stayed New: {len(plan['stayed_new'])}")
    for wp, reason in plan["stayed_new"]:
        print(f"  #{wp['id']} {wp['subject'][:70]} — {reason}")
    print(f"untouched Rejected: {len(plan['rejected'])}")
    if plan["moves"]:
        ids = ", ".join(f"#{m['wp']['id']}" for m in plan["moves"])
        print(f"move ids: {ids}")


def lock_or_exit(path: Path):
    fd = os.open(str(path), os.O_RDWR | os.O_CREAT, 0o600)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print(f"another sync holds the write lock: {path}", file=sys.stderr)
        sys.exit(3)
    os.ftruncate(fd, 0)
    os.write(fd, f"{os.getpid()}\n".encode())
    return fd


def self_test() -> int:
    sample = """## 4. Coverage — every v0.1 feature has a card
| Capability | Feature | Cards |
|---|---|---|
| CAP-01 | DEV-01 | BE-14 (+ `main`: BLE scan) |
| CAP-01 | ERG-04 | BE-20 (with BE-09, BE-10) |
| CAP-02 | LIVE-01 | UI-11, UI-12 (+ RC-02) |
| CAP-03 | WKT-28 | — withdrawn 2026-12-12, no work |
| CAP-04 | DATA-11 | `main` (native log) |
| CAP-07 | PLT-14 | UI-02, UI-03 … UI-21, UI-22 (+ `main`: tokens) |
| CAP-07 | PLT-19 | UI-03 (+ every screen card; NFR-57 catalogue) |
| CAP-07 | PLT-18 | `main` (`TrainerPort`) |

## 5. What this plan does not cover
"""
    rows = {r["feature"]: r for r in parse_coverage(sample)}
    assert len(rows) == 8, rows
    assert rows["DEV-01"]["cards"] == ["BE-14"] and rows["DEV-01"]["main"]
    assert rows["ERG-04"]["cards"] == ["BE-20", "BE-09", "BE-10"]
    assert rows["LIVE-01"]["cards"] == ["UI-11", "UI-12", "RC-02"]
    assert rows["WKT-28"]["withdrawn"] and rows["WKT-28"]["cards"] == []
    assert rows["DATA-11"]["cards"] == [] and rows["DATA-11"]["main"]
    assert {"UI-02", "UI-03", "UI-21", "UI-22"} <= set(rows["PLT-14"]["cards"])
    assert len(rows["PLT-14"]["cards"]) == 21
    assert rows["PLT-19"]["screen_cards"] and rows["PLT-19"]["cards"] == ["UI-03"]

    impl = {"BE-14": ["done"], "BE-20": ["done"], "BE-09": ["done"],
            "BE-10": ["todo"], "UI-11": ["done"], "UI-12": ["done"],
            "RC-02": ["running"], "UI-03": ["done"], "UI-07": ["todo"]}
    ev = {e["feature"]: e for e in evaluate(list(rows.values()), impl)}
    assert ev["DEV-01"]["state"] == "done"
    assert ev["ERG-04"]["state"] == "open" and "BE-10 (todo)" in ev["ERG-04"]["open_cards"]
    assert ev["WKT-28"]["state"] == "withdrawn"
    assert ev["PLT-19"]["state"] == "open"  # screen_cards expands to board UI cards
    assert ev["PLT-18"]["state"] == "done"  # main only

    assert feature_id_from_subject("[CAP-01] DEV-01 — title") == "DEV-01"
    assert feature_id_from_subject("DEV-02 — bare title") == "DEV-02"
    assert feature_id_from_subject("Design system maintenance — tokens") is None

    sample_wp = [
        {"id": 1, "subject": "[CAP-01] DEV-01 — x", "lockVersion": 1,
         "_links": {"status": {"title": "New"}}},
        {"id": 2, "subject": "[CAP-03] WKT-28 — Withdrawn 2026-12-12", "lockVersion": 1,
         "_links": {"status": {"title": "Rejected"}}},
        {"id": 3, "subject": "[CAP-01] DSN-01 — Design", "lockVersion": 1,
         "_links": {"status": {"title": "New"}}},
        {"id": 4, "subject": "[CAP-01] DEV-09 — closed", "lockVersion": 1,
         "_links": {"status": {"title": "Closed"}}},
    ]
    plan = build_plan(sample_wp, list(ev.values()), "Closed")
    assert [m["wp"]["id"] for m in plan["moves"]] == [1]
    assert len(plan["rejected"]) == 1 and len(plan["already_closed"]) == 1
    assert {wp["id"]: r for wp, r in plan["stayed_new"]}[3] == "no §4 coverage row"
    print("self-test: PASS")
    return 0


# --------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--plan", default=str(PLAN), help="plan document carrying the §4 coverage table")
    ap.add_argument("--board-db", default=str(BOARD_DB), help="Hermes kanban SQLite database")
    ap.add_argument("--version", default=VERSION, help="OpenProject version name of the features")
    ap.add_argument("--project", type=int, default=PROJECT_ID, help="OpenProject project id")
    ap.add_argument("--host", default=os.environ.get("OP_HOST", ""),
                    help="OpenProject service name (or OP_HOST); not stored in the repository")
    ap.add_argument("--lan", default=LAN_IP, help="LAN address pinned with --resolve")
    ap.add_argument("--token-file", default=str(TOKEN_FILE))
    ap.add_argument("--lock-file", default=str(Path(tempfile.gettempdir()) / "statsbiker-openproject-progress.lock"))
    ap.add_argument("--apply", action="store_true", help="write status changes (default: dry-run)")
    ap.add_argument("--self-test", action="store_true", help="run parser/classifier self-test and exit")
    args = ap.parse_args(argv)

    if args.self_test:
        return self_test()

    try:
        coverage = parse_coverage(Path(args.plan).read_text())
        board = read_board(Path(args.board_db))
    except (OSError, ValueError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    evaluated = evaluate(coverage, board)

    try:
        with OpenProject(args.host, args.lan, Path(args.token_file)) as op:
            statuses = op.statuses()
            closed = [s for s in statuses if s["name"] == "Closed" and s.get("isClosed")]
            if not closed:
                print("error: the instance has no terminal 'Closed' status", file=sys.stderr)
                return 2
            closed_title = closed[0]["name"]
            closed_href = f"/api/v3/statuses/{closed[0]['id']}"
            status_order = [s["name"] for s in statuses]

            before = op.snapshot(args.project)
            elements = before["_embedded"]["elements"]
            wps = [w for w in elements
                   if w["_links"]["type"]["title"] == "Feature"
                   and w["_links"].get("version", {}).get("title") == args.version]
            plan = build_plan(wps, evaluated, closed_title)
            print(f"version: {args.version} — {len(wps)} Feature work packages")
            print_plan(plan, evaluated, elements, closed_title)

            if not args.apply:
                print(f"dry-run: would change {len(plan['moves'])} work packages -> {closed_title}")
                return 0

            lock_fd = lock_or_exit(Path(args.lock_file))
            try:
                # Re-read right before the first write: another writer must not
                # have moved a row between the dry snapshot and the writes.
                before = op.snapshot(args.project)
                elements = before["_embedded"]["elements"]
                before_by_id = {w["id"]: w for w in elements}
                moved: list[int] = []
                failures: list[str] = []
                for item in plan["moves"]:
                    wp = item["wp"]
                    old = before_by_id.get(wp["id"])
                    try:
                        resp = set_closed(op, wp["id"], closed_href, closed_title, status_order)
                        if resp.get("_links", {}).get("status", {}).get("title") != closed_title:
                            raise RuntimeError(f"read-back status is {resp.get('_links', {}).get('status', {}).get('title')}")
                        if old and (resp.get("subject") != old.get("subject")
                                    or resp.get("_links", {}).get("version") != old["_links"].get("version")):
                            raise RuntimeError("subject or version changed during status write")
                        moved.append(wp["id"])
                    except Exception as e:  # noqa: BLE001 - keep going, report per row
                        failures.append(f"#{wp['id']}: {e}")
                after = op.snapshot(args.project)
                after_els = after["_embedded"]["elements"]
                after_by_id = {w["id"]: w for w in after_els}
                print(f"changed: {len(moved)} work packages -> {closed_title}")
                if failures:
                    for f in failures:
                        print("FAILED:", f, file=sys.stderr)
                print(f"before: {status_counts(elements)}")
                print(f"after:  {status_counts(after_els)}")
                # Read back three moved rows from the server.
                for wp_id in moved[:3]:
                    got = op.get_wp(wp_id)
                    print(f"read-back #{got['id']} status={got['_links']['status']['title']} "
                          f"lockVersion={got['lockVersion']} subject={got['subject'][:60]}")
                # Prove nothing but status/lockVersion/updatedAt moved.
                unexpected = []
                for wp_id, old in before_by_id.items():
                    new = after_by_id.get(wp_id)
                    if new is None:
                        unexpected.append(f"#{wp_id} missing after write")
                        continue
                    for field in ("subject",):
                        if old.get(field) != new.get(field):
                            unexpected.append(f"#{wp_id} {field} changed")
                    for link in ("type", "status", "priority", "version", "parent"):
                        o = old.get("_links", {}).get(link)
                        n = new.get("_links", {}).get(link)
                        if link == "status":
                            continue
                        if o != n:
                            unexpected.append(f"#{wp_id} {link} link changed")
                if unexpected:
                    print("UNEXPECTED CHANGES:", "; ".join(unexpected[:20]), file=sys.stderr)
                    return 1
                not_closed = [i for i in moved if after_by_id.get(i, {}).get("_links", {}).get("status", {}).get("title") != closed_title]
                if not_closed:
                    print(f"read-back mismatch for {not_closed}", file=sys.stderr)
                    return 1
                return 1 if failures else 0
            finally:
                fcntl.flock(lock_fd, fcntl.LOCK_UN)
                os.close(lock_fd)
    except (ValueError, RuntimeError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
