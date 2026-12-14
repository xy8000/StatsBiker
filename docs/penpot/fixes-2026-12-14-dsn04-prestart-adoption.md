# DSN-04 · Pre-start — the hand-built chrome adopts its two masters (2026-12-14)

File `V01.1`, page `Page 1` (`Root Frame` board), **167 roots / 17 922 shapes**. Card `t_55d0c002`,
found in `fixes-2026-12-13-dsn04-flow.md` § deviations 5. **Adoption, not redraw**: the frame keeps its
`390 × 844` box, the block rhythm stays, nothing is exported and the prototype is untouched — **596
interactions before and after, 0 dangling**.

The frame carried 41 flat shapes regrouped into 9 blocks by `t_d4eb55de`; two of those blocks (and four
row cards) were drawn by hand while masters existed. This pass swaps in `cmp / screen-header-phone` and
`cmp / device-row-tile`, keeps the copy, deletes the leftovers and records the delta per element.

## The header — `header` board → the master instance

| element | drawn | now (instance child) | delta |
|---|---|---|---|
| block | `16, 16` 358 × **52** | `16, 16` 358 × **48** | h −4 |
| `back` | text 24 × 24 @ `0, 8`, 24/400, ink from `x 0` | `back-block` 44 × 48 @ `0, 0` → `back-glyph` 24 × 24 @ **10, 10**, ink from `x 19.5` | +19.5, +2 |
| `title` | 260 × 22 @ `32, 4`, **15/600** | `title-block` `60, 0` 246 × 48 → `title` **246 × 18 @ `60, 5`**, 15/600 | +28, +1 · box −14 × −4 · **type unchanged** |
| `subtitle` | 300 × 16 @ `32, 28`, **11/400** | **246 × 13 @ `60, 27`**, 11/400, `visible = true` | +28, −1 · box −54 × −3 · **type unchanged** |
| `header-rule` | 358 × 1 @ `0, 52` | **none** — the master has no rule | removed |

- **The type ramp is the documented two-line pair, not the master default.** A two-line phone header is
  `15/600` in an 18-high box at `+5` over `11/400` in a 13-high box at `+27`, with the `title-block`
  spanning the header (`60, 0` 246 × 48) — `fixes-2026-12-14-header-sizes.md` §1 writes that pair on
  `DSN-12`, and `dsn-12-library-errors.md:89` records it as "the same pair `DSN-04 · Detail — phone`
  uses". The master's own defaults (`24/600` at `0`, `13/400` at `21`, block 246 × 30 at `60, 9`) are the
  **one-line** header and stay untouched for the 35 single-line frames; this frame overrides the two
  text boxes on the instance. The drawn frame already carried 15/600 + 11/400, so the adoption does not
  change a letter — it moves the two lines to the 60 px text edge and onto the block that spans the
  header.
- **The block is not pinned (corrected 2026-12-14 by `t_051e3169`).** The override writes the two
  **text** boxes (title 246 × 18 at `0, 5`, subtitle 246 × 13 at `0, 27`) and their anchors
  `leftright`; `title-block` keeps its master `layoutChild.horizontalSizing = fill` (`leftMargin 16`)
  instead of a `fix` 246. At 358 the flex row computes 246 anyway (358 − 44 − 16 − 8 − 44), so the base
  is unchanged; at a 288 instance the block becomes 176 and the two lines span it
  (`fixes-2026-12-14-dsn04-prestart-320-masters.md`).
- Copy kept verbatim: `Ready to ride` / `PRE-RIDE CHECK · 4 SENSORS READY`; title ink 85.19 wide,
  subtitle ink 168.93 wide in its 246 box.
- The `‹` back link moved with the hit area: `navigate-to · 03 Pre-ride check` now sits on
  `back-block` (visible, 44 × 48) — read back as `destination.name = 03 Pre-ride check`. The glyph
  itself moves from the old text box at `0, 8` into the master's 44-wide hit block (ink `x 19.5`).
- The master's `action-slot` / `action-icon` stay hidden on this instance (no action on this screen);
  the slot is empty and carries no link.
- **The 4 px height loss moves the column below it**: `plan-card 84 → 80`, `devices 220 → 216`,
  `numbers 494 → 490`, `spacer-bottom 586…712 → 582…712` (126 → 130 high). The bottom zone does not
  move (`cmp / segmented 722`, `action-bar 772`) because the fill spacer absorbs it. `80` is the
  family rhythm — `DSN-04 · Detail — phone` puts its first block at 80 under the same 48-high header.

