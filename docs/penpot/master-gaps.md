# Master gaps — decisions the masters carry

Status: current as of 2026-12-09. Page `Page 1`, root frame `Root Frame`.
Companion to `component-inventory.md` (where the masters sit) and `page-order.md`
(where the screens sit). This file records the geometry and content rules that a
master encodes, so a screen can inherit them instead of re-deciding them.

## `cmp / screen-header` — 1440 × 64

The laptop header is a 1440 × 64 board with a 240 px rail under it, so its content
starts at `x = 264`; the phone header (`cmp / screen-header-phone`, 358 × 48) starts
at `0`. Both use the same anatomy and the same 44 px back zone.

| Part | Laptop | Phone |
| --- | --- | --- |
| `back` zone | `264, 10`, **44 × 44** | `0, 0`, 44 × 44 |
| back glyph | 9 × 18 chevron at `17.5, 13` (centred ink) | 24 × 24 `‹` at `10, 10` |
| `title` | **`324, 6`**, 700 × 32, 24/600 | `60, 9`, 246 × 30, 24/600 |
| `subtitle` | **`324, 38`**, 700 × 20, 13/400 | `60, 30`, 246 × 16, 13/400 |
| action slot | `menu-slot` 40 × 40 at `1376, 12` | `action-slot` 44 × 44 at `314` |

Rules:

- **The title starts one 16 px gap after the back zone** — `264 + 44 + 16 = 324`. A
  title may be any length; the chevron never shares a box with a letter. The old
  geometry started the title at 312 (8 px clear) and eight instances had been
  dragged to 264, i.e. exactly onto the chevron — that is the collision the
  operator reported on `DSN-04 · Detail — laptop`.
- **A screen that hides the back button starts its title at 264**, not at 324:
  the reserved zone only exists when the control does. Six screens do this
  (`L06 Setup`, `L01 Workouts`, `L07 Settings`, `L08 Devices`, `L04 Summary`,
  `L12 History`) via a `visible = false` override on `back`.
- **Never move `title`/`subtitle` left to "line up with the content column".**
  They already line up at 324 with a 44 zone in front; the column offset is
  `264`, the text offset is `264 + 44 + 16`.
- Twelve screens carry an instance of this master; a change here reaches all of
  them, so re-read the twelve headers after any edit.

## Header geometry — three shells, one rule

The file has three headers and they now share one rule: a **44 × 44 control
zone at the shell's left content edge**, a **24 × 24 glyph at `10, 10`** inside
it, and the **title at zone start + 44 + 16**. Only the left content edge and
the right slot differ, because those follow the shell.

| | `cmp / screen-header` (laptop) | `cmp / screen-header-phone` | `cmp / ride-topbar` |
| --- | --- | --- | --- |
| size | 1440 × 64 | 358 × 48 | 1440 × 64 |
| left content edge | 264 (240 rail inside the frame) | 0 | 24 |
| control zone | `back` 44 × 44 at `264, 10` | `back` 44 × 44 at `0, 0` | `exit` 44 × 44 at `24, 10` |
| glyph | 9 × 18 chevron at `17.5, 13` | `‹` 24 × 24 at `10, 10`, 18/600 | `×` 24 × 24 at `10, 10`, 18/600 |
| title x | 324 | 60 | 84 |
| title box | 700 × 32 at `324, 6`, 24/600 | 246 × 30 at `60, 9`, 24/600 | 1076 × 32 at `84, 6`, 24/600 |
| subtitle | 700 × 20 at `324, 38`, 13/400 | 246 × 16 at `60, 30`, 13/400 | — (ride has no subtitle) |
| right slot | `menu-slot` 40 × 40 at `1376, 12` | `action-slot` 44 × 44 at `314` | state chip, right edge 1416, `y = 20`, 24 high |
| hides the control? | yes, six screens; title then starts at 264 | no | no |

## `cmp / ride-topbar` — 1440 × 64

