#!/usr/bin/env python3
"""Minimal Penpot MCP client shared by the design scripts.

`scripts/check-tokens.py` (token drift) and `scripts/read-components.py`
(component contract) both talk to the Penpot MCP server's `execute_code` tool
over streamable HTTP JSON-RPC 2.0 (SSE or JSON reply). The MCP URL carries the
Penpot user token; it is resolved from an explicit argument, then
$PENPOT_MCP_URL, then the `penpot:` block of the local config, and is never
printed.

This module is only used by local/pre-PR runs. CI never performs a live Penpot
read (Q7 = a).
"""
from __future__ import annotations

import json
import os
import re
import urllib.error
import urllib.request
from pathlib import Path

CONFIG_CANDIDATES = [
    Path("/opt/data/config.yaml"),
    Path.home() / ".hermes" / "config.yaml",
]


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
        m = re.search(
            r"^  penpot:\s*$\n(?:^    .*\n)*?^    url:\s*[\"']?([^\"'\n]+)", text, re.M
        )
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
        msg = json.loads("\n".join(chunks))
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


def execute_code(
    url: str,
    code: str,
    timeout: float = 120.0,
    client_name: str = "penpot-script",
) -> dict:
    """Run `code` through the Penpot MCP `execute_code` tool.

    Returns the parsed `result` object the plugin answered with. Transport
    errors are raised as RuntimeError with the token redacted.
    """
    try:
        _, session = mcp_post(
            url,
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": {"name": client_name, "version": "1.0"},
                },
            },
            None,
            timeout,
        )
        msg, _ = mcp_post(
            url,
            {
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {"name": "execute_code", "arguments": {"code": code}},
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
    return outer["result"]
