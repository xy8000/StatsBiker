#!/usr/bin/env python3
"""Generate the component-to-code contract from Penpot (Q8 = a, Q7 = a).

Reads the live Penpot file V01.1 through the Penpot MCP `execute_code` tool
(the same helper scripts/check-tokens.py uses) and writes:
  docs/design-system/component-contract.json
  docs/design-system/component-contract.md

    python3 scripts/read-components.py                  # live read, write both files
    python3 scripts/read-components.py --dump-live raw.json
    python3 scripts/read-components.py --from-dump raw.json [--write]
    python3 scripts/read-components.py --print-probe
    python3 scripts/read-components.py --self-test

No live Penpot read happens in CI (Q7 = a): CI only reads the committed
JSON/MD through scripts/check-component-coverage.py. This script runs locally
or before a PR when the design file changes.

What is mechanical and what is editorial:
  * mechanical (from Penpot): component list, kind, boxes, variants and their
    boxes/tokens, overridable text layers, bound tokens, nested components,
    instance and frame counts, requirement index derived from curated IDs;
  * editorial (carried over from the committed contract keyed by designName):
    codeName, term, requirementIds, notes, and the gaps section. A new master
    the file has never seen gets a derived PascalCase codeName, its library
    name as term and no requirement IDs, and shows up as a coverage gap until
    a human curates it. That keeps regeneration from silently rewriting design
    decisions while still making new masters visible.
"""
from __future__ import annotations

import argparse
import datetime as _dt
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
import penpot_mcp  # noqa: E402

JSON_FILE = ROOT / "docs" / "design-system" / "component-contract.json"
MD_FILE = ROOT / "docs" / "design-system" / "component-contract.md"
SCHEMA = "statsbiker.design-system.component-contract/1.0"

PROBE_JS = r"""const file = penpot.currentFile;
const page = penpot.currentPage;
const children = page.children || [];
const board = children.find(s => s.name === 'COMPONENTS') || null;
const roots = children.filter(s => !board || s.id !== board.id);

function boxOf(shape) {
  const b = (shape && shape.bounds) || {};
  const w = shape && shape.width != null ? shape.width : (b.width || 0);
  const h = shape && shape.height != null ? shape.height : (b.height || 0);
  return { w: Math.round(w), h: Math.round(h) };
}

function compName(shape) {
  if (!shape) return null;
  let comp = shape.component;
  if (typeof comp === 'function') { try { comp = comp.call(shape); } catch (e) { comp = null; } }
  if (!comp) return null;
  return { designName: (comp.path ? comp.path + ' / ' : '') + comp.name, path: comp.path || '', name: comp.name || '' };
}

function treeInfo(shape) {
  const texts = [];
  const tokens = {};
  const nested = {};
  const seen = {};
  function visit(s, path) {
    if (!s) return;
    const p = path ? path + '/' + s.name : (s.name || '');
    if (s.type === 'text') {
      const sample = String(s.characters || s.text || '');
      const cut = sample.length > 40;
      texts.push({
        layer: p,
        sample: cut ? sample.slice(0, 40) + '...' : sample,
        font: String(s.fontSize || '') + '/' + String(s.fontWeight || ''),
        hidden: s.visible === false,
        sampleTruncated: cut,
      });
    }
    const bound = s.tokens || [];
    for (const t of bound) {
      const name = typeof t === 'string' ? t : (t && (t.name || t.tokenName || t)) || '';
      if (name) tokens[String(name)] = true;
    }
    const inst = s.type === 'instance' ? compName(s) : null;
    if (inst) nested[inst.designName] = true;
    for (const child of s.children || []) visit(child, p);
  }
  visit(shape, '');
  const uniqText = {};
  for (const t of texts) { if (!uniqText[t.layer]) uniqText[t.layer] = t; }
  return {
    texts: Object.keys(uniqText).sort().map(k => uniqText[k]),
    tokens: Object.keys(tokens).sort(),
    nested: Object.keys(nested).sort(),
  };
}

const usage = {};
for (const root of roots) {
  const count = (shape) => {
    if (!shape) return;
    if (shape.type === 'instance') {
      const c = compName(shape);
      if (c) {
        const u = usage[c.designName] || (usage[c.designName] = { instances: 0, frames: {} });
        u.instances += 1;
        u.frames[root.name] = true;
      }
    }
    for (const child of shape.children || []) count(child);
  };
  count(root);
}

const boardChildren = board ? (board.children || []).map(s => ({ name: s.name, type: s.type })) : [];

const components = (penpot.library.local.components || []).map(c => {
  const main = typeof c.mainInstance === 'function' ? c.mainInstance() : null;
  const info = treeInfo(main);
  const designName = (c.path ? c.path + ' / ' : '') + c.name;
  const props = c.variantProps && typeof c.variantProps === 'object' ? c.variantProps : null;
  const container = board ? (board.children || []).find(s => s.name === designName || s.name === c.name) : null;
  const variantBoards = container ? (container.children || []).filter(ch => ch.type !== 'text') : [];
  const family = !!(props && Object.keys(props).length) || variantBoards.length > 1;
  let variants = null;
  if (family) {
    const property = props && Object.keys(props).length ? Object.keys(props)[0] : 'Variant';
    const values = [];
    for (const vb of variantBoards) {
      let master = null;
      for (const ch of vb.children || []) { if (ch.type === 'instance') { master = ch; break; } }
      const vi = treeInfo(master || vb);
      values.push({
        value: props && props[property] != null ? String(props[property]) : String(vb.name || 'default'),
        box: boxOf(vb),
        tokens: vi.tokens,
        textDifferences: [],
      });
    }
    if (values.length) variants = { property: property, values: values };
  }
  const u = usage[designName] || { instances: 0, frames: {} };
  return {
    designName: designName,
    libraryPath: c.path || '',
    libraryName: c.name || '',
    kind: family ? 'variant-family' : 'single',
    box: boxOf(main || container),
    variants: variants,
    defaultVariant: props && Object.keys(props).length ? Object.keys(props)[0] + '=' + Object.values(props)[0] : null,
    texts: info.texts,
    tokens: info.tokens,
    nestedComponents: info.nested,
    instances: u.instances,
    framesPresentIn: Object.keys(u.frames).length,
  };
});

return {
  file: {
    name: file && file.name ? file.name : '',
    id: file && file.id ? file.id : '',
    page: page && page.name ? page.name : '',
    board: board ? board.name : 'COMPONENTS',
  },
  boardChildren: boardChildren,
  pagesRoots: roots.length,
  components: components,
};
"""


