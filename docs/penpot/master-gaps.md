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
- **The axis title sits above the plot, left-aligned to the plot's left edge.**
  The 34 px watt gutter cannot hold `Power (W)` right-aligned to the axis
  column, and at `0, 30` it collided with the panel caption at `24, 20`. At
  `34, 58` (laptop) it clears the caption by 24 px and the plot top by 2 px; the
  phones use `34, 44`, 16 px under the caption. Same placement as
  `L11 Summary details`' `axis-power-unit` at `64, 2`.
- **A repeat bracket closes on the work blocks it claims.** Its ends are the
  first work block's left edge and the last work block's right edge, never the
  plot's: the laptop bracket ran `149 → 678` while the last work block ended at
  `584.5`, claiming 8 minutes of cool-down as a repeat.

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
