# DSN-04 phone family — the chart x-labels do rescale (2026-12-14, measured, no edit)

File `V01.1`, page `Page 1`, **167 roots**, **596 interactions** (0 dangling — the close-overlay
actions carry no destination by design), frames **390 × 844 unchanged**, **no exports**, **no shape
written on the canvas**. Card `t_476972bb`, filed from
`fixes-2026-12-13-dsn04-flow.md` § deviations 7.

**Result: deviation 7 does not reproduce on the live file.** In all three phone chart cards the axis
labels carry `constraintsHorizontal = 'scale'` and they rescale — box **and** ink position — with the
plot. At a 320 frame the `axis-end` ink ends **13.7 px inside** the 288-wide card, not 56.5 px outside
it. Nothing was changed, because there was nothing to change.

## Measured — base 390, 320 clone, 288 clone

Frames `DSN-04 · Detail — phone`, `DSN-04 · Detail — repeat 4`, `DSN-04 · Planned — one tap to
detail` (chart card `profile` 358 × 240, plot board `chart-plot` at `34, 0`). All lengths
frame-local; ink = `textBounds` right edge.

| width | card | plot | `axis-end` box (x · w) | `axis-end` ink right (frame-local) | ink vs card edge | ink vs plot edge |
|---:|---:|---:|---|---:|---:|---:|
| 390 (base) | 358 (16…374) | 312 | 250.5 · 60 | 360.5 | 13.5 inside | 1.5 inside |
| 320 | 288 (16…304) | 242 | 194.3 · 46.5 | 290.3 | 13.7 inside | 1.7 inside |
| 288 | 256 (16…272) | 210 | 168.6 · 40.4 | 258.6 | 13.4 inside | 1.4 inside |

- The scaling is exact: `plotW / 312` = 0.7756 at 320 and 0.6731 at 288; `250.5 × ratio` = 194.30 /
  168.61 and `60 × ratio` = 46.54 / 40.39 as read. Ink width stays **31.1** at every width (type
  size is never scaled — `responsive.md` § R5).
- Every interior `axis-label` follows the same law (`0` −15 → −11.6 at 320, `38` 182.6 → 141.6 in
  `Detail — phone`, `bracket-label` 196.1 → 168.9) and each stays centred on its own tick: in
  `Detail — repeat 4` at 320 the `38` ink centre is 158.2 card-local against
  `38/74 × 242 + 34 = 158.3`.
- `ftp-label` is anchored the other way on purpose (`constraintsHorizontal = 'right'`,
  276 → 206 at 320) and is a sibling of the plot, not a child.

### 320 clone, per frame — what is outside its card

| frame | plot children | texts in card | text inks past card edge | painted shapes past card edge | text-ink overlaps |
|---|---:|---:|---:|---:|---:|
| `Detail — phone` | 41 | 16 | 0 | 0 | 0 |
| `Detail — repeat 4` | 50 | 17 | 0 | 0 | 0 |
| `Planned — one tap to detail` | 41 | 16 | 0 | 0 | 0 |

At 288 (`Detail — phone`) the same read gives 16 texts, **0** inks past the card, **0** painted
shapes past the card, **0** text-ink overlaps. `clipContent` never comes into play.

## How it was measured, and the second path

1. Base snapshot of the three frames (names, types, boxes, `constraintsHorizontal/Vertical`,
   visibility, `textBounds`, characters) taken before any clone existed: **109 / 118 / 109** shapes.
2. Per frame: `clone()` → rename `TMP-…` → `resize(320, 844)` → **read in a later call** (cursor fixed
   to the clone's own subtree; no page-wide name lookup) → `remove()`. Same for one clone at 288.
3. **Card path as well:** on a 390 clone the card itself was resized `profile.resize(288, 240)` with
   the frame left at 390. Identical result — plot 242, `axis-end` 194.3 · 46.5, ink right 290.3 of a
   304 card edge. The constraint is honoured whether the flex column or the card is the trigger.
4. `frame.width = 320` is not a resize path in this build — it throws `Cannot set property width of
   [object Object] which has only a getter`, so `resize()` is the only route and cannot be bypassed.

## Where the 56.5 px came from

`250.5 + 60 = 310.5` is the **drawn, unscaled** `axis-end` box right edge in plot coordinates; plus
the plot's 34 px offset it is 344.5 in the card, i.e. **56.5 px past a 288-wide card** — the recorded
number is the base geometry read as if it were the clone's. Reading a shape by name across the page
produces exactly that: `penpotUtils.findShape(s => s.name === 'axis-end')` returns the copy in
`05 Summary / graph` (`parentX = 298`), not the one in the frame being measured. Named lookups have
to be scoped to the frame under test (`frame.children` → walk), or a same-call read after `resize()`
returns the pre-layout boxes.

## Verification

- **Base 390 delta 0** — the three frames were re-read after the clones were deleted: `profile`
  `16, 80 · 358 × 240`, `chart-plot` `34, 0 · 312 × 240`, `axis-end` box `250.5 · 60`, ink right
  360.5, `axis-label` boxes −15 / 37 / 109.8 / 182.6 (repeat 4: 27.2 / 86.2 / 145.2 / 204.2),
  `segment` 11.5 … 40.1 (repeat 4: 9 … 32.2), 41 / 50 / 41 plot children — identical to the snapshot
  taken before the run. Nothing was written; `constraintsHorizontal` reads `scale` on every text in
  all three plots (7 in repeat 4, 6 in the other two).
- **Page back to 167 roots**, no `TMP` shape left, **596 interactions, 0 dangling**.
- **0 new overlaps:** the only overlaps in the card are the drawn chart furniture over its data
  layer and the gridlines under the bars; text-vs-text overlaps are **0** at 390, 320 and 288.
- `fixes-2026-12-13-dsn04-flow.md` § deviations 7 is annotated with this finding, the old text kept.
- **Concurrency:** `t_051e3169` was writing the same page during this run (its `TMP-t051e3169-320`
  clone at `12000, 12000`, and it overwrote the plugin's shared `storage.base390` mid-run). The
  DSN-04 boxes were re-read after it finished and match the pre-run snapshot; page-wide counters
  (167 roots, 596 links) belong to the last writer.
