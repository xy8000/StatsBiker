# DSN-04 · Pre-start — the numbers strip and the plan card adapt below 358 (2026-12-14)

File `V01.1`, page `Page 1`, **167 roots**, frame **390 × 844 unchanged**, **596 interactions before and
after**, no exports. Card `t_3201ef16`, found in `fixes-2026-12-13-dsn04-flow.md` § deviations 6.

The frame has been a flex column since `t_d4eb55de` and its device rows since `t_55d0c002` are
instances, so at a 320-wide frame the blocks get 288 px of card width. Two of them still drew at 358
inside: the `numbers` strip (3 × 112 + 2 × 10 = 356, cell 3 ending 68 px outside the card) and
`plan-card`'s children (`plan-rule` to 342, `plan-edit` ink to 338). Both now follow the card; the
action bar's primary button was re-anchored in the same pass because it overlapped `Back` by 58 px at
288 (see §4).

## 1 · The numbers strip — 3 drawn cells → flex row of three equal `fill` columns

`numbers-row` (0, 20 · 358 × 64) was nine absolute children: three `num-cell` rectangles 112 × 64 at
`0 / 122 / 244` with a `num-k` + `num-v` pair inside each at `+12, +10` / `+12, +26`. It is now a
**flex row** — `columnGap 10`, `rightPadding 2`, `alignItems stretch`, no wrap — over three `fill`
columns, each a flex column (`leftPadding 12`, `topPadding 10`, `rowGap 4`) holding its label and value.
The cell surface (fill `#161b22`, r8) moved onto the column board, exactly as the device cards took
their surface in `t_55d0c002`.

| element | drawn | now | delta |
|---|---|---|---|
| `numbers-row` | 358 × 64, 9 absolute children | flex row · `columnGap 10` · `rightPadding 2` | 9 → 3 children |
| `num-cell` 1…3 | rect 112 × 64 @ `0 / 122 / 244` | `num-col-1…3` board, same box, same fill + r8 | box 0 · type rect → board |
| `num-k` (11/400 `#a7b1c0`) | 92 × 12 @ `+12, +10` | **80** × 12 @ `+12, +10` | box −12, **ink unmoved** |
| `num-v` (18/600 `#f2f5f9`) | 92 × 24 @ `+12, +26` | **80** × 24 @ `+12, +26` | box −12, **ink unmoved** |

**Base 390 is delta 0.** The strip is `358 − 2 (rightPadding) − 2 × 10 (gaps) = 336 / 3 = 112` per
column, at `0 / 122 / 244` — the drawn cells exactly. All six inks keep their position and width:
`num-k` x **28 / 150 / 272** at y 519.28 (17.65 / 78.61 / 29.27 wide), `num-v` same x at y 535.18
(45.76 / 66.84 / 46.50 wide), measured from `textBounds`, not from the box. Only the text **boxes**
shrink 92 → 80; the copy is left-aligned, so no glyph moves.

At a 320-wide frame (card 288) the row is 288 and the columns are `288 − 2 − 20 = 266 / 3 = 88.67` at
`0 / 98.67 / 197.33`, right edge **286.01** — inside the card, 2 px of the drawn leftover preserved.

## 2 · `plan-card` — constraints, not a rebuild

The card keeps its `358 × 120` box and its six drawn children; five carry the wrong horizontal anchor
(4 × `left`, 1 × `left` for the right-hand `Edit`). Five writes, no geometry change at 390:

| child | drawn box (card-local) | constraint | at 288 |
|---|---|---|---|
| `plan-accent` | 0 · 4 × 120 | `left` (unchanged) | 0 · 4 × 120 |
| `plan-label` | 20 · 200 | `left` → **`leftright`** | 20 · **130** |
| `plan-edit` | 258 · 80, ink right-aligned to 338 | `left` → **`right`** | **188** · 80, ink to **268** (20 px inset) |
| `plan-name` | 20 · 300 | `left` → **`leftright`** | 20 · **230** |
| `plan-meta` | 20 · 320 | `left` → **`leftright`** | 20 · **250** |
| `plan-rule` | 20 · 322 | `left` → **`leftright`** | 20 · **252** (16 px inset, as drawn) |

Every child keeps its drawn **right** inset, so the card's 20/16 padding survives the shrink; the ink
is unchanged at 390 (`plan-label` 25.38, `plan-edit` 18.97, `plan-name` 112.99, `plan-meta` 176.22
wide) and none of it wraps in the narrower boxes at 288 (widest 176.22 in 250).

## 3 · The action bar's primary button (adjacent, same recipe)

At 288 `Back` (120, `left`) and `GO · 60:00` (226, **`right`**) met at 62…288 — a **58 × 56 overlap**,
with `GO`'s surface painted over `Back`'s right edge. `action-go` and `action-go-label`: `right` →
**`leftright`**. At 390 unchanged (132 · 226); at 288 the primary is `132…288` = 156 wide, the drawn
12 px gap to `Back` intact, 0 px inset on the right. The only overlaps left in this frame's blocks are
the two by design — a label over its own button — at both widths.

