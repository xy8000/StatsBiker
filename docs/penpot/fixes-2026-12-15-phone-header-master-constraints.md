# `cmp / screen-header-phone` master — `title`/`subtitle` constraints `left` → `leftright` (2026-12-15)

Decision B (operator, 2026-12-15): the master `cmp / screen-header-phone`
(`f998ce36-32db-807c-8009-112410cf6e82`, box `2828, 724 · 358 × 48`) now carries
`constraintsHorizontal = leftright` on its own `title` and `subtitle`. The four frames that had
written the override per instance (`DSN-04 · Detail — phone`, `DSN-04 · Detail — repeat 4`,
`DSN-04 · Planned — one tap to detail`, `DSN-04 · Pre-start — plan agrees`) are unchanged.

File `V01.1`, page `Page 1`, **170 roots**, **52 copies** of the component (51 on screen frames
plus 1 sample inside the `COMPONENTS` sheet), 0 copies refusing the edit. No frame resized, no
export files.

## Write and read-back

One write, on the master only:

| shape | before | after |
| --- | --- | --- |
| master `title` (`246 × 30` @ `0, 0`) | `constraintsHorizontal: left` | **`leftright`** |
| master `subtitle` (`246 × 16` @ `0, 21`, hidden in the master) | `constraintsHorizontal: left` | **`leftright`** |

Read back in separate calls: the master box stays `2828, 724 · 358 × 48`, `title-block` stays
`60, 9 · 246 × 30` `fill` (`leftMargin 16`), `back-block` / `action-slot` unchanged. Every copy
reads `title`/`subtitle` `constraintsHorizontal = leftright` (48 inherited + 4 explicit
overrides). The four explicit-override frames were snapshotted shape-by-shape before the write:
**402 descendant boxes (394 visible) identical, max delta 0** — `Detail` 108, `repeat 4` 117,
`Planned` 108, `Pre-start` 69.

## What the master edit changed at 390 — measured, not only on resize

Constraints are re-evaluated when the edit propagates, so the box change is visible at the drawn
width on the instances whose `title-block` is **wider than the master's 246 text box**. Two shape
properties changed on those copies (`title` and `subtitle` width), with x/y, height, font, copy,
alignment (`left`) and `growType` (`fixed`) unchanged; the ink starts at the same left edge
(checked with `textBounds`, e.g. `01 Home` title `32, 116.07 73.56 × 32.06` inside its widened
box), no export was taken.

| frames (12) | `title-block` | `title` / `subtitle` box before → after (390) | on resize of the header to 288 |
| --- | --- | --- | --- |
| `01 Home`, `05 Summary`, `08 Setup`, `13 History`, `DSN-06 · Ride actions / No rides match / Rides filtered — phone`, `DSN-11 · Export / Export failed / Exported / Exporting — phone` (11) | `fill`, 290 wide (`back` hidden) | 246 → **290** | block 220; title/subtitle follow to **220** |
| `DSN-07 · Field mapping — Strava — phone` (1) | `fill`, 298 wide (`action-slot` hidden) | 246 → **298** | block 228; title/subtitle follow to **228** |

The prefixes on those rows are the complete set — 11 frames with a 290-wide block and `DSN-07`
with 298; all other copies had text width equal to their block before the edit and are unchanged.

**Unchanged at 390 (`fix` blocks):** `DSN-13 · Pair a device / Enter the code / Incompatible
peer — phone` (block `246 × 30` `fix`, slot hidden), `DSN-12 · Library error — phone` and
`DSN-10 · Cluster — phone` (block 246 `fix`) keep `title`/`subtitle` at **246**; `08 Setup ·
Continue — phone` keeps its block and text at **290** (`fix`). On a header resize to 288 these
blocks do **not** shrink — the text boxes stay 246 / 290 and overhang the 288 row.

**Frame resize vs header resize (nine 320-wide clone frames, deleted after the read-back):**
resizing each frame as currently built leaves its header instance at `358` wide (`fix` in the
five flex frames, no `layoutChild` in the four absolute frames), so the header boxes do not move
at a narrower frame width today; making the *instance* 288 wide is what exercises the constraints
and produces the last column above. This is why `t_a8d34c33` needed `layoutChild.horizontalSizing
= fill` on the header instance as well as `title-block` `fill`.

## Rule

The master carries the constraint; `title-block` still owns the width because it is the flex
`fill` child. A two-line phone header keeps `title-block` `fill` (and the frame's header
instance `fill` where the frame is a column), and no longer needs a per-instance `title`/
`subtitle` `leftright` override. A fixed `title-block` keeps its text width and can overhang a
narrower row; the width follows only when the block itself is `fill` or is resized. See
`responsive.md` §8 and `component-inventory.md` (`title-block` rules) for the standing wording.