def pascal(name: str) -> str:
    parts = re.split(r"[^A-Za-z0-9]+", name)
    return "".join(p[:1].upper() + p[1:] for p in parts if p)


def normalize_variant(c: dict, overlay: dict | None) -> dict:
    """Map one raw component record to the contract schema."""
    design_name = str(c.get("designName", ""))
    library_name = str(c.get("libraryName") or design_name.split(" / ")[-1])
    library_path = str(c.get("libraryPath") or (design_name.rsplit(" / ", 1)[0] if " / " in design_name else ""))
    code_name = (overlay or {}).get("codeName") or pascal(library_name)
    term = (overlay or {}).get("term") or library_name.replace("-", " ")

    texts = sorted(
        [
            {
                "layer": str(t.get("layer", "")),
                "sample": str(t.get("sample", "")),
                "font": str(t.get("font", "")),
                "hidden": bool(t.get("hidden", False)),
                "sampleTruncated": bool(t.get("sampleTruncated", False)),
            }
            for t in (c.get("texts") or [])
        ],
        key=lambda t: t["layer"],
    )
    tokens = sorted({str(t) for t in (c.get("tokens") or [])})
    nested = sorted({str(n) for n in (c.get("nestedComponents") or [])})

    variants = None
    raw_variants = c.get("variants")
    states_present: list[str] = []
    default_variant = c.get("defaultVariant")
    if isinstance(raw_variants, dict) and raw_variants.get("values"):
        values = []
        for v in raw_variants["values"]:
            values.append(
                {
                    "value": str(v.get("value", "")),
                    "box": {
                        "w": int((v.get("box") or {}).get("w", 0)),
                        "h": int((v.get("box") or {}).get("h", 0)),
                    },
                    "tokens": sorted({str(t) for t in (v.get("tokens") or [])}),
                    "textDifferences": v.get("textDifferences") or [],
                }
            )
            states_present.append(values[-1]["value"])
        variants = {"property": str(raw_variants.get("property", "Variant")), "values": values}
    else:
        states_present = ["default"]

    box = c.get("box") or {}
    record = {
        "designName": design_name,
        "libraryPath": library_path,
        "libraryName": library_name,
        "codeName": code_name,
        "term": term,
        "kind": str(c.get("kind", "single")),
        "box": {"w": int(box.get("w", 0)), "h": int(box.get("h", 0))},
        "variants": variants,
        "statesPresent": states_present,
        "libraryDefaultVariant": default_variant,
        "overridableText": texts,
        "tokens": tokens,
        "requirementIds": sorted({str(r) for r in ((overlay or {}).get("requirementIds") or [])}),
        "nestedComponents": nested,
        "usage": {
            "instances": int(c.get("instances", 0)),
            "framesPresentIn": int(c.get("framesPresentIn", 0)),
        },
        "notes": str((overlay or {}).get("notes", "")),
    }
    return record