## The four device rows — card + `cmp / device-row-tile`

Each `device-row-N` card keeps its drawn box (`358 × 52` at `y 22 / 82 / 142 / 202`, 8 px gaps, block
still `358 × 254`). The drawn surface `device-row` (358 × 52, `#161b22`, r8) moved onto the card itself
(fill + radius + `clipContent`), exactly as the four DSN-01 copies sit inside their `tile-*` boards; the
tile master is fill-less by design. Inside each card: one `cmp / device-row-tile`, **358 × 48 at
`0, 2`** (centred in the 52 card) — the same 358 × 48 box the four DSN-01 rows use.

| element | drawn | now (instance child) | delta |
|---|---|---|---|
| surface | rect `device-row` 358 × 52 @ `0, 0` | card fill `#161b22`, r8, clip | same box, −1 shape |
| dot | `286, 21` 6 × 6 (right gutter, before the word) | `16, 12` + 2 = **`16, 14`**, r3 ellipse, `#3dd68c` | −270, −7 |
| name | 200 × 18 @ `16, 9`, **13/600** | 214 × 20 @ **`32, 10`**, **16/600** | +16, +1 · type +3 |
| role → `meta` | 220 × 14 @ `16, 28`, **11/400** | 214 × 16 @ **`32, 32`**, **13/400** | +16, +4 · type +2 |
| status → `state` | 50 × 16 @ `298, 18`, 11/600 **left**, `#3dd68c` | 96 × 18 @ **`246, 16`**, 12/600 **right**, `#3dd68c` | −52, −2 · type +1 |
| `rule` | — | master child at `0, 71`, **hidden** | as on all four DSN-01 copies |

Copy per row, kept verbatim: `Wahoo Kickr` / `Trainer · control`, `Assioma pedals` / `Power`,
`Garmin HRM` / `Heart rate`, `Cadence sensor` / `Cadence`, state `Ready` on all four.

### Per row: does the master reproduce the drawing?

| row | name | meta | dot | state | verdict |
|---|---|---|---|---|---|
| `device-row-1` | ✓ `Wahoo Kickr` | ✓ `Trainer · control` | moved right → left | ✓ green, right-aligned | anatomy reproduced, gutter mirrored |
| `device-row-2` | ✓ `Assioma pedals` | ✓ `Power` | moved right → left | ✓ | same |
| `device-row-3` | ✓ `Garmin HRM` | ✓ `Heart rate` | moved right → left | ✓ | same |
| `device-row-4` | ✓ `Cadence sensor` | ✓ `Cadence` | moved right → left | ✓ | same |

One deviation is per-instance, not per-row: **the state tone is an override**. The master's `state`
slot ships `#5b8cff`; a green `Ready` is written as an instance fill override, and `fills = [...]`
alone does **not** survive the save on a child of a copy — the value reads back blue in the next call.
Assigning the array **and** mutating `fills[0].fillColor` in the same call does stick (verified in a
separate call, all four rows `#3dd68c`). `cmp / device-row-tile` carries no variant property, so a tone
per state (`Ready` green, `Nearby`/`Read-only` blue) is an override family, not a master dimension —
recorded as an open item, not silently promoted.

## Left as drawn — and why

| block | master? | reason |
|---|---|---|
| `numbers` strip (3 × `num-cell` 112 × 64 + `num-k` + `num-v`) | **no master exists** | `cmp / stat-trio` is 360 × 96 with 112-wide cells at `0 / 124 / 248` and a smaller ramp — using it would be a redraw, and the block belongs to `t_3201ef16` (flex strip below 358) |
| `action-bar` (`Back` 120 + `GO · 60:00` 226 × 56) | no master at this geometry | `cmp / button-primary` / `-secondary` are 200 × 40 with **zero instances**; `cmp / bottom-bar-2` is a 390 × 88 bar with 132 / 200 × 56 slots — neither is this 120 / 226 pair |
| `DEVICES` / `YOUR NUMBERS` labels | no | `cmp / section-label` is 464 × 20 (laptop); these are 200 × 14 phone labels |
| row card surfaces | by design | the tile is fill-less; the surface belongs to the card (DSN-01 pattern) |

## Counts

