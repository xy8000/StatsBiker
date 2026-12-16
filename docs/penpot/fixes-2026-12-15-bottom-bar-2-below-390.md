# `cmp / bottom-bar-2` below 390 — primary fixed 200, secondary shrinks to 62 @ 320 (2026-12-15)

File `V01.1`, page `Root Frame`, **170 roots**, **625 interactions** (506 navigate-to · 85
open-overlay · 34 close-overlay), **0 dangling**. Card `t_54cda024`, follow-up to `t_0f3da8d8`
(`fixes-2026-12-15-phone-frame-constraints.md` §5). No frame resized, no export files, no scratch
shape left.

## 1 · What was measured before the edit

Master `cmp / bottom-bar-2` (`8adcd522-75af-8031-8009-0e7e73ba93ce`, 390 × 88), **25 instance roots**
— 24 on frames plus the `COMPONENTS` sample — all at the drawn 390 read `16 | 132 | 26 | 200 | 16`
with labels `18/600`.

The master was a **flex row** (`justifyContent: start`, padding 16/16, `alignItems: end`, `wrap:
nowrap`) with `slot-secondary` `fix` 132 at 16 and `slot-primary` `fill` with `leftMargin 26`:

- **320**: slot-primary 130 wide (`16 | 132 | 26 | 130 | 16`) — 70 px below 200 and 2 px *narrower*
  than the secondary, reversing the hierarchy; labels still fit.
- **1920**: slot-primary stretched to 1730 (`16 … 1904`), secondary stayed at 16 — the pair split
  to the two ends, not the documented right-anchored 132 / 200 pair in `responsive.md` §9.

`responsive.md` §9 claimed `slot-secondary`/`slot-primary` `right` constraints, fixed 132 / 200,
"the floor is 390 … needs the R3 wrap". R3 has no bottom-bar rule, and the wrap is not expressible:

- stacked 56-high rows at 16 padding + 8 gap need a **≥ 152-high bar** against the fixed 88 (R5),
  so every bar would rise over the frame content on all 24 instances;
- full-width rows would drop the 132 / 200 slots (the hierarchy constant);
- Penpot has no width-conditional layout inside a master.

## 2 · Decision and master edit

**The primary never shrinks (200 is the hierarchy constant); the secondary absorbs the below-390
deficit and holds at the 320 floor.**

- The 200-wide primary holds its widest label `Pair 1 device` at 97.28 px ink (`18/600`), 51.36 px
  slack each side.
- Widest secondary label `Cancel` is 51.74 px (`18/600`), 5.13 px slack each side at 62.

Property writes only on the master (bar, `bar-edge`, label boxes and typography untouched):

| node | property | before | after |
| --- | --- | --- | --- |
| master root | `flex.justifyContent` | `start` | `end` |
| `slot-secondary` | `layoutChild.horizontalSizing` | `fix` | `fill` |
| `slot-secondary` | `layoutChild.maxWidth` | `null` | `132` |
| `slot-primary` | `layoutChild.horizontalSizing` | `fill` | `fix` (200, `leftMargin` 26 kept) |

## 3 · Read-back (later calls, fresh instances / clones)

| width | secondary | gap | primary | right inset | result |
|---:|---|---:|---|---:|---|
| 390 (drawn) | 132 at 16 | 26 | 200 at 174 | 16 | delta 0 on all 25 roots — boxes, labels and `textBounds` inks identical |
| 600 | 132 at 226 | 26 | 200 at 384 | 16 | pair right-anchored, pair width 358 |
| 1920 | 132 at 1546 | 26 | 200 at 1704 | 16 | matches documented §9 row (was 1730 split left) |
| 320 | 62 at 16 | 26 | 200 at 104 | 16 | `16 | 62 | 26 | 200 | 16`; 0 overlap, 0 overhang |

- `DSN-13 · Enter the code — phone` cloned at 320 × 927: bottom bar `0, 839` · 320 × 88;
  `slot-secondary` 16…78 (`Cancel` 51.74, 5.13 px slack each side), `slot-primary` 104…304 (`Pair`
  30.8, 84.6 each side).
- `DSN-13 · Incompatible peer — phone` cloned at 320 × 927: identical bar and slot numbers.
- Absolute label-fit limit with zero padding: `16 + 51.74 + 26 + 200 + 16 = 309.74` → **320 is the
  documented floor** (narrowest phone class). Below 320 the secondary label would overflow; no
  below-320 rule is stored.
- **Why not permit the shrinking primary** (the previous state): 130 at 320 (narrower than the
  secondary) and 1730 at 1920.

## 4 · Verification

- Baseline snapshot of all 25 instance subtrees taken before the edit, diffed in a **later** call:
  **0 geometry diffs, 0 ink diffs at 390**; only the intended layout properties differ on each copy
  (`slot-secondary` hs/maxWidth, `slot-primary` hs, flex `justifyContent`).
- Scratch instances/clones created at `x 7000–8800`, measured in later calls, deleted: page back to
  **170 roots**, **0 `TMP-`**, **625 interactions**, **0 dangling**; all 25 bottom-bar-2 instances
  read 390 · 132 / 200 at `16, 16` / `174, 16`.
- No export files written to `docs/penpot/exports`.

## 5 · Docs

- `responsive.md` §9 (row + bar-2/3 decision bullet + "cannot express" bullet) and a new
  2026-12-15 section at the end of the file carry the 320 floor and the shrink rule.
- `component-inventory.md` final-pass table row and bar-2 paragraph updated to the flex mechanism
  and the new floor.
- `fixes-2026-12-15-phone-frame-constraints.md` §5's "Also measured, not changed" note marked closed.
