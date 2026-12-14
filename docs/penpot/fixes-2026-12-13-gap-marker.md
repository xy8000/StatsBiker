# DSN-02/03 — the gap is drawn bare: `GAP 00:12` and its hint removed — 2026-12-13 (measured)

File `V01.1`, page `Root Frame`, **165 roots** · **443 links** (403 navigate / 29 open-overlay /
11 close-overlay, **0 dangling**) · page shapes **17 901 → 17 897** (5 removed, 1 added) ·
**no exports**. Task t_8b270a43.

Operator: *"GAP 00:12 kann incl. Hinweis raus. Die GAP gerne, aber ohne Hinweis."*
So the string and the sentence explaining it go; the marker that carries the gap stays, without any
text.

## Removed — 5 shapes in 2 frames

| frame | layer | text | why |
|---|---|---|---|
| `DSN-02 · Gap token — phone stats` | `stats / gap-token / gap-token-label` | `GAP 00:12` | the string |
| `DSN-02 · Gap token — phone stats` | `spacer / gap-note` | `12 s missing` | the hint |
| `DSN-02 · Gap token — phone stats` | `spacer / gap-note-2` | `after it: live` | the hint |
| `DSN-02 · Gap token — phone stats` | `spacer` (358×62 @ 16,694) | — | the emptied hint block, removed with its text (no fill, no other child) |
| `DSN-02 · Reconnected — laptop ride` | `graph / GAP 00:12` | `GAP 00:12` | the string |

## What stays, with coordinates

**Phone** — the `gap-token` chip is the marker. It kept its surface, radius and one dot:

| shape | frame | local | page | box |
|---|---|---|---|---|
| `gap-token` (`stats` child, absolute) | `DSN-02 · Gap token — phone stats` | `stats` 340,0 | 356,4096 | 18×18, r9, `#212936` |
| `gap-token / gap-dot` | same | chip 6,6 | 362,4102 | 6×6 ellipse, `#F5A524` |

The chip was 104×18 wrapping the text at the stats' origin (0,0), where it sat over the `NOW`
caption. With the text gone it is sized to the mark and moved to the top-right of the stats block,
flush with the block's 16 px content edge — it touches no ink: `caption-avg` ends at 320, `POWER`
starts at y 22.

**Laptop** — the graph band was already text-free after the removal and is unchanged:

| shape | local in `graph` | box | fill |
|---|---|---|---|
| `gap-hole` | 535,51 | 5×396 | `#161B22` |
| `gap-edge-l` | 534,51 | 1×396 | `#F5A524` |
| `gap-edge-r` | 541,51 | 1×396 | `#F5A524` |
| `gap-dot` | 546,57 | 6×6 | `#F5A524` |

## Sweep — where else the string could hide

All **17** `DSN-02`/`DSN-03` frames were read for text matching
`/gap|00:12|missing|after it|live|stale/`: the **gauge copies** (10 phone frames), the **stats rows**
and the **notice variants** (all four tones, seven frames) carry no second occurrence. The whole
page was then swept for `GAP 00:12`, `12 s missing` and `after it: live` — 0 hits.

Kept on purpose, because they are values and states rather than hints:
`DSN-02 · Locked — ride continues` (`1 gap in the record` · `23:36:48 – 23:37:00` · `00:12`),
`DSN-09` (`4 devices · 2 gaps · 48 entries`, `48 entries · 2 gaps`), `DSN-11`
(`gaps stay events`), `DSN-08` (`the ride is kept and the gap is marked`).

## Verification

- 0 remaining occurrences of the string and of both hint lines (whole-page text sweep, separate call).
- 0 overlaps among the frame's top-level children; inside `stats` the only overlaps are the
  pre-existing `current`/`unit` value-unit pairs. The chip is contained in `stats` to within the
  renderer's float (right edge 373.9999998 vs 373.9999924).
- 443 links before and after, 0 dangling. **The card's "488 links" does not match the file** — 443 is
  what a full page walk counts, before and after this pass; nothing added or removed a link.
- Frames not resized: `DSN-02 · Gap token — phone stats` 390×844, `DSN-02 · Reconnected — laptop ride`
  1440×900.
- The `spacer` removal is pixel-neutral: it carried no fill, and the bottom bar is absolute at y 756,
  so the flow ends at `stats` (y 678) and nothing moved.
- 0 exports.

## Docs updated

- `coverage-matrix.md` `DEV-06` (closed-feature table **and** the per-feature table): the evidence now
  names the bare marker instead of the removed string, and two claims the file contradicted are
  corrected — `GAP 00:12 · 12 s missing · after it: live` (gone) and the `Locked` frame's
  `No samples were invented while the radio was off.` (that sentence exists on no frame; the frame
  names the gap with `1 gap in the record` · its start/end · `00:12`).
- `requirements.md` `DEV-06` and the `DSN-02` index row claim no hint (they ask for start, end and
  cause), so no requirement text changed.
