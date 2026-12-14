# DSN-04 · Pre-start at 320 — the two adopted masters follow their cards (2026-12-14)

File `V01.1`, page `Page 1`, **167 roots**, **596 interactions**, frame `DSN-04 · Pre-start — plan agrees`
**390 × 844 unchanged**, no exports, no frame resized. Card `t_051e3169`, found in
`fixes-2026-12-14-dsn04-prestart-below358.md` §6. Both fixes are anchor/sizing writes only — no box
moved at 390, no shape added or removed, frame descendants **70 before and after**.

## 1 · `cmp / device-row-tile` — the instance follows its card, the master anchors follow the instance

The four tile instances kept `358 × 48` inside the 288-wide cards at 320 and the `state` word kept
master coordinates, so all four `Ready` inks ended 54 px past the card and were clipped. Two sides:

| where | property | before | after |
|---|---|---|---|
| `device-row-1…4` → `cmp / device-row-tile` (4 instances) | `constraintsHorizontal` | `left` | **`leftright`** |
| master `rule` | `constraintsHorizontal` | `left` | **`leftright`** |
| master `name` | `constraintsHorizontal` | `left` | **`leftright`** |
| master `meta` | `constraintsHorizontal` | `left` | **`leftright`** |
| master `state` | `constraintsHorizontal` | `left` | **`right`** |
| master `dot` | `constraintsHorizontal` | `left` | `left` (unchanged) |

- **The master edits reached every existing copy.** After the master write the copies re-read
  `state = right`, `name`/`meta`/`rule = leftright` on all four DSN-04 rows, on both DSN-01 rows
  (`tile-kickr-expanded`, `tile-tacx-readonly`) and on both `sheet / Pair as control — phone` rows —
  no per-copy child writes were needed. (This build propagated constraint changes to existing
  instances; the 2026-12-13 note that it does not was not reproduced here.)
- **The card anchors stay with the card.** Only the instance root got `leftright`; the cards
  (`device-row-N`) already carried it from `t_3201ef16`'s `devices` pass.
- **At 320:** cards 288, tiles `288 × 48` at `0, 2`; children `rule 0, 71 × 288` (hidden), `dot 16, 12`,
  `name` / `meta` `32` wide **144** (right inset 112), `state` `176` wide 96 (`16` right inset).
  `name` inks 86.13 / 106.55 / 86.37 / 107.64 and `meta` 85.86 / 34.40 / 54.45 / 46.93 — all inside
  their 144 boxes; `state` ink starts at 240.02 and ends **272** (16 px inset). The rows keep their
  visible state column.
- **Every 358-wide copy is delta 0:** the DSN-01 frame measured **0 moved, 0 resized** across its 61
  shapes including boxes and `textBounds` (`tile-kickr-expanded` and `tile-tacx-readonly` remain
  `358 × 48` at `0, 0`); the two sheet rows keep identical boxes (`state` ink right edge at 358,
  `Nearby` 37.18 / `Read-only` 52.39 wide). Note: DSN-01 carries **2** master rows, not 4 — `tile-power`
  and `tile-hrm` are hand-built and were not touched.
- **Hygiene items from `t_55d0c002` — not taken, and why.** The anchors are a responsive defect fix,
  not part of the two open items. `cmp / device-row-tile` is still `358 × 72` with `rule` at `0, 71`
  (hidden on every phone use) and still has no tone dimension; both stay open as recorded.

## 2 · `cmp / screen-header-phone` — the two-line pair rides the block the row sizes

The override pinned `title-block` to `60, 0 · 246 × 48` with `layoutChild.horizontalSizing = fix`,
so a 288-wide instance kept a 246-wide block (`60…306`, 18 px outside) and `action-slot`
`314…358` (70 px outside).

**Decision:** the block that the flex row sizes carries the two lines; the override writes the two
**text** boxes and their anchors, never a pinned width. `title-block` keeps the master's `fill`
(`leftMargin 16`); `title` and `subtitle` get `constraintsHorizontal = leftright`.

- At 358 the row computes the drawn width anyway: `358 − 44 − 16 − 8 − 44 = 246` — box, inks and all
  three actions are unchanged (delta 0).
- At 288: instance 288, `title-block` **60…236 (176)**, `action-slot` **244…288 (44)** — every drawn
  right inset preserved (block 52, slot 0, 8 px gap). `title` / `subtitle` boxes 176; inks 85.19 and
  168.93 end at 228.93 of 236. Nothing overhangs, nothing is clipped.
- The master itself was **not** edited: it is already a flex row, and its own `title`/`subtitle`
  still carry `constraints left` (boxes stay 246 at a wider instance). `responsive.md` §8's row for
  this master claimed `left + right` on both; corrected to what the canvas holds.
- Other instances still carry the old pinned override and were left as recorded: `DSN-10 · Cluster —
  phone` (`title-block` 246 × 80 at `60, 0`), the three `DSN-13` frames (298 × 72), `DSN-12 ·
  Library error — phone` (the same two-line 246 × 48 recipe) and `08 Setup · Continue — phone`
  (290 × 48). They fit at 358; filed as a follow-up rather than changed here.

## 3 · Growth test — one clone, 320 × 927, deleted

Clone of the frame at `12000, 12000`, resized to 320 × 927, descendants measured against their block
by accumulated parent offsets (cross-checked against `shape.x/y`: 0.00 difference), then deleted.
Page back to **167 roots**, 0 `TMP-` shapes left.

| block | painted shapes outside | text boxes outside | text inks outside |
|---|---|---|---|
| `devices` (288) | **0 visible** | **0** | **0** |
| `cmp / screen-header-phone` (288) | **0** | **0** | **0** |

Two measured, pre-existing entries that are not visible loss (identical at 390 before and after):

1. the hidden `rule` of `device-row-4` sits at block-local `y 275` (**22 px** below the `devices`
   block) — the master's `rule` is at `0, 71` inside a 48-high instance; it is `visible = false` and
   clipped by the tile and the card. Consequence of the open 72-vs-48 master item;
2. `devices-label`'s `textBounds` box reaches **0.94 px** above the block top (font ascent over a
   14-high line box; the block does not clip and the frame leaves 16 px above it).

Sibling overlaps in the clone: **2** — `action-back` / `action-back-label` and `action-go` /
`action-go-label`, the two drawn label-over-its-own-button pairs; at 390 the same 2. No new overlap.

## Verification

- Base-390 snapshot of all 70 frame descendants (boxes + `textBounds`) taken before the first write
  and diffed twice after: **0 moved, 0 resized, 0 changed**; the DSN-01 frame's 61 shapes the same.
- Reads in calls separate from the writes: master children, both instances' children, the 320 clone
  measured in a later call and deleted; `TMP-t051e3169-320` re-read absent.
- Frame box `390 × 844`, its seven flow children at the same y (`16 / 80 / 216 / 490 / 582 / 722 /
  772`); its one link unchanged (`back-block` → `navigate-to · 03 Pre-ride check`); page **596
  interactions** at the end, 0 dangling.
- **Concurrency:** card `t_476972bb` was editing the same page during this pass (its scratch boards
  `TMP-phone-320`, `TMP-dsn04-320`, `TMP-planned-320`, `TMP-cardtest`; roots transiently read 168 /
  170 / 172). All frame-local numbers above were re-read after those boards vanished and the page
  settled at 167 roots / 596 interactions.
- No exports, no theme toggle, no frame resized, no master geometry edited.