def build_contract(dump: dict, existing: dict | None, generated_at: str) -> dict:
    overlay = {}
    if existing:
        for comp in existing.get("components") or []:
            if comp.get("designName"):
                overlay[str(comp["designName"])] = comp

    components = [normalize_variant(c, overlay.get(str(c.get("designName", "")))) for c in (dump.get("components") or [])]
    components.sort(key=lambda c: c["designName"])

    requirement_index: dict[str, list[str]] = {}
    for comp in components:
        for req in comp["requirementIds"]:
            requirement_index.setdefault(req, []).append(comp["designName"])
    requirement_index = {k: sorted(v) for k, v in sorted(requirement_index.items())}

    single = [c for c in components if not c["variants"]]
    families = [c for c in components if c["variants"]]
    variant_boards = sum(len(c["variants"]["values"]) for c in families)
    all_tokens = sorted({t for c in components for t in c["tokens"]})
    with_instances = [c for c in components if c["usage"]["instances"] > 0]
    without_instances = [c for c in components if c["usage"]["instances"] == 0]
    zero_tokens = [c for c in components if not c["tokens"]]
    with_req = [c for c in components if c["requirementIds"]]
    without_req = [c for c in components if not c["requirementIds"]]
    board_children = dump.get("boardChildren") or []
    caption_strips = sum(
        1 for b in board_children if str(b.get("name", "")).startswith("caption")
    )
    text_layers = sum(1 for b in board_children if b.get("type") == "text")

    counts = {
        "libraryComponents": len(components),
        "singleMasters": len(single),
        "variantFamilies": len(families),
        "variantMasterBoards": variant_boards,
        "masterBoardsTotal": len(single) + variant_boards,
        "boardChildren": len(board_children),
        "captionStrips": caption_strips,
        "boardTextLayers": text_layers,
        "componentsWithInstances": len(with_instances),
        "componentsWithoutInstances": len(without_instances),
        "instancesTotal": sum(c["usage"]["instances"] for c in components),
        "distinctTokensReferenced": len(all_tokens),
        "componentsWithZeroTokens": [c["designName"] for c in zero_tokens],
        "componentsWithRequirement": len(with_req),
        "componentsWithoutRequirement": len(without_req),
        "pagesRoots": int(dump.get("pagesRoots", 0)),
    }

    file_block = dump.get("file") or {}
    contract = {
        "schema": SCHEMA,
        "generatedAt": generated_at,
        "file": {
            "name": str(file_block.get("name", "")),
            "id": str(file_block.get("id", "")),
            "page": str(file_block.get("page", "")),
            "board": str(file_block.get("board", "COMPONENTS")),
        },
        "sources": {
            "live": (
                "Penpot plugin API read of V01.1 / COMPONENTS (components, variants, "
                f"text layers, token bindings, instance usage), {generated_at}; no canvas writes, no export"
            ),
            "requirements": "docs/requirements.md (feature rows, NFR rows, DSN-01..DSN-10 design features)",
            "tokens": (
                "penpot.library.local.tokens sets read by scripts/check-tokens.py "
                "(core + zone + theme.dark/theme.light)"
            ),
        },
        "conventions": {
            "designName": "exactly the library name in the file: '<path> / <name>' under cmp, bare name otherwise",
            "term": "vocabulary of docs/requirements.md (dialog, sheet, screen header, nav rail, bottom bar, list tile, segmented control, stepper, chip, notice, ...)",
            "scale": "'scale' is the Skalierung value (% FTP, WKT-29); 'scale-stepper' is its control",
            "cluster": "'local cluster' or 'cluster' - never 'server' (there is no server, PLT-06)",
            "overridableText": "every text layer of a master; layer = path inside the master, sample = master copy (longer than 40 characters is cut and ends with an ellipsis, sampleTruncated = true), font = fontSize/fontWeight, hidden = visible false in the master",
            "tokens": "unique token names bound anywhere in the master tree (shape.tokens); masters rebuilt early may ship raw hex - listed per component",
            "requirementIds": "feature IDs, NFR IDs and design features (DSN-01..DSN-10) from docs/requirements.md whose surface this master serves",
            "usage": "instances = instance shapes at any depth on the page roots (nested copies included); framesPresentIn = distinct root frames containing an instance",
            "variants": "property = the Penpot variant property name; values = the main-instance values present in the file; textDifferences = layers whose sample or visibility differs from the base master",
            "statesPresent": "state values actually present in the file: variant values for a variant family, ['default'] for a single master",
            "libraryDefaultVariant": "the variant the library's components entry reports (variantProps); null for single masters",
        },
        "counts": counts,
        "components": components,
        "requirementIndex": requirement_index,
        "gaps": merge_gaps(existing.get("gaps") if existing else None, without_req, components),
    }
    return contract


