# DSN-12 — a library that could not load four of its files

Scope: `WKT-13` (*validate templates on load and report a failed import by its count — no per-file
reason — without hiding the rest of the library*). Two frames, one per client, built 2026-12-12 on
the phone library (`02 Choose workout`) and its laptop twin (`L01 Workouts`).

## Why this is a dialog and not a block — final, 2026-12-12

> The operator overruled the block below the same day: the failed import is a **dialog** (title,
> the count, one action) and after dismissing it nothing on the library refers to it — the header
> reads `8 templates`, not `8 templates · 4 could not load`. Both frames were rebuilt accordingly:
> 23 inline nodes removed per client, the library lifted 352 / 420 px, a 406×194 dialog on the
> laptop and a 358×194 one on the phone over a 0.45 scrim. **The per-file reasons are dropped from
> the requirement, not just from the drawing** (operator: *"Der Grund muss nicht pro Datei erfolgen.
> Wichtig. Das gilt nur für den Import."*): `WKT-13` now asks for the count, and `Could not load 4
> files` · `4 of 8 templates` · `OK` is the whole answer. `fixes-2026-12-12-eight.md` §4 has the
> boxes. **`§Frames` and `§Rules` below record the shipped dialog; `§Anatomy` and `§The four
> reasons` are kept as the removed build, each marked as such** — nothing there is on the canvas.

> **Earlier rationale — overturned 2026-12-12, kept as the record.** The two paragraphs below argued
> for the block and ruled the dialog out; the operator overruled both the same day. A dialog over a
> 0.45 scrim does not hide the list, and the requirement forbids hiding the library, not the dialog.
> The per-file list the second paragraph describes is no longer part of `WKT-13`.

The requirement forbids hiding the rest of the library, so neither a phone sheet (`DSN-05` pattern) nor
the laptop `cmp / dialog` is allowed: both cover the list the athlete needs to keep using. The
rejected files are therefore a **block at the top of the library**, above `YOUR WORKOUTS`, and
everything below it is the ordinary library — same rows, same 30/60/90/120 groups, nothing filtered,
dimmed or reordered.

`cmp / empty-state` is not the answer either (`§12.4`): it states one outcome once, and this surface is
a list keyed by file with a reason per file.

## Frames

| frame | box | shows |
|---|---|---|
| `DSN-12 · Library error — phone` | 414, 22 348 · 390×844 | `Workouts` / `8 templates`; the 358×194 dialog (`Could not load 4 files` / `4 of 8 templates` / `OK`) — the earlier build's `COULD NOT LOAD · 4 FILES` block with four 80-high rows and its fix line are gone; `YOUR WORKOUTS`, one own template, then the 30-minute group running off the frame edge |
| `DSN-12 · Library error — laptop` | 1 488, 23 272 · 1440×900 | nav rail with **Workouts** active; same header line and the same dialog (406×194); `YOUR WORKOUTS` + the 30 and 60-minute groups |

Both sit in band C on columns the grid already had free beside the `DSN-04` detail rows, so no board
moved (`page-order.md`). Those boxes are the **build-day** positions; re-measured on the canvas
2026-12-14 (`V01.1`, `Page 1`) the phone frame sits at `0, 11 504` (390×844) and the laptop at
`438, 2 928` (1440×900) — the 2026-12-13 re-layout moved them, not a copy change.

## Anatomy

> **Earlier build — removed from the canvas 2026-12-12. Do not read this as current.** The table and
> the laptop row below are the inline block that was deleted from both clients (23 nodes each: dot,
> label, rule, four `bg/bar/name/reason/loc` rows). Re-read on the canvas 2026-12-14: neither frame
> carries the label, a file name, a reason, a location or a fix line, so not one measurement below can
> be taken off a frame today. The shipped answer is the dialog — `§Frames` above and
> `fixes-2026-12-12-eight.md` §4.

Phone, 16 px inset, 358-wide rows, radius 8, fill `#161b22`:

| element | box (local to the frame) | type |
|---|---|---|
| danger dot | 16, 85 · 6×6 | `#FF6B6B` ellipse |
| section label | 28, 80 · 344×16 | 11/400 `#A7B1C0`, caps |
| rule | 16, 92 · 358×1 | `#2A3340` |
| row | 16, 108 / 196 / 284 / 372 · 358×80 | board, radius 8 |
| row bar | 16, same y · 3×80 | `#FF6B6B` |
| file name | 32, y+8 · 326×22 | 15/600 `#F2F5F9` |
| reason | 32, y+30 · 326×32 | 12/400 `#A7B1C0` |
| location | 32, y+62 · 326×14 | 11/400 `#6E7A8A` |
| fix line | 16, 464 · 358×32 | 12/400 `#A7B1C0` |

Laptop, 264 px content inset, 1152-wide rows, height 64: name at `288, y+8` (18/600, 700 wide),
reason at `288, y+34` (13/400, 860 wide), location right-aligned in its own box at `1300, y+24`
(11/400, 92 wide). Rows at local `y 112 / 184 / 256 / 328`; fix line at `264, 404`.

## The four reasons

> **Dropped requirement, not current copy.** These four sentences were the block's per-file reasons.
> The operator dropped the per-file reason on 2026-12-12 (*"Der Grund muss nicht pro Datei erfolgen.
> Wichtig. Das gilt nur für den Import."*) and `WKT-13` now asks for the count alone
> (`docs/requirements.md:278`), so no file name, reason, location or fix line appears on either
> frame. The table is kept as the record of the requirement that was withdrawn, not as copy to apply.

| file | row text | §8.2 failure |
|---|---|---|
| `threshold-2x15.yaml` | `Segment 3 is 0:00 — give it a length, or delete it.` | zero-length segment |
| `microbursts-30-30.yaml` | `Two repeat groups — a template may declare only one.` | multiple repeat groups |
| `over-under-3x12.yaml` | `Segment 3 has no target — set watts or % FTP.` | missing target |
| `sprint-ladder.yaml` | `Asks for FTP 300 W — the athlete FTP is 225 W. Change the file or the FTP.` | unreachable FTP reference |

Each row named the file, the line it failed on and what to do; the phone added
`nothing from this file was loaded`, and both clients closed the block with
`Fix the file where it sits — the library reloads when it changes.`

The `.yaml` extensions are illustrative: `docs/requirements.md` §8.2 fixes the template *model* and
says nothing about a file extension, and the folder belongs to the athlete.

## Rules applied

- **Semantic colour is never text tint.** The earlier block carried the state as a 6 px danger dot
  beside the label and a 3 px bar down each row, with every word in `text.primary` /
  `text.secondary`, so it survived greyscale. The shipped dialog keeps the rule the other way round —
  it has no colour-coded text at all: title, count and action in the ordinary inks.
- **The library is never hidden.** The dialog sits over a 0.45 scrim; nothing is filtered, reordered
  or trimmed — `YOUR WORKOUTS` and all four groups stay in the list underneath.
- **Counts agree across clients.** Both headers read `8 templates` — with no error count up there, per
  the 2026-12-12 overrule above. The count is the dialog's: `Could not load 4 files` over
  `4 of 8 templates`, the same four rejected files on both clients.

## Verified

Each frame was exported after its last edit and read clean: no clipped text, no overlap with another
board, 102 root boards at the time of that pass (167 now) with 0 overlapping pairs. The phone header
needed one adjustment — the `subtitle` node of `cmp / screen-header-phone` is hidden by default and
the title is 30 high, so the frame sets the title to 15/18 px and the subtitle to 11/13 px at `y 5`/
`y 27`, the same pair `DSN-04 · Detail — phone` uses.

**2026-12-14:** those sizes were re-applied after the copy regression reset them to the master's
24/600 + 13/400. Measured now: `title-block` `60,0` 246×48, `title` 15/600 `y 5` h 18, `subtitle`
11/400 `y 27` h 13, header still 358×48 — `fixes-2026-12-14-header-sizes.md`.

**2026-12-14, copy:** both headers were re-read on the canvas and already read the decided string —
`Workouts` over `8 templates` on both clients, no error count in the header, geometry untouched
(`t_9cd87488`). The two lines that still carried the earlier build's `8 templates · 4 could not load`
were this file's §Frames and §Rules; they now read `8 templates`, the dialog carrying the count.
Both frames exported: `exports/dsn-12-copy-phone.png`, `exports/dsn-12-copy-laptop.png`.

## Found on the way, fixed in the same pass

| frame | change |
|---|---|
| `L01 Workouts` | nav rail `active-bg` moved from the History slot (local `y 120`) to the Workouts slot (`y 72`) — the library screen was showing History as active |
| `L01 Workouts` | `action-new` (`New workout`, 160×40 at `1200, 12`) set `visible = false`: its destination was the in-app editor, WKT-15, deleted from the requirements on 2026-12-07 |

Still open: nine other laptop frames instance `cmp / nav-rail` and still show the History slot active,
because the bar is drawn inside the master. The durable fix is a rail without an active bar plus one
bar per frame — a sweep-sized change, recorded in `coverage-matrix.md` §13.4.