The ride header spans the whole frame: there is no 240 rail under it, so its
left content edge is `24`, not `264`. It carries an **exit**, not a back, and
its right side holds **session state** (`Reconnected · target re-applied`,
`Power stale · 18 s`, `Heart rate stale · 18 s`) — not navigation.

| Zone | Box | Rule |
| --- | --- | --- |
| control `exit` | `24, 10`, **44 × 44** | vertical centre of a 64 band: `(64 − 44) / 2 = 10` |
| `exit-glyph` | `10, 10` inside `exit`, **24 × 24** | 18/600, `align: center`, `verticalAlign: center`; ink sits on the box centre (46, 32) |
| title `name` | `84, 6`, **1076 × 32** | `24 + 44 + 16 = 84`; left-aligned, 24/600 |
| state slot | right edge **1416** (`1440 − 24`), `y = 20`, 24 high, ≤ 240 wide | per-frame chip, not a master child; `1176 + 240 = 1416`, and the title stops at `84 + 1076 = 1160`, 16 clear of it |

Why it needs three zones and the screen header needs two:

- **The ride header's right side is informational, not a control.** The screen
  header reserves `menu-slot` / `action-slot` (40–44 px, tappable). The ride
  header shows a status sentence whose width follows its text, so the slot
  fixes its **right edge** (1416) and its **vertical centre** (y 20, 24 high)
  and lets the width vary: 230, 200 and 180 px on the three DSN-02 frames.
- **No interval or target zone.** `INTERVAL LEFT 8:30` and `TARGET · Z3` already
  sit in the content column below; a second copy in the header would be the
  duplication the operator removes on sight. What the header adds is state that
  is true of the *session*, not of the interval.
- **Short vs long title.** Both start at 84: `Free ride` inks 91 px wide,
  `Sweet Spot 3 × 10` inks 181. Same left edge, different right end. Nothing is
  centred — a centred title moves with its length, which is exactly what makes
  two frames disagree. The 1076 px zone holds the longest planned name with
  room to spare and keeps the state slot clear.

Measured 2026-12-09, before the fix: all eight instances carried `exit` at
`40 × 40`, `24, 12`, a 16/600 glyph in a 40 × 40 box, and `name` at `80, 6`
in a 700 box — 16 px after the 40 box, i.e. only 32 px of ink-to-ink air, and
the control read as a speck because a 16 px `×` inks 8 px wide. After the
master edit the eight instances read `44 × 44` at `24, 10`, glyph `24 × 24` at
`10, 10` (ink 9 px, on centre), title at `84`. **No instance held a title-x
override**: every copy followed the master, so no per-instance correction was
needed.

### Rule for a new header

1. Take the shell's left content edge: `0` on phone, `24` on a full-bleed
   laptop band, `264` on a band that starts behind the 240 rail.
2. Place one **44 × 44** control zone at `(edge, (height − 44) / 2)`.
3. Put a **24 × 24** glyph at `10, 10` inside it, `align` and `verticalAlign`
   both `center`; never let the glyph own the hit box.
4. Start the title at `edge + 44 + 16`; if the shell also has a subtitle, give
   it the same x and stack it under the title.
5. Reserve the right slot by its **right edge** at `width − 24` and its
   vertical centre, then size the title box to stop 16 px short of it.
6. A header that hides its control may reclaim the zone — the title moves to
   the edge (the six laptop screens do this). A ride header never hides `exit`.

## Zone legend — `cmp / zone-legend-item`

- The master is **140 × 20**: `swatch` 8 × 8 at `0, 6` (its centre is the row's
  vertical centre at 10), `label` 124 × 20 at `16, 0`, 11/400, `verticalAlign:
  center`.
- A chart key is built from instances of it, **not** from hand-placed dots and
  labels. Hand-built keys put the label in a 14-high box with `verticalAlign:
  top`, which drags the text ~3 px above the swatch centre and reads as "the
  zones are not on one level".
