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

## Open gaps

- `DSN-04 · Detail — phone` has no zone legend under its profile chart while the
  laptop frame has one. Parity is unbuilt, not a layout defect.
- The `PLAN` panel still carries a `DURATION` stepper (`dec2`/`inc2` in the phone
  frames). Once the repeat count is the only adjustable value, duration is
  derived and that control has to become read-only or go.
- `DSN-04 · Detail — duration capped` demonstrates a duration-driven stretch
  (`3 × 17 MIN ON` under a `× 10 min work block` stepper). Its premise predates
  the derived-duration rule; the frame needs a decision, not a wording fix.
