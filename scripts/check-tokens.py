#!/usr/bin/env python3
"""Drift check between docs/design-system/tokens.json and the Penpot file.

The repo file is the contract the code consumes; the Penpot token catalog is the
source. This script re-reads the catalog through the Penpot MCP server (the same
`execute_code` plugin surface a designer uses) and exits non-zero when the two
disagree.

    python3 scripts/check-tokens.py                 # compare (live read)
    python3 scripts/check-tokens.py --write         # regenerate tokens.json from Penpot
    python3 scripts/check-tokens.py --from-dump d.json
    python3 scripts/check-tokens.py --dump-live d.json
    python3 scripts/check-tokens.py --print-probe   # print the JS the script sends

What counts as drift
--------------------
* missing   - a token or token set present in tokens.json but absent in Penpot
              (deleted, or renamed in the file)
* added     - a token or set present in Penpot but not in tokens.json
              (new, or renamed in the file)
* changed   - same name, different value or different token type
* theme     - theme list, group or set membership differs
* resolved  - the derived per-theme name -> value view disagrees with the sets

Exit codes: 0 no drift, 1 drift found, 2 transport or usage failure.

The MCP URL carries the Penpot user token (userToken query parameter). It is
resolved from --mcp-url, then $PENPOT_MCP_URL, then the `penpot:` block of
~/.hermes/config or /opt/data/config.yaml. It is never printed.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOKENS_FILE = ROOT / "docs" / "design-system" / "tokens.json"
SCHEMA = "statsbiker.design-system.tokens/1.0"
SET_ORDER = ["core", "zone", "theme.dark", "theme.light"]
CONFIG_CANDIDATES = [
    Path("/opt/data/config.yaml"),
    Path.home() / ".hermes" / "config.yaml",
]

PROBE_JS = """const cat = penpot.library.local.tokens;
return {
  file: penpot.currentFile && penpot.currentFile.name,
  sets: cat.sets.map(s => ({
    name: s.name,
    tokens: s.tokens.map(t => ({ name: t.name, type: t.type, value: t.value }))
  })),
  themes: cat.themes.map(t => ({
    name: t.name,
    group: t.group,
    sets: ((t.activeSets || []).map(x => x.name)).sort()
  }))
};"""


# --------------------------------------------------------------------------- #
# MCP client (streamable HTTP, JSON-RPC 2.0, SSE or JSON reply)
# --------------------------------------------------------------------------- #

def redact(url: str) -> str:
    return re.sub(r"(userToken=)[^&]+", r"\1<redacted>", url)


def resolve_url(explicit: str | None) -> str:
    if explicit:
        return explicit
    if os.environ.get("PENPOT_MCP_URL"):
        return os.environ["PENPOT_MCP_URL"]
    for cfg in CONFIG_CANDIDATES:
        if not cfg.is_file():
            continue
        text = cfg.read_text(encoding="utf-8", errors="replace")
        m = re.search(r"^  penpot:\s*$\n(?:^    .*\n)*?^    url:\s*[\"']?([^\"'\n]+)", text, re.M)
        if m:
            return m.group(1).strip()
    raise SystemExit("no Penpot MCP URL: pass --mcp-url or set PENPOT_MCP_URL")


def _parse_reply(raw: str, content_type: str, req_id: int) -> dict:
    if "text/event-stream" in content_type:
        chunks = []
        for line in raw.splitlines():
            if line.startswith("data:"):
                chunks.append(line[5:].strip())
        if not chunks:
            raise RuntimeError("empty SSE reply")
        data = "\n".join(chunks)
        msg = json.loads(data)
    else:
        msg = json.loads(raw)
    if msg.get("id") not in (req_id, None):
        raise RuntimeError(f"unexpected reply id {msg.get('id')}")
    if "error" in msg:
        raise RuntimeError(f"MCP error: {msg['error'].get('message', msg['error'])}")
    return msg


def mcp_post(url: str, payload: dict, session: str | None, timeout: float):
    body = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(url, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Accept", "application/json, text/event-stream")
    if session:
        req.add_header("Mcp-Session-Id", session)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        ctype = resp.headers.get("Content-Type", "")
        sid = resp.headers.get("Mcp-Session-Id") or session
        raw = resp.read().decode("utf-8", errors="replace")
    return _parse_reply(raw, ctype, payload["id"]), sid


def live_read(url: str, timeout: float) -> dict:
    """Read the token catalog through the Penpot MCP `execute_code` tool."""
    try:
        init, session = mcp_post(
            url,
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": {"name": "check-tokens", "version": "1.0"},
                },
            },
            None,
            timeout,
        )
        _ = init  # handshake only; the catalog read is the real gate
        msg, _ = mcp_post(
            url,
            {
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {"name": "execute_code", "arguments": {"code": PROBE_JS}},
            },
            session,
            timeout,
        )
    except urllib.error.HTTPError as exc:
        raise RuntimeError(f"MCP HTTP {exc.code} at {redact(url)}") from None
    except urllib.error.URLError as exc:
        raise RuntimeError(f"cannot reach MCP at {redact(url)}: {exc.reason}") from None

    content = msg.get("result", {}).get("content") or []
    text = "".join(part.get("text", "") for part in content if part.get("type") == "text").strip()
    if not text:
        raise RuntimeError("execute_code returned no text")
    try:
        outer = json.loads(text)
    except json.JSONDecodeError:
        raise RuntimeError(f"execute_code did not return JSON: {text[:300]}") from None
    if not isinstance(outer, dict) or "result" not in outer:
        raise RuntimeError(f"execute_code returned no result: {text[:300]}")
    live = outer["result"]
    if not isinstance(live, dict) or "sets" not in live:
        raise RuntimeError(f"plugin answered without a token catalog: {text[:300]}")
    return live


# --------------------------------------------------------------------------- #
# Normalisation and derived views
# --------------------------------------------------------------------------- #

def normalize_sets(live: dict) -> dict:
    sets: dict[str, dict] = {}
    for s in live["sets"]:
        sets[s["name"]] = {
            str(t["name"]): {"type": str(t["type"]), "value": str(t["value"])}
            for t in s["tokens"]
        }
    return sets


def normalize_themes(live: dict) -> list[dict]:
    themes = []
    for t in live["themes"]:
        themes.append(
            {
                "name": str(t["name"]),
                "group": str(t.get("group") or ""),
                "sets": sorted(str(x) for x in (t.get("sets") or [])),
            }
        )
    themes.sort(key=lambda x: x["name"])
    return themes


def resolved_view(sets: dict[str, dict], themes: list[dict]) -> dict[str, dict]:
    """Per theme: token name -> value over the sets that theme carries."""
    out: dict[str, dict] = {}
    for theme in themes:
        vals: dict[str, str] = {}
        for set_name in theme["sets"]:
            for name, tok in sets.get(set_name, {}).items():
                vals[name] = tok["value"]
        out[theme["name"]] = dict(sorted(vals.items()))
    return out


def order_sets(sets: dict[str, dict]) -> dict[str, dict]:
    known = [n for n in SET_ORDER if n in sets]
    extra = sorted(n for n in sets if n not in SET_ORDER)
    return {n: dict(sorted(sets[n].items())) for n in known + extra}


def build_artifact(live: dict, generated_at: str) -> dict:
    sets = order_sets(normalize_sets(live))
    themes = normalize_themes(live)
    resolved = resolved_view(sets, themes)
    total = sum(len(v) for v in sets.values())
    return {
        "schema": SCHEMA,
        "generatedAt": generated_at,
        "file": live.get("file") or "",
        "source": (
            "penpot.library.local.tokens (TokenCatalog) read through the Penpot plugin API; "
            "value is the authored token value of its set, not a resolved canvas colour"
        ),
        "regenerate": "python3 scripts/check-tokens.py --write",
        "naming": "docs/penpot/tokens.md §13",
        "tokenCount": total,
        "countsBySet": {name: len(tokens) for name, tokens in sets.items()},
        "themes": themes,
        "sets": {name: {"tokens": tokens} for name, tokens in sets.items()},
        "resolved": resolved,
    }


# --------------------------------------------------------------------------- #
# Drift detection
# --------------------------------------------------------------------------- #

def compare(artifact: dict, live: dict) -> list[str]:
    drift: list[str] = []

    exp_sets = {name: block["tokens"] for name, block in (artifact.get("sets") or {}).items()}
    act_sets = normalize_sets(live)
    exp_themes = sorted(
        (
            {"name": t["name"], "group": t.get("group", ""), "sets": sorted(t.get("sets") or [])}
            for t in (artifact.get("themes") or [])
        ),
        key=lambda x: x["name"],
    )
    act_themes = normalize_themes(live)

    for name in sorted(set(exp_sets) - set(act_sets)):
        drift.append(f"missing  set {name!r} is in tokens.json but not in Penpot")
    for name in sorted(set(act_sets) - set(exp_sets)):
        drift.append(f"added    set {name!r} is in Penpot ({len(act_sets[name])} tokens) but not in tokens.json")

    for name in sorted(set(exp_sets) & set(act_sets)):
        exp, act = exp_sets[name], act_sets[name]
        for tok in sorted(set(exp) - set(act)):
            drift.append(f"missing  {name}/{tok} is in tokens.json but not in Penpot (deleted or renamed)")
        for tok in sorted(set(act) - set(exp)):
            drift.append(f"added    {name}/{tok} is in Penpot but not in tokens.json (new or renamed)")
        for tok in sorted(set(exp) & set(act)):
            if exp[tok]["type"] != act[tok]["type"]:
                drift.append(
                    f"changed  {name}/{tok} type {exp[tok]['type']!r} -> {act[tok]['type']!r}"
                )
            if exp[tok]["value"] != act[tok]["value"]:
                drift.append(
                    f"changed  {name}/{tok} value {exp[tok]['value']!r} -> {act[tok]['value']!r}"
                )

    if exp_themes != act_themes:
        exp_by = {t["name"]: t for t in exp_themes}
        act_by = {t["name"]: t for t in act_themes}
        for tname in sorted(set(exp_by) | set(act_by)):
            e, a = exp_by.get(tname), act_by.get(tname)
            if e is None and a is not None:
                drift.append(f"theme    {tname!r} exists in Penpot ({a['sets']}) but not in tokens.json")
            elif a is None and e is not None:
                drift.append(f"theme    {tname!r} exists in tokens.json ({e['sets']}) but not in Penpot")
            elif e != a:
                drift.append(f"theme    {tname!r} {e} -> {a}")

    # Derived per-theme view must agree with the live sets, else the code-facing
    # half of the file has drifted even when the sets still match.
    exp_resolved = artifact.get("resolved") or {}
    act_resolved = resolved_view(act_sets, act_themes)
    for tname in sorted(set(exp_resolved) | set(act_resolved)):
        e, a = exp_resolved.get(tname) or {}, act_resolved.get(tname) or {}
        for tok in sorted(set(e) - set(a)):
            drift.append(f"resolved {tname}/{tok} is in tokens.json but resolves to nothing live")
        for tok in sorted(set(a) - set(e)):
            drift.append(f"resolved {tname}/{tok} resolves live to {a[tok]!r} but is missing in tokens.json")
        for tok in sorted(set(e) & set(a)):
            if e[tok] != a[tok]:
                drift.append(f"resolved {tname}/{tok} {e[tok]!r} -> {a[tok]!r}")

    # Bookkeeping numbers in the header must match the sets they describe.
    counts = {name: len(tokens) for name, tokens in act_sets.items()}
    total = sum(counts.values())
    if artifact.get("tokenCount") != total:
        drift.append(f"count    tokenCount {artifact.get('tokenCount')!r} -> {total}")
    if artifact.get("countsBySet") != counts:
        drift.append(f"count    countsBySet {artifact.get('countsBySet')!r} -> {counts}")
    if artifact.get("file") != (live.get("file") or ""):
        drift.append(f"file     {artifact.get('file')!r} -> {live.get('file')!r}")

    return drift


def summary(artifact: dict) -> str:
    counts = ", ".join(f"{k} {v}" for k, v in (artifact.get("countsBySet") or {}).items())
    themes = ", ".join(t["name"] for t in artifact.get("themes") or [])
    return (
        f"{artifact.get('file')}: {artifact.get('tokenCount')} tokens in "
        f"{len(artifact.get('countsBySet') or {})} sets ({counts}); themes: {themes}"
    )


# --------------------------------------------------------------------------- #

def main() -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--tokens", default=str(TOKENS_FILE), help="tokens.json path")
    ap.add_argument("--mcp-url", help="Penpot MCP endpoint (default: config or $PENPOT_MCP_URL)")
    ap.add_argument("--timeout", type=float, default=120.0, help="MCP request timeout in seconds")
    ap.add_argument("--write", action="store_true", help="rewrite tokens.json from the live read")
    ap.add_argument("--dump-live", metavar="FILE", help="save the raw live catalog read to FILE")
    ap.add_argument("--from-dump", metavar="FILE", help="compare against a saved live read, no network")
    ap.add_argument("--print-probe", action="store_true", help="print the JS sent to execute_code and exit")
    ap.add_argument("--generated-at", default=None, help="date stamp for --write (default: today)")
    args = ap.parse_args()

    if args.print_probe:
        print(PROBE_JS)
        return 0

    tokens_path = Path(args.tokens)
    if args.from_dump:
        live = json.loads(Path(args.from_dump).read_text(encoding="utf-8"))
    else:
        try:
            url = resolve_url(args.mcp_url)
            live = live_read(url, args.timeout)
        except Exception as exc:  # noqa: BLE001 - one clear transport failure line
            print(f"TRANSPORT: {exc}", file=sys.stderr)
            print(
                "No comparison made. Is the Penpot plugin tab connected and awake?",
                file=sys.stderr,
            )
            return 2

    if args.dump_live:
        Path(args.dump_live).write_text(json.dumps(live, indent=2) + "\n", encoding="utf-8")

    if args.write:
        stamp = args.generated_at or __import__("datetime").date.today().isoformat()
        artifact = build_artifact(live, stamp)
        tokens_path.parent.mkdir(parents=True, exist_ok=True)
        tokens_path.write_text(json.dumps(artifact, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"wrote {tokens_path.relative_to(ROOT) if tokens_path.is_relative_to(ROOT) else tokens_path}")
        print(f"OK {summary(artifact)}")
        return 0

    if not tokens_path.is_file():
        print(f"missing {tokens_path}; run with --write to create it", file=sys.stderr)
        return 2
    artifact = json.loads(tokens_path.read_text(encoding="utf-8"))
    drift = compare(artifact, live)
    if drift:
        print(f"DRIFT: {len(drift)} difference(s) between tokens.json and Penpot")
        for line in drift:
            print(f"  {line}")
        return 1
    print(f"OK tokens.json matches Penpot ({summary(artifact)}); 0 drift")
    return 0


if __name__ == "__main__":
    sys.exit(main())