- Row rule: every item sits on the **same `y`**, pitch **140 + 8 = 148**, and the
  swatch centres and label baselines are identical across items. A four-item key
  is 4 × 140 + 3 × 8 = 584 wide.
- Labels use the canonical zone names from the zone table: `Z1 Active recovery`,
  `Z2 Endurance`, `Z3 Tempo`, `Z4 Threshold`, `Z5 VO2max`, `Z6 Anaerobic`,
  `Z7 Neuromuscular` (the master's default `Z1 Recovery` is a placeholder).

`DSN-04 · Detail — laptop` is the reference: four items at `y = 424`,
`x = 24 / 172 / 320 / 468`.

## Chart annotation

The chart draws its own segment bounds as vertical rules, so a caption that says
`segment bounds drawn` is annotation noise. The operator removed it outright
("ich sehe das ja"). Rule: **no text describes what the chart already draws.**
A legend explains an encoding; a note that restates the drawing is deleted, not
shortened or wrapped.

- **No value inside a bar.** `198 W · Z3` / `198 W` sat inside the work blocks
  while the watt axis (0–250), the `FTP 225 W` dashes and the panel caption
  already answered the question — and the third one ended at `x 758.5`, past the
  736-wide panel. Seven callouts were deleted across the five `DSN-04` charts,
  not shortened. A bar keeps its height and its zone colour; it never carries
  its own number.
- **The x axis marks every block boundary, not a round-number grid.** A `3 × 10`
  profile with 4-minute recoveries starts at `0 / 10 / 20 / 24 / 34 / 38 / 48 /
  52 / 60`, not at the `0/10/20/30/…` its caption suggests; derive the ticks
  from the block table, never from the title. Ticks sit on a 1 px `axis-x` rule
  at the 0 W baseline: repeat (work-block) starts 1.5 × 8 px at
  `color.text.secondary` 100 %, other block boundaries 1 × 6 px at 70 %, plain
  minute marks 1 × 4 px at 45 %. Labels are 11/400 `color.text.secondary`,
  centred under their tick, with `MIN` once at the right end. A label yields
  below 24 px pitch — on a 358 px phone chart the 4-minute recoveries are
  15–21 px apart, so only the repeat starts keep labels there while every
  boundary keeps its tick.
- **The axis title follows its own rule — see `## Axis title` below.** It is
  measured from the top tick, not copied as a coordinate; the old `34, 58` sat
  2 px above the plot's top line and 5 px *into* the `250` label's band, which
  is what read as floating.
- **A repeat bracket closes on the work blocks it claims.** Its ends are the
  first work block's left edge and the last work block's right edge, never the
  plot's: the laptop bracket ran `149 → 678` while the last work block ended at
  `584.5`, claiming 8 minutes of cool-down as a repeat.

## Axis title — `axis-power-unit`

One spelling on every power axis: **`Power (W)`**, layer `axis-power-unit`,
11/400 `color.text.secondary`. `POWER` is gone — an axis names its unit, and a
cap-only lane word is not a title. Twelve charts carry it: the five `DSN-04`
profile charts, both `DSN-02` laptop ride frames, `L03 Ride`, `L09 Notice
dialog`, both `DSN-03 · Rail` frames and `L11 Summary details`. `L12 History`
holds a table, not a chart, so it has no axis title to align. `05 Summary` keeps
`POWER` / `HEART RATE`: those name two sparkline lanes rather than one axis, and
its 36 px gutter has no room for `Power (W)`.

The placement is derived from the axis, never copied as a coordinate:

- **The label sits in the tick column, its box bottom 8 px above the top tick's
  box top** — 6 px on the 390 panel, whose header band is 24 px. Both boxes are
  14 px tall, so an 11 → 12 px label spends ~1.5 px of the gap (1.5 px on each
  side when the tick is centred on its grid line, downward only when it is
  top-aligned) and a four-digit top label grows sideways, not up; 6 px still
  leaves 4 px of air before the two can touch.
- **Its left edge is the plot's left edge** — 34 px inside `profile-panel`,
  64 px inside the card, whose tick column ends at 56. Right-aligning it to the
  number column fails everywhere: the label is 47 px wide, the panel gutter is
  30 px (17 px would hang outside the panel, 1 px outside the 390 frame
  itself), and the narrow card gutter is 48 px on the `DSN-03` frames (1 px to
  the border, under the 8 px padding a card asks for).
- **The 390 panel falls back to its 16 px text column when the bracket owns
  that row.** The bracket's left end is the first work block; a block starting
  before 4 min puts it at x 71–86, inside a 47 px label anchored at 34, and the
  rule would cut through `(W)`. There the label is flush with the panel's text
  column (16 px) and the caption row moves to a 10 px top padding — 6 px to the
  caption, 6 px to the tick, 8 px to the bracket. Never shorten the label or
  push it into the plot to dodge the bracket.
- **A bordered card has no header row to spare.** Its top band is 24 px and the
  top tick label already hangs 7 px above the plot's top line, so no 14 px box
  fits above it — `POWER` sat 2 px under the border and 1 px over `400`. Move
  the card's content down 11 px instead, then set the label 8 px inside the
  card's top edge and 6 px above the top tick; both units (`Power (W)` and
  `bpm`) share that 8 px line. Grow the card by the same 11 px where its bottom
  padding would fall under 8 px — the 680-wide `DSN-03` cards, which end in a
  legend row, go 484 → 495.