def merge_gaps(existing_gaps: dict | None, without_req: list[dict], components: list[dict]) -> dict:
    """Keep curated gap prose, add any newly un-curated master mechanically."""
    gaps = dict(existing_gaps or {})
    masters = list(gaps.get("mastersWithoutRequirement") or [])
    listed = {str(m.get("designName")) for m in masters}
    for comp in without_req:
        if comp["designName"] not in listed:
            masters.append(
                {
                    "designName": comp["designName"],
                    "codeName": comp["codeName"],
                    "instances": comp["usage"]["instances"],
                    "frames": comp["usage"]["framesPresentIn"],
                    "reason": "No requirement ID curated yet - map it to a requirement row or retire it from COMPONENTS.",
                }
            )
    gaps.setdefault("requirementsWithoutMaster", [])
    structural = list(gaps.get("structuralGaps") or [])
    zero_tokens = [c["designName"] for c in components if not c["tokens"]]
    note = f"Masters that reference zero tokens: {', '.join(f'`{n}`' for n in zero_tokens)}."
    if zero_tokens and not any("zero tokens" in s for s in structural):
        structural.append(note)
    gaps["mastersWithoutRequirement"] = masters
    gaps["structuralGaps"] = structural
    return gaps


def derive_gaps(without_req: list[dict], components: list[dict]) -> dict:
    """Mechanical gap skeleton; the curated reasons come from the committed file."""
    structural = []
    zero_tokens = [c["designName"] for c in components if not c["tokens"]]
    if zero_tokens:
        structural.append(f"Masters that reference zero tokens: {', '.join(f'`{n}`' for n in zero_tokens)}.")
    return {
        "mastersWithoutRequirement": [
            {
                "designName": c["designName"],
                "codeName": c["codeName"],
                "instances": c["usage"]["instances"],
                "frames": c["usage"]["framesPresentIn"],
                "reason": "No requirement ID curated yet - map it to a requirement row or retire it from COMPONENTS.",
            }
            for c in without_req
        ],
        "requirementsWithoutMaster": [],
        "structuralGaps": structural,
    }


def _md_cell(value: str) -> str:
    return value.replace("|", "\\|").replace("\n", " ")