## 4 · Growth test — one clone, 320 × 927, deleted

Clone of the frame at `0, 56000`, resized to 320 × 927, every descendant checked against its block:
painted shapes, text boxes and text inks (`textBounds`) against the block box, plus sibling overlaps
per block. Then deleted; page back to **167 roots**, 0 `TMP-` shapes left.

| block | painted shapes outside | text boxes outside | text inks outside |
|---|---|---|---|
| `plan-card` (288) | 0 | 0 | 0 |
| `numbers` (288) | 0 | 2 (col 3, **1.33** px) | **0** |
| `action-bar` (288) | 0 | 0 | 0 |
| `cmp / segmented` (176, centred) | 0 | 0 | 0 |
| `cmp / screen-header-phone` (288) | 2 (`title-block` 18, `action-slot` 70) | 3 | 1 (hidden `action-icon`) |
| `devices` (288) | 8 (4 tile instances + 4 hidden rules, 70) | 4 (`state`, 54) | 4 (`state` "Ready", 54) |

All six blocks measured **0 / 0 / 0 outside at 390** before and after the pass. The last two rows are
the two masters adopted by `t_55d0c002` and are **not** in this card's scope — see §6.

## 5 · Deviations, measured

1. **The widest label ends 1.94 px past its own cell at 320** (not past the card). `MAX HEART RATE`
   inks 78.61 at 11/400; with the drawn 12 px inset that needs a 102.61-wide cell, and three of them
   plus the 10 px gaps need 327.83 px of row — the 288 card gives 88.67 each. The ink therefore runs
   110.67…189.28 over a cell that ends at 187.34, with **8.05 px** of clear gutter before cell 3 at
   197.33. The strip is clean from a **326-wide frame** upward (at 360 the cell is 102 and the ink
   stops 11.39 px inside it); 320 is 6 px too narrow for that one label. Options if it should be
   closed: shorten the label to `MAX HR` (the file's vocabulary — `DSN-08` uses `CHANGE MAX HR`), or
   let the trio wrap 2-up per `responsive.md` R3. Both change the 390 render, so neither is taken here.
2. **Six text boxes are 80 wide (drawn 92)** — box only, no glyph moves. At 320 col 3's two boxes end
   at 289.33, **1.33 px** past the card; nothing paints there and the row does not clip.
3. **No dividers were added.** The recipe from `t_dafafe52` carries 1 px divider children because that
   strip draws them; this one separates its cells with a 10 px gap and no rule, so the gap is the
   separator and the dividers have no counterpart here. Adding them would be a new element, not a fix.
4. **`numbers-row` has `rightPadding 2`** instead of a wider gap: the drawn row is 358 with 356 used,
   and the 2 px leftover is what makes the three columns exactly 112 at base (delta 0) instead of
   112.67.

## 6 · Findings outside this card — at 320 the frame still clips in two adopted masters

Measured on the same clone (§4), recorded here and filed as its own card rather than fixed in this
pass, because both are master-level edits that reach other screens:

1. **`cmp / device-row-tile` does not follow its card.** The four instances stay **358 × 48 inside
   288-wide cards** (70 px outside) and their `state` word keeps master coordinates, so the ink of all
   four `Ready` words ends **54 px** past the card and is clipped away by the card's `clipContent` —
   at 320 the rows visibly lose their state column. Fix is two-sided: `leftright` on the four
   instances, and constraint anchors on the master's children (`state` → `right`, `name`/`meta`
   → `leftright`), which is delta 0 for every 358-wide copy.
2. **`cmp / screen-header-phone`'s two-line override pins `title-block` to `fix` 246 at `60, 0`**, so a
   288-wide instance keeps `title-block 60…306` (18 px outside) and `action-slot 314…358` (70 px
   outside), both clipped by the instance. No visible ink is lost — the title inks to 161.19, the
   subtitle to 244.93, and `action-icon` is hidden — so this is a structural overhang, not a visual
   break. It re-opens the override recipe in `fixes-2026-12-14-dsn04-prestart-adoption.md` §1 and
   needs that decision, not a nudge.

## Verification

- Coordinates and inks read back in calls **separate** from the writes; the base-390 snapshot (70
  descendants, boxes + `textBounds`) taken before the first write and diffed after: **0 moved,
  0 resized** — the only difference is the three `num-cell` paths renamed to `num-col-N`.
- The 320 clone was created after the last write, measured in a later call, and deleted;
  `penpot.root.children` back to **167**, no `TMP-` shape left.
- Frame box **390 × 844** before and after, its seven flow children at the same y (`16 / 80 / 216 /
  490 / 582 / 722 / 772`); no frame resized, no master edited, nothing re-parented outside the strip.
- **596 interactions, unchanged** (477 navigate / 85 open-overlay / 34 close-overlay) and the same 34
  destination-less entries as the baseline, all in the `DSN-11` dialogs; this frame still carries 1.
- No shapes added or removed (3 rects → 3 boards, 6 texts re-parented): frame descendants 70 before
  and after.
- No exports, no theme toggle (the file stayed on the theme it was opened with).