| Shell | Label left | Label top | Gap to `400`/`250` | Plot top |
| --- | --- | --- | --- | --- |
| panel 1440 (`profile-panel`, 736 × 460) | 34 | 45 | 8 | 74 |
| panel 390 (`profile`, 358 × 240) | 16 | 32 | 6 | 59 |
| card (`graph` / `chart`, 984 × 484) | 64 | 8 | 6 | 35 |

Measured 2026-12-09 in `profile-panel` / `profile` / `graph` local coordinates;
the card row is identical in `L03`, `L09`, `L11`, `DSN-02` and `DSN-03`.

## Open gaps

- `cmp / chart-frame` (464 × 300, `plot` group empty) is the pattern the charts
  should inherit, but the page holds no instance of it beyond its own main
  instance: all five `DSN-04` profile charts are hand-built boards. Until a
  screen instantiates the master, an edit there reaches no chart — the five
  panels were fixed in place.
- `DSN-04 · Detail — phone` has no zone legend under its profile chart while the
  laptop frame has one. Parity is unbuilt, not a layout defect.
- The `PLAN` panel still carries a `DURATION` stepper (`dec2`/`inc2` in the phone
  frames). Once the repeat count is the only adjustable value, duration is
  derived and that control has to become read-only or go.
- `DSN-04 · Detail — duration capped` demonstrates a duration-driven stretch
  (`3 × 17 MIN ON` under a `× 10 min work block` stepper). Its premise predates
  the derived-duration rule; the frame needs a decision, not a wording fix.
- The 390 panel's header is over-subscribed: caption, repeat bracket and unit
  share 24 px. The unit clears the tick by 6 px and the bracket by 8 px, but it
  sits on the annotation's line and had to move to the text column to escape
  the bracket's rule. Giving it its own row needs ~20 px more panel height,
  which would move `plan-controls`, `estimate`, `footer-note` and `start` down
  in all four phone frames.
- `05 Summary`'s sparkline still says `POWER` / `HEART RATE` — the last cap-only
  titles in the file. They label two lanes of one 164 px card, not an axis, and
  a `Power (W)` label at 11 px needs 47 px of a 36 px gutter.
- `cmp / chart-frame`'s `lane-caption` at `0, 0` does not encode either shell
  (its tick labels sit right of the plot, its gutter is 0), so a chart that
  instantiated the master today would inherit a third geometry. Rebuild it from
  the card row above before the first instance.