def render_markdown(contract: dict) -> str:
    counts = contract["counts"]
    file_block = contract["file"]
    components = contract["components"]
    lines = [
        "# Component-to-code contract — StatsBiker design system",
        "",
        f"Read from the live Penpot file **{file_block['name']}** (`{file_block['id']}`), "
        f"page `{file_block['page']}`, board `{file_block['board']}`, on {contract['generatedAt']} "
        "through the plugin API. No canvas writes, no export. Machine-readable twin: "
        "[`component-contract.json`](component-contract.json).",
        "",
        "Generated by `scripts/read-components.py` from the same read as the JSON; do not edit by hand.",
        "",
        "## What is in the file",
        "",
        f"- **{counts['libraryComponents']} library components** = **{counts['singleMasters']} single masters** "
        f"+ **{counts['variantFamilies']} variant families**. The families hold **{counts['variantMasterBoards']} variant "
        f"master boards**, so the board carries **{counts['masterBoardsTotal']} master boards** in total.",
        f"- `COMPONENTS` children: **{counts['boardChildren']}** = {counts['singleMasters']} single masters + "
        f"{counts['variantFamilies']} variant container boards + {counts['captionStrips']} `caption / …` strips + "
        f"{counts['boardTextLayers']} `Text` layers.",
        f"- **{counts['componentsWithInstances']} of {counts['libraryComponents']}** components are used by at least one frame; "
        f"**{counts['componentsWithoutInstances']} have 0 instances**. Total instance shapes on the "
        f"{counts['pagesRoots']} page roots: **{counts['instancesTotal']}** (nested copies included).",
        f"- **{counts['libraryComponents'] - counts['componentsWithoutRequirement']} of {counts['libraryComponents']}** masters map "
        f"to at least one requirement ID from `docs/requirements.md`; **{counts['componentsWithoutRequirement']} map to none** "
        "(see *Gaps*).",
        f"- Distinct tokens referenced by masters: **{counts['distinctTokensReferenced']}**; "
        f"**{len(counts['componentsWithZeroTokens'])}** masters reference none.",
        "",
        "## Vocabulary",
        "",
        "Terms follow `docs/requirements.md`; the file's `cmp / …` names are the design names, the `codeName` is the proposed code component name.",
        "",
        "| Term (requirements) | Masters in the file | Proposed code components |",
        "|---|---|---|",
    ]

    by_term: dict[str, list[dict]] = {}
    for comp in components:
        by_term.setdefault(comp["term"] or comp["libraryName"], []).append(comp)
    for term in sorted(by_term):
        group = by_term[term]
        masters = ", ".join(f"`{c['designName']}`" for c in group)
        codes = ", ".join(f"`{c['codeName']}`" for c in group)
        lines.append(f"| {_md_cell(term)} | {masters} | {codes} |")

    lines += [
        "",
        "## How each record is written",
        "",
        "- **Design name** — exactly the library name in the file: `cmp / <name>`, or the bare name when the library path is empty.",
        "- **Kind / box** — single master or variant family; base master box (width × height in px).",
        "- **Variants and states** — the variant property and every value whose main instance exists in the file; a single master has the one state `default`.",
        "- **Overridable text** — every text layer of the master: layer path, sample copy, fontSize/fontWeight, and `hidden`.",
        "- **Tokens referenced** — unique token names bound anywhere in the master tree. A master with raw hex is flagged.",
        "- **Requirements served** — feature, NFR and DSN IDs from `docs/requirements.md`.",
        "- **Instances** — instance shapes on the page at any depth and the distinct frames they appear in.",
        "- **Nested instances** — components instantiated inside this master; listed where present.",
        "",
    ]

    def category(comp: dict) -> str:
        name = comp["libraryName"]
        if any(k in name for k in ("shell", "header", "topbar", "nav-rail", "bottom-bar", "tab-bar")):
            return "Shells and chrome"
        if any(k in name for k in ("dialog", "sheet", "notice")):
            return "Dialogs, sheets and notices"
        if any(k in name for k in ("button", "menu", "segmented", "switch", "stepper", "chip", "toggle")):
            return "Controls"
        return "Rows, tiles, tables and data"

    for section in ["Shells and chrome", "Controls", "Dialogs, sheets and notices", "Rows, tiles, tables and data"]:
        group = [c for c in components if category(c) == section]
        if not group:
            continue
        lines += [f"## {section}", ""]
        for comp in group:
            lines.append(f"### `{comp['designName']}` → `{comp['codeName']}`")
            lines.append("")
            box = comp["box"]
            lines.append(
                f"- **Term / kind:** {comp['term']} · {comp['kind']} · {box['w']} × {box['h']}"
            )
            if comp["variants"]:
                prop = comp["variants"]["property"]
                values = ", ".join(
                    f"{v['value']} ({v['box']['w']} × {v['box']['h']})" for v in comp["variants"]["values"]
                )
                lines.append(
                    f"- **Variant property:** `{prop}` → {values} ({len(comp['variants']['values'])} variant masters)"
                )
                default = comp.get("libraryDefaultVariant")
                tail = f"; library default `{default}`" if default else ""
                lines.append(
                    f"- **States present:** {', '.join(f'`{s}`' for s in comp['statesPresent'])} "
                    f"({len(comp['statesPresent'])} variant masters{tail})"
                )
                per_variant = "; ".join(
                    f"`{v['value']}` → {', '.join(v['tokens']) if v['tokens'] else 'none'}"
                    for v in comp["variants"]["values"]
                )
                lines.append(f"- **Tokens per variant:** {per_variant}")
            else:
                lines.append("- **States present:** `default` (no variant property)")
            if comp["overridableText"]:
                parts = []
                for t in comp["overridableText"]:
                    hidden = " _hidden_" if t["hidden"] else ""
                    parts.append(f"`{t['layer']}` ({t['font']}, \"{t['sample']}\"){hidden}")
                lines.append(f"- **Overridable text:** {' · '.join(parts)}")
            else:
                lines.append("- **Overridable text:** _none_")
            if comp["tokens"]:
                lines.append(f"- **Tokens referenced:** {', '.join(f'`{t}`' for t in comp['tokens'])}")
            else:
                lines.append("- **Tokens referenced:** _none (raw hex)_")
            if comp["nestedComponents"]:
                lines.append(
                    f"- **Nested instances:** {', '.join(f'`{n}`' for n in comp['nestedComponents'])}"
                )
            reqs = ", ".join(f"`{r}`" for r in comp["requirementIds"]) if comp["requirementIds"] else "_none_"
            lines.append(f"- **Requirements served:** {reqs}")
            usage = comp["usage"]
            lines.append(
                f"- **Instances:** {usage['instances']} in {usage['framesPresentIn']} frames"
            )
            if comp["notes"]:
                lines.append(f"- **Notes:** {comp['notes']}")
            lines.append("")

    gaps = contract.get("gaps") or {}
    if gaps.get("mastersWithoutRequirement") or gaps.get("requirementsWithoutMaster") or gaps.get("structuralGaps"):
        lines += ["## Gaps", ""]
        masters = gaps.get("mastersWithoutRequirement") or []
        if masters:
            lines += ["### Masters that map to no requirement", "", "| Master | Code component | Instances / frames | Note |", "|---|---|---|---|"]
            for gap in masters:
                lines.append(
                    f"| `{gap.get('designName', '')}` | `{gap.get('codeName', '')}` | "
                    f"{gap.get('instances', 0)} / {gap.get('frames', 0)} | {_md_cell(str(gap.get('reason', '')))} |"
                )
            lines.append("")
        missing = gaps.get("requirementsWithoutMaster") or []
        if missing:
            lines += ["### Requirements that need a component the file does not have", ""]
            for index, gap in enumerate(missing, start=1):
                reqs = ", ".join(f"`{r}`" for r in (gap.get("requirementIds") or []))
                lines.append(f"{index}. **{reqs} — missing master: {gap.get('missingMaster', '?')}.** "
                             f"{gap.get('need', '')} *Evidence:* {gap.get('evidence', '')}")
            lines.append("")
        structural = gaps.get("structuralGaps") or []
        if structural:
            lines += ["### Structural and naming gaps (found while reading)", ""]
            for index, gap in enumerate(structural, start=1):
                lines.append(f"{index}. {gap}")
            lines.append("")

    lines += [
        "## Requirements index",
        "",
        "Every requirement ID named above, with the masters that serve it.",
        "",
        "| Requirement | Masters |",
        "|---|---|",
    ]
    for req, masters in (contract.get("requirementIndex") or {}).items():
        lines.append(f"| `{req}` | {', '.join(f'`{m}`' for m in masters)} |")

    lines += [
        "",
        "---",
        "",
        "## Sources and method",
        "",
        f"- **Live read ({contract['generatedAt']}):** `penpot.library.local.components` (library entries; "
        "`mainInstance()`, `variantProps`, `path`/`name`); variant main instances enumerated from the children of each "
        "container board; every master tree walked for text layers (`type === 'text'`), `shape.tokens` and `visible`; "
        f"instance counts from a walk of all {counts['pagesRoots']} page roots excluding `COMPONENTS`, attributing each "
        "instance to `component().path/name`.",
        "- **Requirements:** IDs from the feature tables, the NFR table and the DSN table of `docs/requirements.md`.",
        "- **Rebuild:** `python3 scripts/read-components.py` (Penpot MCP `execute_code`); "
        "`docs/design-system/component-contract.json` is generated and this markdown is generated from the same data, "
        "so the two cannot drift apart. CI never performs the live read (Q7 = a); "
        "`scripts/check-component-coverage.py` gates the committed contract.",
        "",
    ]
    return "\n".join(lines)


