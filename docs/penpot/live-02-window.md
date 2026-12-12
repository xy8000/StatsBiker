# LIVE-02 — the rolling 10-minute window as drawn geometry

Measured on `Page 1` (115 roots) before building, 2026-12-12. Numbers are read back from the
file, not estimated.

## What exists

| Frame | Graph | Plot | Left ticks | Right ticks | x labels |
| --- | --- | --- | --- | --- | --- |
| `04 Workout (gauge)` 390 × 844 at `0, 4400` | **none** — 0 board named `graph`/`chart`, 0 `tick-*`, 0 `xlabel-*`, 0 window control in 73 nodes | — | — | — | — |
| `L03 Ride` 1440 × 900 at `0, 14000` | `graph` 984 × 484 at `424, 14088` | x `488…1320` (832), y `14166…14519` (353) | `0…400` at x 424, 56 wide, pitch 44.14 | `60…200` at x 1328, 72 gutter | 6 at y 14531: `0:00` 472 · `10:00` 638 · `20:00` 805 · `30:00` 971.2 · `40:00` 1137.6 · `50:00` 1304 |

Axis titles: `Power (W)` 60 × 14 at `488, 14146`; `bpm` 72 × 14 at `1328, 14146`.

The window control is already **with the chart**, not in the topbar: `graph/rail` (984 × 48 at
`424, 14088`) holds `window-switch` 216 × 32 at `1176, 14096` — two 108-wide labels
(`10 min` at 1176, `Whole ride` at 1284) over an active pill `b` 100 × 28 at `1288, 14098` — and
`window-span` 320 × 16 at `488, 14098`, reading `WHOLE RIDE · 0:00 – 50:00`.

The plot is the whole plan: 50 min over 832 px = 16.64 px/min. Ink in `trace-power` ends at
x 1111.5 and `cursor` stands at x 1112, i.e. **now = 37:30** (`session` ELAPSED `37:30`). Both
window positions drew the same 0→50:00 axis, which is what kept the row `partial`.

**The phone has no plot to window.** `04 Workout (gauge)` carries the zoned gauge and no graph
(`style-guide.md` §10: the phone shows no graph; §8.1: one layout per client). A phone windowed
axis would have to invent traces, so both states are drawn on the laptop and the phone is
reported as not applicable, not as a delta to draw.

## The three numbers (fixed before building)

1. **Window length 10:00 = 600 s**, ending at the newest sample: on `L03`, `27:30 – 37:30`.
2. **x labels: 6, every 2:00 = 166.4 px** — `27:30 · 29:30 · 31:30 · 33:30 · 35:30 · 37:30` at
   the existing x boxes (472 / 638 / 805 / 971.2 / 1137.6 / 1304), y 14531. Same rhythm as the
   whole-ride axis, so only the strings change.
3. **Left edge: clipped, not grown from empty.** The window is anchored at now, so the left edge
   is the sample at 27:30 drawn at its own value; samples before it are dropped, and the plot is
   full width from the tenth minute on. Growing from empty would break LIVE-02's "newest sample
   on screen within 200 ms".

Build rule: the same traces, re-scoped — `x' = 488 + (x − 945.6) × 5`, envelope columns
resampled nearest-neighbour (no interpolated values), plan profile and block fills re-clipped at
both window ends, 0 new data shapes. `window-span` reads `10 MIN · 27:30 – 37:30`.


## Built

New frame `L03 Ride — 10 min` at `2976, 14000` (1440 × 900, 146 nodes, clone of `L03`; graph 44
children against 52 — 8 out-of-window shapes removed, **0 new**). `L03` itself is untouched and
stays the `Whole ride` state.

| Change | `L03` (whole) | `L03 Ride — 10 min` |
| --- | --- | --- |
| Rail span | `WHOLE RIDE · 0:00 – 50:00` | `10 MIN · 27:30 – 37:30` |
| Switch pill `b` | `1288, 14098` 100 × 28 (right) | `1180, 14098` 100 × 28 (left); `10 min` `#f2f5f9`, `Whole ride` `#a7b1c0` |
| `xlabel-0…5` | `0:00 … 50:00`, 166.4 px pitch | `27:30 … 37:30`, 166.4 px pitch (83.2 px/min) |
| `trace-power` | 627 envelope columns over 832 px | 167 columns re-scoped 5×, 832 columns redrawn from them, no interpolated values |
| `trace-hr` | 627-point polyline | 167 points, same 5× scale |
| `plan-profile` | 129 dashes | 34 kept, 95 dropped, 2 clipped at the edges |
| Zone fills | 7 | 3 (`457.6 / 249.6 / 124.8` wide) |
| Block rules | 6 | 2 (`3921.6`, `4171.2`) |

## Verified

- 116 roots; all 115 pre-existing frames identical in x, y, w, h and node count — **0 frames moved**.
- y ticks identical (`0…400` left, `60…200` right): still exactly two axes.
- Graph diff between the two states: **103 825 px of 476 256 changed (21.8 %)**, bbox
  `(52,10)-(964,453)`; inside the plot 99 443 of 294 528 (33.8 %).
- Overlaps 25 → 11 pairs, **0 new**; 0 data shapes outside the plot box.
- PNGs: `exports/live02-whole-ride-graph.png`, `exports/live02-10min-graph.png`.
## The switch is not a child of the rail (2026-12-12)

Drawn as `rail`'s last child, the control shares the 984 × 56 notice band: on the seven ride frames
that show a notice (`DSN-03 · Setpoint`, both `Rail`, `DSN-02 · Stale`, `DSN-10 · No eligible Main`,
…) there is **no `window-switch` at all** — the band hands its width to `notice-row`. Where both are
drawn (`L03 Ride`) the row is 740 wide and ends at `1176`, the control's own left edge: **0 px**.

Rule: `window-switch` is the **last child of `graph`**, painted above `rail`, box unchanged
(`216 × 32` at `5640, 55 496` in `DSN-04 · Target in SIM`, right edge `5856`, 16 px inside the
rail's `5872`). Its `#212936` pill is opaque, so a notice behind it cannot read through it. A
`notice-row` inside the rail therefore ends **232 px** (216 + 16) before the rail's right edge.

The rail itself is **984 × 56**, never 48: the Setpoint copy was 48 high and cut the third line of
its right-hand stack by 8 px (`TONE · on` ended at `55 544`, rail bottom `55 536`). The stack also
needs a 12 px right inset — `x 4152` for a 220-wide box — or it runs into the clip line.