- The frame: **70 shapes including the frame board itself — 69 under it, 38 of those inside instances and
  31 hand-built**. Per block: `cmp / screen-header-phone` 9 (all instance), `plan-card` 7, `devices` 30
  (24 instance + 6), `numbers` 12, `spacer-bottom` 1, `cmp / segmented` 5 (all instance), `action-bar` 5.
- **0 hand-built copies of an existing master left** in the frame: `back`/`title`/`subtitle`/
  `header-rule`/`dev-name`/`dev-role`/`status-dot`/`dev-status`/`device-row` all read back absent, and no
  frame child outside an instance carries one of those names.
- Shapes: **−25 drawn, +33 instance** (`screen-header-phone` 1 + 8 children; 4 × `device-row-tile` 1 + 5
  children) → page **17 922** now, +8 from this pass. The previous record's `17 905` predates the
  `pref-row-wide` swap of 08:41 and is not the base for this arithmetic.
- Frame box unchanged `390 × 844`; roots **167**; interactions **596** (477 navigate-to / 85
  open-overlay / 34 close-overlay), **0 dangling**, and this frame still carries exactly **1** link.
- No exports.

## Findings outside this card

1. **23 frames carry a board called `header` instead of a `cmp / screen-header-phone` instance — and they
   are not one class.** Sampling them (read, not assumed): `04 Workout (gauge)` draws a **ride header**
   (`block-name` / `block-sub` / `target-label` / `target-value`), which `adoption.md` §7 rule 5 names as
   a different composition that must stay hand-drawn; the three DSN-04 siblings `Detail — phone`,
   `Detail — repeat 4` and `Planned — one tap to detail` draw the **screen-header anatomy** at the
   documented two-line pair (`back-hit` 44 × 44, `title` 15/600 at `60, 4` 18 high, `subtitle` 11/400 at
   `60, 26`) — copies of the master's control without an instance. So the three DSN-04 frames are the
   adoption item and the ride headers are documented exceptions; the remaining 17 need an audit that
   separates the two before anything is swapped. Filed as its own card, not adopted here (each carries
   its own copy and its own links).
   Full list of the 23: `04 Workout (gauge)`, `07 Free ride`, `08 Setup`, `08 Setup · Continue — phone`,
   `DSN-01 · Pair — scanning / nearby and role / nothing found / failed`,
   `DSN-02 · Stale — phone free ride / phone workout`, `DSN-02 · Gap token — phone stats`,
   `DSN-02 · Reconnect — phone workout`, `DSN-03 · Notice icon — phone gauge`,
   `DSN-03 · Resolved — phone`, `DSN-03 · Warm-up — tone and icon`, the three DSN-04 phone frames
   above, `DSN-14 · Paused / Resuming — phone (×2 each)`, `sheet / Pair as control — phone`.
2. **`adoption.md` §7 rule 5 cites a gap that is closed.** It keeps `07 Free ride` / `08 Setup` off the
   master because "`cmp / screen-header-phone` has no sub-line slot"; the master does carry a hidden
   `subtitle` (`246 × 16` at `0, 21`), and `DSN-12`, the three `DSN-13` frames and `DSN-10 · Cluster —
   phone` already show and resize it. The rule stands for ride headers, but its stated reason no longer
   holds for sub-line screen headers — the record needs the correction before the next adoption pass.
3. **`cmp / device-row-tile` has no tone dimension.** Its `state` slot is one colour; a per-state tone
   needs a variant property or stays an instance override (see above).
4. **`device-row-tile`'s drawn height is 72 with its `rule` at `0, 71`**, while every phone use sizes the
   instance to 48 and hides the rule. The master therefore documents a card row that no screen uses;
   either the rule/72 belongs to a second composition or the master should be 48 with the rule as a
   variant child.

## Verification

- Every coordinate above was read back in a call **separate** from the write. The header instance was
  placed, then re-read (`plan-card 80`, `devices 216`, `numbers 490`) once the flex column settled.
- `back-block`'s interaction destination resolves to `03 Pre-ride check`; page-wide destination check
  returns 0 dangling; the deleted hand-built `back` was the only link the frame carried, and the count
  is unchanged at 1 for this frame / 596 page-wide.
- State fills re-read per row in a fresh call: 4 × `#3dd68c`.
- No clone was created, nothing was resized outside the two instance kinds, no master was edited, and
  the file stays on the theme it was opened with (no toggle issued).