# --- self-test -------------------------------------------------------------- #

def _fixture_dump() -> dict:
    return {
        "file": {"name": "V01.1", "id": "file-id", "page": "Page 1", "board": "COMPONENTS"},
        "boardChildren": [
            {"name": "cmp / button-primary", "type": "board"},
            {"name": "cmp / segmented", "type": "board"},
            {"name": "caption / specs", "type": "text"},
            {"name": "Text", "type": "text"},
        ],
        "pagesRoots": 2,
        "components": [
            {
                "designName": "cmp / button-primary",
                "libraryPath": "cmp",
                "libraryName": "button-primary",
                "kind": "single",
                "box": {"w": 200, "h": 40},
                "variants": None,
                "defaultVariant": None,
                "texts": [
                    {"layer": "label", "sample": "Save", "font": "13/600", "hidden": False, "sampleTruncated": False}
                ],
                "tokens": ["color.accent.brand", "color.accent.on-brand"],
                "nestedComponents": [],
                "instances": 3,
                "framesPresentIn": 2,
            },
            {
                "designName": "cmp / segmented",
                "libraryPath": "cmp",
                "libraryName": "segmented",
                "kind": "variant-family",
                "box": {"w": 176, "h": 40},
                "variants": {
                    "property": "Mode",
                    "values": [
                        {"value": "SIM", "box": {"w": 176, "h": 40}, "tokens": ["color.accent.brand"], "textDifferences": []},
                        {"value": "ERG", "box": {"w": 176, "h": 40}, "tokens": ["color.bg.surface"], "textDifferences": []},
                    ],
                },
                "defaultVariant": "Mode=ERG",
                "texts": [{"layer": "opt-erg/Text", "sample": "ERG", "font": "13/600", "hidden": False, "sampleTruncated": False}],
                "tokens": ["color.accent.brand", "color.bg.surface"],
                "nestedComponents": [],
                "instances": 1,
                "framesPresentIn": 1,
            },
        ],
    }


def self_test() -> int:
    existing = {
        "components": [
            {"designName": "cmp / button-primary", "codeName": "ButtonPrimary", "term": "button", "requirementIds": ["PLT-15"], "notes": "curated"},
            {"designName": "cmp / segmented", "codeName": "SegmentedControl", "term": "segmented control", "requirementIds": ["WKT-17"], "notes": "curated variant"},
        ],
        "gaps": {"mastersWithoutRequirement": [], "requirementsWithoutMaster": [], "structuralGaps": []},
    }
    contract = build_contract(_fixture_dump(), existing, "2026-12-16")
    failures = []
    if contract["counts"]["libraryComponents"] != 2:
        failures.append("libraryComponents")
    if contract["counts"]["variantFamilies"] != 1 or contract["counts"]["variantMasterBoards"] != 2:
        failures.append("variant counts")
    if contract["counts"]["componentsWithoutRequirement"] != 0:
        failures.append("requirement carry-over")
    if contract["components"][0]["codeName"] != "ButtonPrimary":
        failures.append("editorial codeName overlay")
    if contract["requirementIndex"].get("PLT-15") != ["cmp / button-primary"]:
        failures.append("requirement index")
    md = render_markdown(contract)
    if "`ButtonPrimary`" not in md or "Tokens per variant" not in md:
        failures.append("markdown rendering")
    # A new master without an overlay must get a derived name and visible gap.
    dump = _fixture_dump()
    dump["components"].append(
        {
            "designName": "cmp / new-thing", "libraryPath": "cmp", "libraryName": "new-thing",
            "kind": "single", "box": {"w": 10, "h": 10}, "variants": None, "defaultVariant": None,
            "texts": [], "tokens": [], "nestedComponents": [], "instances": 0, "framesPresentIn": 0,
        }
    )
    fresh = build_contract(dump, existing, "2026-12-16")
    new = [c for c in fresh["components"] if c["designName"] == "cmp / new-thing"][0]
    if new["codeName"] != "NewThing" or new["requirementIds"]:
        failures.append("new component derivation")
    if not fresh["gaps"]["mastersWithoutRequirement"]:
        failures.append("new component gap")
    if not {"codeName", "usage", "tokens", "variants", "overridableText"} <= set(new):
        failures.append("schema keys")

    if failures:
        print(f"read-components self-test: FAIL ({', '.join(failures)})", file=sys.stderr)
        return 1
    print("read-components self-test: PASS (fixture builder, editorial overlay, new-master gap, markdown)")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--mcp-url", help="Penpot MCP endpoint (default: config or $PENPOT_MCP_URL)")
    ap.add_argument("--timeout", type=float, default=120.0)
    ap.add_argument("--dump-live", metavar="FILE", help="save the raw Penpot read to FILE")
    ap.add_argument("--from-dump", metavar="FILE", help="build from a saved raw read (no network)")
    ap.add_argument("--write", action="store_true", help="write the JSON and markdown (default when not dumping/probing)")
    ap.add_argument("--print-probe", action="store_true", help="print the JS sent to execute_code")
    ap.add_argument("--generated-at", default=None)
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args(argv)

    if args.print_probe:
        print(PROBE_JS)
        return 0
    if args.self_test:
        return self_test()

    if args.from_dump:
        dump = json.loads(Path(args.from_dump).read_text(encoding="utf-8"))
        if not dump.get("components"):
            print(f"{args.from_dump}: no components in dump", file=sys.stderr)
            return 2
    else:
        try:
            url = penpot_mcp.resolve_url(args.mcp_url)
            dump = penpot_mcp.execute_code(url, PROBE_JS, args.timeout, client_name="read-components")
        except Exception as exc:  # noqa: BLE001 - one clear transport failure line
            print(f"TRANSPORT: {exc}", file=sys.stderr)
            print("No contract written. Is the Penpot plugin tab connected and awake?", file=sys.stderr)
            return 2
        if not isinstance(dump, dict) or "components" not in dump:
            print("execute_code returned no component read", file=sys.stderr)
            return 2

    if args.dump_live:
        Path(args.dump_live).write_text(json.dumps(dump, indent=2) + "\n", encoding="utf-8")
        print(f"wrote {args.dump_live}")

    if args.from_dump and not args.write:
        stamp = args.generated_at or _dt.date.today().isoformat()
        existing = json.loads(JSON_FILE.read_text(encoding="utf-8")) if JSON_FILE.is_file() else None
        contract = build_contract(dump, existing, stamp)
        print(f"DRY RUN: {contract['counts']['libraryComponents']} components, "
              f"{contract['counts']['variantFamilies']} variant families "
              f"({len(render_markdown(contract))} markdown chars); pass --write to update both files")
        return 0

    stamp = args.generated_at or _dt.date.today().isoformat()
    existing = json.loads(JSON_FILE.read_text(encoding="utf-8")) if JSON_FILE.is_file() else None
    contract = build_contract(dump, existing, stamp)
    JSON_FILE.parent.mkdir(parents=True, exist_ok=True)
    JSON_FILE.write_text(json.dumps(contract, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    MD_FILE.write_text(render_markdown(contract), encoding="utf-8")
    print(
        f"wrote {JSON_FILE.relative_to(ROOT)} and {MD_FILE.relative_to(ROOT)}: "
        f"{contract['counts']['libraryComponents']} components "
        f"({contract['counts']['singleMasters']} single + {contract['counts']['variantFamilies']} families)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
