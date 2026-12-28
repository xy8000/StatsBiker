# Responsive layout — the rule for this file

Status: 2026-12-12. Written **before** any frame was drawn, then proved on one master
(`cmp / chart-panel`) and on one state frame (`DSN-03 · Notice expanded — laptop`).
Page `Page 1`, 115 root boards (114 before this run), **52** library entries (58 until four dead
masters were deleted on 2026-12-12 — §7).

The 114 boards are **device classes**: 390 × 844 phones, 1440 × 900 laptops, 1920 × 1080 TVs.
That is a fixed-canvas model, and it is the thing this document replaces. A screen is not a
390-wide picture and a 1440-wide picture of the same thing; it is one layout whose **column
count, wrap order and collapsed elements** change at three widths. The operator's brief:
*"Gesamte Anwendung muss responsive sein."*

## 1. Breakpoints are content widths, not devices

A breakpoint is the width at which the **composition** changes, so it is measured in the
content column, never in a device name. Three layouts exist in the file today; measuring them
gives the three numbers.

| Reference | Canvas | Margin | Content column | Composition |
| --- | --- | --- | ---: | --- |
| `01 Home` | 390 × 844 | 16 | **358** | one column; header 48, tab bar 56, stacked rows |
| `L01 Workouts` | 1440 × 900 | 24 after a 240 rail | **1152** | rail 240 + one 1152 column of rows on a 56 pitch |
| `DSN-04 · Detail — laptop` | 1440 × 900 | 24 | **1152** | two columns: chart 736 + 24 + plan 392 |
| `L03 Ride` | 1440 × 900 | 32, no rail | **1376** | two columns: stats 360 + 32 + chart 984 |
| `TV2 Workout` | 1920 × 1080 | 96 | **1728** | one column; four metric cells on a 432 pitch |

At 1440 the file uses **three different content widths** (1152 with a rail, 1376 on the ride,
1728 on a TV). That is not three designs — it is one rule: *margin + rail are subtracted, the
rest is content.*

### The numbers

| Breakpoint | Viewport | Content at the reference | Columns | Gutter | Margin |
| --- | --- | ---: | ---: | ---: | ---: |
| **Compact** | `< 600` | 358 @ 390 | **4** | 16 | 16 |
| **Medium** | `600 – 1199` | 552 @ 600 … 1152 @ 1200 | **8** | 24 | 24 |
| **Wide** | `≥ 1200` | 1152 @ 1200 (no rail) / 1152 @ 1440 (240 rail) / 1728 @ 1920 (TV, 96 margin) | **12** | 24 | 24, 96 on TV |

**Why 600.** The widest master that has to survive a narrow column is `stepper-wide` at
**560**. With the compact 16 px margins it needs `560 + 32 = 592`, so 600 is the first round
width where the whole compact set still fits. Below it the wide steppers must wrap.

**Why 1200.** `1200 − 2 × 24 = 1152` — the exact drawn width of every wide row in the file:
`pref-row-wide`, `cluster-row-wide`, `log-row-wide`, `toggle-row`, `permission-row`,
`queue-row`, `statement-block`, `device-table-row-wide` (all 1152) and `before-start` (1152).
1200 is therefore the first viewport where a two-column composition fits at its drawn width
without a rail. The rail is not taken away below 1440 — it is *paid for* by the 240 px between
1200 and 1440: at 1440, `1440 − 240 − 48 = 1152` again.

**Why 1920 is not a fourth breakpoint.** It is the wide grid with a 96 px margin, because a
10-foot screen is read at 3 m: the cells grow to 122 px and the type steps to 18/24/32. Same
12 columns, same 24 gutter.

### What the grid actually does

The cell stays between **74 and 86 px** at all three breakpoints — 77.5 at 390, 85.5 at 900,
74 at 1440 — while the count goes 4 → 8 → 12. **The layout scales by adding columns, not by
stretching them.** That is the whole argument for content widths: at 390 and at 1440 the
designer is placing the same ~75 px unit, three times as many of them. Type, row heights and
gutters are already on that scale; only the count changes.

## 2. The grid

```
compact  <600    margin 16 | 4 cols × 77.5 | gutter 16 | margin 16      (358 @ 390)
medium   600–1199 margin 24 | 8 cols × g    | gutter 24 | margin 24      (552 @ 600 … 1152 @ 1200)
wide     ≥1200   margin 24 | 12 cols × g    | gutter 24 | margin 24      (1152 @ 1200/1440, 1728 @ 1920)
```

Column width is always `g = (content − (n − 1) × gutter) / n`; never a typed number.

| | Compact | Medium | Wide |
| --- | ---: | ---: | ---: |
| Columns | 4 | 8 | 12 |
| Gutter | 16 | 24 | 24 |
| Margin | 16 | 24 | 24 (96 TV) |
| Column @ reference | 77.5 | 85.5 | 74 |
| Half-span | 2 | 4 | 6 |
| Full-span | 4 | 8 | 12 |

A block occupies whole columns. The only permitted deviation is **one gutter (24 px) inside a
span**, and only for a panel that carries a sibling data layer — see §4.

## 3. The rules a component must follow

**R1 — Fluid width, in the master.** The master's root must be a layout container
(`flex`, `horizontalSizing: fill`) or a board whose children carry `constraints`.
A master built from absolute children **and** no constraints does not scale when an instance is
resized (`cmp / segmented`, 176 px in 640 px, keeps 88/88 halves). An instance is never resized
to fake a breakpoint, but an instance *is* resized to test the master (§8).

The two mechanisms are not interchangeable, and the choice is made per master:

- **flex** when the children are a sequence whose spacing must be computed — a row of cells, a
  column of items. It re-lays out, so it also overrides per-instance geometry.
- **constraints** when each child is anchored to an edge and the frame's size is the only
  unknown — a header's three zones, a rail's top and bottom clusters. It keeps every instance's
  own offsets (including overrides such as a hidden `back` that pulled the title from 324 to
  264) and answers only the resize.

A master that must do both gets flex for the flow and constraints for the anchors; a master
that would need a wrapper board to hold a stack (`title` + `subtitle`) stays on constraints,
because rebuilding the stack changes 41 instance structures to buy nothing.

**R2 — Min and max, named.** Every fluid master states `min = widest fixed child + 2 × inset`
and `max = its column span`, or the cap for its class (1152 wide, 1728 TV). A master without a
min is a master that clips at 600; a master without a max is one that runs 12 columns of text
at 1920.

**R3 — Wrap order, fixed once.** When a row cannot hold its children it wraps in this order and
no other:
1. a table cell → key above value (row height 56 → 96, never a squeezed single line);
2. the metric trio → 3 up, 2 up, 1 up;
3. the chart legend → its own row under the plot;
4. the header title truncates (ellipsis) — a control never moves to make room for text.

**R4 — Collapse order, fixed once.**
1. the nav rail 240 → a 64 px bar-only rail (≥ 1200) → gone (medium and compact, top bar);
2. the plan panel moves under the chart below a two-column content of 1152;
3. the chart's right-hand legend and meta line drop before the plot shrinks below 4 columns;
4. **the notice band never collapses** — 56 px at every width (§9.6, NFR-27).

**R5 — What is never fixed, and what is never fluid.**

| Never fixed (must stretch) | Never fluid (must stay a pixel value) |
| --- | --- |
| the screen, header, top bar and bottom bar width | type sizes (11/12/13/16/18; TV 18/24/32) |
| the content column and every row inside it | row heights 44 / 48 / 52 / 56 / 64 / 88 |
| the chart's plot width | the chart's plot height and its tick ladder |
| the rail's height | the rail's width, item height 40, icon 24 |
| the table's flexible columns | control heights (56 touch, 40 pointer) and 44 px targets |
| the card and dialog width | radii (12 outer, 0–8 inner), the 1 px rules |
| | the 56 px notice band, the 8 s cooldown, the ride duration |

Duration is never adjustable at any width; no `Previous` at any width.

## 4. Five representative masters — what moves, what stays

| Master | Becomes fluid | Stays fixed | Why, measured |
| --- | --- | --- | --- |
| `nav-rail` 240 × 900 | **height** (fills the frame), the item column (216 → 216 at 240, 40 at 64) | width 240 / 64, item height 40, icon 24, inset 12, the 1 px `nav-edge` | The rail's width is a navigation decision, not a content one. Its **height** is the defect: drawn 900, it stops mid-window at 1080 and overflows a 760-high window. Mechanised by constraints (§8): `nav-edge` right + scale, the device cluster bottom. |
| `screen-header` 1440 × 64 | **width** (the frame's full width), the `title`/`subtitle` box (1036 at 1440 → the span between `back` at 324 and 16 px before `menu-slot` at 1376) | height 64, `back` 44 at 264, `menu-slot` 40 at right inset 24, title y 6/38 | 1440 is the canvas, not the design width. The title is the mask; the controls are the anchors. Mechanised by constraints (§8). |
| `pref-row-wide` 1152 × 56 | **width** (fills its column), the value cell (right-anchored to the row end) | height 56, label at x 24, control width | One line by definition. Below ~420 the label/control pair collides → wrap to label over control (R3.1), never shrink the 56 row. Mechanised by **flex** (§8, corrected 2026-12-15): flex column of `row` (flex row, `fill`) + `divider` (`fill`); inside `row`, `label-block` 300 `fix` and `value-block` (852 `fix` on the master, `fill` on screen copies), with `value` and hidden `chevron` absolute inside `value-block`. |
| `device-table-row-wide` 1152 × 56 | the `connection` column absorbs the width; `signal` and `priority` stay right-anchored | category 260, device 300, priority 72, height 56, bar geometry | Five columns need 1152. Below 900 the signal column drops and the row stacks category / device (R3.1). Mechanised by **flex** (§8, corrected 2026-12-15): both `Density` variant rows are flex rows; `connection` 300 is the single `fill` cell, `category` 260 / `device` 300 / `signal-cell` 220 / `priority` 72 are `fix`. |
| `chart-panel` 736 × 460 (new) | **plot width** = panel − 46 (34 left ticks + 12 right pad) | plot height 303 (compact 151), the six-tick ladder, insets 24/34, radius 12 | The y scale is fixed by the watts axis, so height never follows width. Only x stretches — which is why one variant per breakpoint is enough. |

**The one master that stays fixed: `dialog` 406 × 274.** A dialog is sized by its body, not by the
viewport — `406` is a width with a **max of 406**, so it never stretches to its column, and it shrinks
only when the column is narrower than it (at Compact: 406 in a 358 column, so 358, inner column 310).
Everything inside follows on the shrink and nothing follows on a grow: `head`/`body`/`rule`/`actions`
`left+right`, `title` `left+right` with `close` right, the action pair `171 + 16 + 171` with the
secondary absorbing the delta and the primary holding its 171. Proven at 358 (§8).

## 5. `cmp / chart-panel` — the chart's furniture as a family

Built 2026-12-12, replacing the verdict on `cmp / chart-frame` (464 × 300, 0 of 5 adopted).
The reason is unchanged: **a component copy cannot take a child**, so an instance can never
receive a 42–50 shape data layer. The furniture is instanced; the data is drawn beside it,
exactly as `cmp / link-score` is instanced beside the card it cannot be a child of.

**Property `BP`** — `Compact | Medium | Wide`. Container `1770 × 520` in `COMPONENTS` at
`-2600, 4040` (new band, board grown 4100 → 4600).

| Variant | Box | Plot | Ticks | Grid |
| --- | --- | --- | --- | --- |
| `Compact` | 358 × 240 | x 34…346 (312) × y 59…210 (151) | `tick-0 … 250` at x 0, 30 px pitch | `grid-50 … 250` at x 34, w 312 |
| `Medium` | 552 × 460 | x 34…540 (506) × y 74…376 (302) | x 0, 61 px pitch | x 34, w 506 |
| `Wide` | 736 × 460 | x 34…724 (690) × y 74…376 (302) | x 0, 61 px pitch | x 34, w 690 |

Anatomy (16 children, identical order in every variant): `panel-label` 11/600 · `panel-meta`
11/400 right-aligned · `axis-power-unit` 11/400 · five `grid-*` 1 px lines · six `tick-*`
labels · `axis-x` 1 px baseline · one origin `tick-boundary`. Root fill `#161B22`, radius 12,
`clipContent`.

**Data stays outside, as siblings:** `segment` blocks, `boundary` lines, `tick-repeat` /
`tick-minute` / block `tick-boundary`, `axis-label`, `axis-end`, `bracket`, `bracket-tick`,
`bracket-label`, `ftp-line`, `ftp-label`, `zone-legend-item` instances.

**Width per breakpoint.** Compact 358 = 4 columns exactly. Medium 552 = the medium content
width at its lower bound (600 − 2 × 24). Wide 736 = 8 columns (760) **− one 24 px seam**, kept
because the panel carries a sibling data layer and the seam is what keeps the plan panel at its
drawn 392 without moving a single data coordinate. That is the one permitted deviation (§2).

**Adoption verdict, per chart.**

| Chart | Before | After | Verdict |
| --- | --- | --- | --- |
| `DSN-04 · Detail — laptop` | `profile-panel`, 68 children, furniture hand-drawn | 1 instance (Wide) + 52 siblings | **adopted** — 16 furniture shapes removed, 0 data shapes moved |
| `DSN-04 · Detail — phone` | `profile`, 59 children | 1 instance (Compact) + 43 siblings | **adopted** |
| `DSN-04 · Detail — repeat 4` | `profile`, 68 children | 1 instance (Compact) + 52 siblings | **adopted** |
| `DSN-04 · Planned — one tap to detail` | `profile`, 59 children | 1 instance (Compact) + 43 siblings | **adopted** |
| `DSN-04 · Target in SIM — laptop ride` | `graph`, 52 children | unchanged | **left as it is** — see below |

The ride graph is a **different chart archetype, not a breakpoint variant**: its furniture
includes a **72 px heart-rate gutter inside the panel** (`hrtick-60 … 200` at x 904, `axis-hr-unit`)
and a 56 px lane-caption bar. No breakpoint variant carries a second scale, so adopting the Wide
variant there would delete the right axis — which LIVE-02 forbids. It needs a sibling master,
`chart-ride` (984 × 484, plot 832 × 353, two scales), recorded in the backlog; it is not a
`BP` value because it exists at one breakpoint for a reason of chart type, not of width.

`Medium` has **0 instances** in this run: no screen in the file sits in the 600–1199 band. It
is the worst-case design for that band and is adopted by the first tablet frame.

## 6. `DSN-03 · Notice expanded — laptop` — the row carries the expansion, no popover

Frame at `438, 9612`, 1440 × 900, the full-screen ride shell: `cmp / ride-topbar` 1440 × 64,
`stat-power` 360 × 128, `stat-target` 360 × 68, `stat-trio` 360 × 96, `interval-queue` 360 × 376,
`graph` 984 × 484 at `424, 88` with its 48 px `rail` band, `overview` 984 × 64, `session` 984 × 104,
`bottom-bar` 1440 × 88.

Since 2026-12-13 the frame is a **flow column**, not a fixed canvas: `ride-body` (fill) holds two
flow columns — `stats-column` 360 wide at x 32 and `chart-column` 984 wide at x 424 — and the bar is
the column's third child. Stats, plot, overview, session and bar keep their boxes to the pixel at
1440 × 900; at a grown height the extra space goes into `spacer-chart` (24 at 900, 124 at 1000) and
the bar follows the frame's bottom edge.

**The expanded notice is the band's row, not a popover.** The operator removed the `cmp / notice-card`
popover (288 × 236 at graph-local `12, 64`) on 2026-12-13 — the reserved row already states the
notice, so NTC-02's "no dialog on the laptop" now holds without an exception. The row carries the
card's copy verbatim (label `ERG target not taken`, cause `The trainer took 203 W but power did not
follow for 28 s.`) plus its `Pause` slot at 96 × 32. The master stays in the library at 0 instances;
the popover home recorded in `component-inventory.md` is withdrawn. Details and the removed layers:
`fixes-2026-12-13-notice-expanded.md`.

## 7. Migration backlog — hard-coded widths, ranked by instances

Counted on the page on 2026-12-12 (113 content boards + `COMPONENTS`; instance roots only, so a
nested copy is counted once). A master is on this list when its width is a **layout** dimension
(viewport, content column, rail, panel) rather than a control size. Ranked by instances, live:

| # | Master | Drawn width | Instances | Breaks at |
| ---: | --- | ---: | ---: | --- |
| 1 | `cluster-row-wide` — **migrated, §8** | 1152 | 76 | < 1200 — clips; needs column spans |
| 2 | `screen-header` — **migrated, §8** | 1440 | 41 | < 1440 — 1440 is the canvas; must be 100 % |
| 3 | `nav-rail` — **migrated, §8** | 240 × 900 | 39 | height > 900 windows; width at < 1440 |
| 4 | `screen-header-phone` — **migrated, §8** | 358 | 34 | > 600 — 358 in a 552 column |
| 5 | `pref-row-wide` — **migrated, §8** | 1152 | 32 | < 1200 |
| 6 | `section-label` — **migrated, §8** | 464 | 21 | < 512 — wider than the 358 phone column |
| 7 | `notice-row` — **migrated, §8** | 358 | 22 | > 600 — the rail band is 984 |
| 8 | `bottom-bar-2` — **migrated, §8** (fixed 132/200) | 390 | 18 | ≠ 390 — pinned to the canvas |
| 9 | `log-row-wide` — **migrated, §8** | 1152 | 13 | < 1200 |
| 10 | `ride-topbar` — **migrated, §8** | 1440 | 14 | < 1440 |
| 11 | `cap-row-wide` — **migrated, §8** | 560 | 12 | < 592 |
| 12 | `device-table-row-wide` — **migrated, §8** | 1152 | 11 | < 1200 |
| 13 | `pref-row` — **migrated, §8** (was already flex) | 464 | 10 | < 512 |
| 14 | `device-table-row` — **migrated, §8** | 808 | 9 | < 856 |
| 15 | `bottom-bar-3` — **migrated, §8** (even thirds) | 390 | 9 | ≠ 390 |
| 16 | `toggle-row` — **migrated, §8** | 1152 | 7 | < 1200 |
| 17 | `statement-block` — **migrated, §8** | 1152 | 6 | < 1200 |
| 18 | `dialog` — **migrated, §8** (fixed 406, max 406) | 406 | 6 | > 600 — a dialog must not exceed its column |
| 19 | `permission-row` — **migrated, §8** | 1152 | 5 | < 1200 |
| 20 | `stepper-wide` — **migrated, §8** | 560 | 4 | < 592 |
| 21 | `queue-row` — **migrated, §8** | 1152 | 4 | < 1200 |
| 22 | `detail-panel` — **migrated, §8** (height only) | 320 × 900 | 2 | height > 900 |
| 23 | `tab-bar` | 390 | 0 | ≠ 390 |
| 24 | `session-strip` | 358 | 0 | > 600 |

Not on the list, deliberately: buttons (200 × 40), chips (`chip-status` 120, `device-chip` 96),
steppers (`stepper` 190, `stepper-row` 358), `segmented` (176 / 358), `switch` (44), `menu` (40),
`link-score`, `zone-legend-item` — these are controls whose size is intrinsic, not layout.

**The 110 other boards are not migrated in this run.** This list is the operator's to order.
Done since: the ten row masters and then the eleven of §8 (188 → 129 roots in the last slice), so
**every entry ranked 1–22 is migrated**. No master in the library still carries a layout width that
is a number.

**The four dead masters were deleted on 2026-12-12** (operator-approved): `mode-switch` 116 × 36,
`chart-frame` 464 × 300, `search-field` 464 × 40 and `stat-cell` 196 × 72. Each was verified by a full
page walk before the `remove()`: **1** shape carried the reference (the master itself) and **0** copies
existed; after the call the walk found **0** references and the library had dropped from **56 to 52**
(`COMPONENTS` children 65 → 60, the fifth being `caption / mode-switch`, which labelled the deleted
master; page roots unchanged at 115). `tab-bar` and `session-strip` also read 0 copies but were **not**
approved — they stay in the library and are reported, not deleted.

| Master | Box | Evidence on the page | Outcome |
| --- | --- | --- | --- |
| `mode-switch` | 116 × 36 | superseded by `segmented` (176 × 40, 19 instances) and `segmented-3`; **14** hand-drawn 176 × 40 boards inside `bottom-bar` are *named* `mode-switch` | **deleted** — the name survives in 14 frames' boards, the 116 × 36 master does not |
| `chart-frame` | 464 × 300 | superseded by `chart-panel` (`BP` = Compact/Medium/Wide); its 42–50 shape data layer cannot live inside a copy | **deleted** — superseded since §5 |
| `search-field` | 464 × 40 | no screen on the page has a search input: zero boards named `search` anywhere, Settings has no field | **deleted** — nothing on the page could use it |
| `stat-cell` | 196 × 72 | the metrics are drawn as `stats` 358 × 274 (`04 Workout`) and `stat-*` 358 × 52 rows (`05 Summary`) — a 196 cell cannot hold a trio | **deleted** — a fluid trio needs a `stat-trio` master, not a cell |
| `tab-bar` | 390 × 56 | **five** phone frames (01 Home, 13 History, DSN-06 ×3) carry a hand-built `tab-bar` 358 × 56 with four 90-wide tabs — the same anatomy at the wrong width | **kept, reported** — constrained (`top-rule` left+right, four tabs `scale`, icons/labels centred, 89.6 at 358) but not adopted; deletion not approved |
| `session-strip` | 358 × 64 | 13 frames carry a hand-built `session` 984 × 104 — a different anatomy at a different width | **kept, reported** — a 358 strip cannot serve a 984 row; deletion not approved |

## 8. Shell and row masters — fluid by constraints, proved off-width

Migrated 2026-12-12. These three sit on almost every frame (41 + 39 + 34 instances), so a fixed
box on any of them mislays a whole screen. All three were **fully absolute** before this run:
no child in any of the three had a flex parent, a `layoutChild`, or a constraint.

**Mechanism: Penpot constraints**, set per child through the plugin API
(`constraintsHorizontal`, `constraintsVertical`, plus `fixedWhenScrolling = true`). Not flex —
and the reason is measured, not stylistic:

- The header's instances are already **individually re-laid out**: where `back` is hidden the
  title sits at 264 instead of 324 (`L06`, `L01`, `L07`), and 10 of the 31 phone headers put it
  at 0 for the same reason. A flex row would re-apply the master's 324 gutter and re-insert the
  hidden 44 px control; constraints answer only the resize and leave each instance's own offsets
  alone.
- `title` + `subtitle` are a stack. A flex row needs them wrapped in a new board, which changes
  the structure of all 41 instances to buy a reflow nobody asked for.
- The rail's two clusters (items on top, device strip at the bottom) are an anchor problem, not
  a flow problem: no spacer child, no gap arithmetic, just bottom-anchored text.

| Master | Mechanism | What stretches | What is pinned | Where Penpot cannot express it |
| --- | --- | --- | --- | --- |
| `screen-header` 1440 × 64 | constraints: `title`/`subtitle` **left + right**, `menu-slot` **right**, `back` **left**, `bottom-rule` **left + right** | `title`/`subtitle` box — 1036 at 1440, 796 at 1200, 1516 at 1920; the 1 px `bottom-rule` spans the full width | `back` 44 × 44 at 264, 10; `menu-slot` 40 × 40 at 24 from the right edge; 64 height; `title` y 6, `subtitle` y 38 | **No "grow until the next sibling".** Without a flex parent, `left + right` preserves a *number*, so the master's title width carries the gap: 1036 = 1360 − 324, i.e. 16 px before the slot. The 16 is a drawn number, not an outcome, and a hidden `back` does not pull the title left (that stays a per-instance override at 264). |
| `nav-rail` 240 × 900 | constraints: `nav-edge` **right + scale**, nav items + `active-bg` **left + top**, `nav-divider` **left + right + bottom**, `rail-caption`, `athlete`, dots, device labels **left + bottom** | height — `nav-edge` 900 → 1200; the whole bottom cluster translates by the delta (caption 724 → 1024, divider 812 → 1112, athlete 828 → 1128) | width 240; item 216 × 40 at 12 inset on a 48 pitch; icon 24; 1 px rule | **No min-width on a free-standing board.** 240 as a *minimum* exists only inside a flex parent (`layoutChild.minWidth = 240`). On its own the rail is 240 because the master is 240; the shell that places it must set `minWidth` if it ever puts the rail in a flex row. "Stops scrolling" is a static-design statement: the rail is a fixed column with its edge line full height, not a scroll container. |
| `screen-header-phone` 358 × 48 | **flex row** (master): `title-block` `fill` + `leftMargin 16`, `back-block` / `action-slot` `fix` + `leftMargin 0 / 8`; the master's own `title`/`subtitle` carry constraints **left + right** (edited 2026-12-15, `t_a170dc5b`; the four DSN-04 frames' explicit override now agrees with it) | `title-block` 246 → 448 at 560 | `back` 44 at 0, 0; `action-slot` 44 at right inset 0; 48 height; `title-block` 30 high in the one-line default, title 44-high row | **Constraints cannot size a flex child — the block is what the row sizes.** A two-line header leaves `title-block` at `fill` (never pins it to `fix`); the master's `left` → `leftright` propagated at 390 to the 12 wider-block copies (11 with a 290 block: `title`/`subtitle` 246 → 290; `DSN-07`'s 298 block: 246 → 298), each block `fill`; the six two-line frames were converted to `fill` on 2026-12-15 (`t_0f3da8d8`, `fixes-2026-12-15-phone-frame-constraints.md`) — `DSN-13` ×3 298, `08 Setup · Continue` 290, `DSN-12` and `DSN-10` 246 at 358 — so **all 52 copies now carry `fill`** (0 `fix` blocks left). Resizing a header instance to 288 gives those blocks 220 (290-wide) / 228 (`DSN-07` and `DSN-13` ×3) / 176 (`DSN-12`, `DSN-10`) and the text follows; the earlier `fix`-block read is in `fixes-2026-12-15-phone-header-master-constraints.md`. `DSN-10`'s subtitle was shortened on 2026-12-15 (`t_47a4b460`) to fit this block: the 97-char CLU-01 string wrapped to 3 lines and clipped 5.57 px, so the copy is now `on WLAN via mDNS · no server, no internet` — 2 lines at 176 (ink 65.03–94.57, 1.43 px inside the 96 floor) and 1 line at 390 (210.57 wide, 72.03–87.57); see `fixes-2026-12-15-dsn10-phone-subtitle.md`. At 358 the row computes 246 (358 − 44 − 16 − 8 − 44) and at 288 the DSN-04 block is 60…236 (176) with the slot at 244…288; measured in `t_051e3169` (`fixes-2026-12-14-dsn04-prestart-320-masters.md`). The frame's header instance must itself be `fill` in the frame column — three DSN-04 frames still had it `fix` and kept a 358-wide header at 320 until `t_a8d34c33` (`fixes-2026-12-14-dsn04-phone-header-siblings.md`). The Compact wrap of a long subtitle is **accepted, not clipped**: at 320 `repeat 4`'s `TEMPLATE · ADJUSTED 3 → 4 REPEATS` inks 176.44 against the 176 block and breaks to two lines inside the 48 header, rendered ink 3 px above the floor (`t_946064f1`, same file §5); the type stays at the 11/400 floor (R5) and copy is never reworded per breakpoint — a string that would clip at the tail width is shortened once, globally (DSN-10 below). |

**Rule updated 2026-12-28 (issue 495, `fixes-2026-12-28-phone-header-subtitle.md`):** the
shipped phone header puts the subtitle on its own line under the title inside the shared
`ScreenHeaderPhone` title block, wraps it and lets the header row grow (52 / 70 px title block
inside a 48 px minimum, never truncated). The shortened copy from the 2026-12-15 rule below stays,
but a subtitle that needs a second line now makes the header taller instead of clipping.
The paragraph below records the Penpot-master constraint of 2026-12-15 as it was.

**A subtitle that does not fit the tail width is shortened once, not per breakpoint (2026-12-15).**
At 320 the phone header is 288 wide and its `title-block` 176 (`288 − 44 back − 16 − 8 − 44 slot`).
`DSN-10 · Cluster — phone`'s 97-char CLU-01 subtitle wrapped there to **3 lines**: ink
`76–246.63 × 58.03–101.57` against the 80 header floor `96` (+5.57 px clipped by
`cmp / screen-header-phone`'s `clipContent`) and 6.32 px into the title ink band
(`37.65–64.35`). Penpot has no ellipsis or line-clamp on a text layer and R5 fixes type at
12/400, so the operator chose to shorten the copy itself (option A2) to
`on WLAN via mDNS · no server, no internet`: **2 lines at 176** (ink `65.03–94.57`, 1.43 px
inside the 96 floor, 0.68 px clear of the title ink) and **1 line at 390** (210.57 wide, ink
`72.03–87.57`, centred in its 28 px box at +50). The header box stays 80 at both widths — no
height change — and the string is the same at every width: copy is shortened *once*, never
reworded per breakpoint. Rule and measurements: `fixes-2026-12-15-dsn10-phone-subtitle.md`
(`t_47a4b460`).

**Variant decision: none.** No `BP` property, no per-breakpoint copies. The drawn geometry of
these three does not differ between Compact, Medium and Wide — what differs is **who owns the
width**: at Compact the phone header is the shell and spans the 390 − 2 × 16 column; at Wide the
rail is a 240 column and the header spans the frame with its 264 left inset (240 rail + 24).
That is a property of the frame, not of the master, so one constraint-driven master serves every
width. `chart-panel` carries `BP` because its *plot* geometry genuinely differs (312 / 506 / 690
wide, 151 / 302 tall); these three would be three identical masters behind three names.

**Off-width proof** (scratch frames on the page at `x = 10600`, deleted after the exports were
taken; PNGs kept):

| Test | Box | `back` | `title` | state slot | rule / edge |
| --- | --- | --- | --- | --- | --- |
| header @ 1200 | 1200 × 64 | 264, 44 | 324, w 796 → ends 1120 | 1136 → 24 from right | rule w 1200 |
| header @ 1920 | 1920 × 64 | 264, 44 | 324, w 1516 → ends 1840 | 1856 → 24 from right | rule w 1920 |
| header @ 1440 (control) | 1440 × 64 | 264, 44 | 324, w 1036 → ends 1360 | 1376 → 24 from right | rule w 1440 |
| rail @ 1200 | 240 × 1200 | — | items 24 / 72 / 120 / 168 / 216 unchanged | caption 1024, divider 1112, athlete 1128 | edge 1 × 1200 |
| phone header @ 560 | 560 × 48 | 0, 44 | 60, w 448 → ends 508 | 516 → 0 from right | — |

Every child held its rule: the title grows into the freed column (796 / 1036 / 1516, always
16 px before the slot), the state slot stays 24 px from the right edge (phone: flush, as drawn),
`back` never moves off 264 (phone: 0), and the rail's bottom cluster follows the new height
instead of stranding at 900. Exports: `docs/penpot/exports/resp-test-header-1200.png`,
`resp-test-header-1920.png`, `resp-test-rail-1200.png`, `resp-test-phone-560.png`.

**Regression at the drawn width: 0 differing pixels.** Before/after exports of `L03 Ride`,
`L09 Notice rail`, `01 Home`, `13 History` and `L06 Setup` (the frame that carries both the header
and the rail) are byte-identical — `ImageChops.difference` bbox `None` on all five, 1440 × 900 and
390 × 844. This includes the master change `title`/`subtitle` 700 → 1036: the text is
`growType: fixed`, `align: left`, so a wider box moves no glyph, and the existing instances keep
their own 700-wide copies (Penpot did not propagate the width to the 41 copies — checked on
`L06`, `L01`, `L07`), which render identically either way.

### The row family — ten masters, the same mechanism

Added 2026-12-12, after the shells. These ten sit on the settings, devices, diagnostics and
cluster screens (188 instances measured on the page; the task list said 187 — `device-table-row-wide`
has 12, not 11). No child in any of them had a constraint before this run; all ten were fully
absolute, and every cell was anchored `left`, which is why a cell stayed at its drawn x when the
row was resized.

**Mechanism: constraints, one growing cell per row, everything after it anchored `right`.** The
growing cell is always the **last left-anchored cell before the trailing cluster**, because Penpot
has no "grow until the next sibling": a cell that grows while a *following* cell is still `left`
overlaps it, and a cell that grows while a following cell is `right` leaves a gap. Only the last
left cell can grow and keep every drawn gap exactly.

**Correction 2026-12-15 — two of the ten read flex, not constraints.** Re-read in `V01.1`
(`COMPONENTS`) after the operator reported the docs were behind the canvas. The constraint-only
description below still applies to the other eight; these two are flex:

- **`cmp / pref-row-wide`** (1152 × 56, page `3590, 1380`) is a **flex column** (`dir: column`,
  gap 0, no padding). Direct children: `row` (board, **flex row**, `layoutChild` `fill`/`fix`,
  1152 × 55) and `divider` (1152 × 1, `fill`/`fix`, at y 55). Inside `row`: `label-block`
  (board, 300 × 56, `fix`; children `label` 300 × 56 and hidden `meta` 300 × 14) and
  `value-block` (board, 852 × 56, `fix` **on the master**; children `value` 852 × 56 and hidden
  `chevron` 24 × 56, both `absolute`). Screen copies carry `value-block` `fill` on some rows and
  `fix` on others; every child's constraint still reads `left`/`top` and is unused under flex.
- **`cmp / device-table-row-wide`** (variant container 1212 × 212, page `2406, 3852`) is **not
  itself flex** (`flex: null`): it holds two variant boards, both named
  `cmp / device-table-row-wide` — `Regular` 1152 × 56 at y +30 and `Compact` 1152 × 52 at y +130
  — and **both rows are flex rows**. Each row's children: `category` 260 `fix`, `device` 300
  `fix`, `connection` 300 **`fill`** (the single growing cell), `signal-cell` 220 `fix` (wrapper
  holding `signal` + `signal-label`, or `signal-word` on Compact), `priority` 72 `fix`, `div`
  1152 × 1 `absolute`, hidden `conn-dot` 8 × 8 `absolute`. `Regular` shows `signal` +
  `signal-label` (hides `signal-word` and `div`); `Compact` shows `signal-word` and `div` (hides
  `signal`, `signal-label`, `conn-dot` is hidden on both).

| Master | Box | Inst. | Constraints (`left` unless stated) | Grows | `right`-anchored |
| --- | --- | ---: | --- | --- | --- |
| `cluster-row-wide` | 1152 × 56 | 76 | `rule`, `dot`, `name`, `role`, `owns` left; `controls` **left+right**; `fence`, `state` right | `controls` 216 → 984 @ 1920 | `fence` (140 from right), `state` (4) |
| `pref-row-wide` | 1152 × 56 | 32 | **flex column** (corrected 2026-12-15): direct children `row` (**flex row**, `fill`) + `divider` (`fill`); inside `row`: `label-block` (300, `fix`; `label` + hidden `meta`) and `value-block` (852, `fix` on the master / `fill` on screen copies; absolute `value` + hidden absolute `chevron` 24) | column width carries `row` and `divider`; `value-block` fills `row` on screen copies | — (`chevron` hidden, absolute 24 at the end) |
| `section-label` | 464 × 20 | 21 | `label` **left+right** — no width of its own | the only child: box = instance width | — |
| `log-row-wide` | 1152 × 44 | 13 | `rule`, `time` (96), `source` (120), `code` (88) left; `msg` **left+right** | `msg` 848 → 1616 @ 1920 | — |
| `cap-row-wide` | 560 × 56 | 12 | `rule`, `dot`, `label` (340) left; `state` **left+right**; `chevron` right | `state` 184 → 1544 @ 1920 | `chevron` (0) |
| `device-table-row-wide` | container 1212 × 212 (`Regular` 1152 × 56, `Compact` 1152 × 52) | 12 | **flex rows** (corrected 2026-12-15): both variant boards are flex rows; `category` 260, `device` 300, `signal-cell` 220, `priority` 72 `fix`; `connection` 300 **`fill`**; `div` 1152 × 1 `absolute`; hidden `conn-dot` `absolute` | `connection` 300 → 1068 @ 1920 | trailing cluster held by the flex row (`signal-cell` 220, `priority` 72) |
| `statement-block` | 1152 × 200 | 6 | `label` (400) left; `rule` left+right; `line-0 … line-5` **left+right** | the six line slots 1128 → 1896 @ 1920 | — (24 px right inset kept) |
| `queue-row` | 1152 × 56 | 4 | `label` **left+right**; `meta` left; chip right; `divider` left+right | `label` 700 → 1468 @ 1920 | `cmp / sync-state-chip` (0) |
| `toggle-row` | 1152 × 56 | 7 | `label` **left+right**; `meta` left; `state`, `switch-slot` right | `label` 1000 → 1768 @ 1920 | `state` (62), `switch-slot` (0) |
| `permission-row` | 1152 × 64 | 5 | `checkbox`, `title` left; `purpose` **left+right**; `status`, `action-slot` right; `row-hit` left+right | `purpose` 700 → 1468 @ 1920 | `status` (116), `action-slot` (328) |

**Instance copies.** Penpot did **not** propagate the constraints to existing instances — a
constraint lives on the copy (`member-0` in `DSN-10` still had eight `left` cells after the master
change). So the rules were applied a second time, by child name, to the 188 instances. That is safe
by construction: a constraint is only evaluated on a *parent resize*, so no drawn row moved — the
five regression frames below are byte-identical. One trap: a row that *contains* a component copy
(`queue-row`'s `cmp / sync-state-chip`) needs the rule on the copy's root, not on its children —
a walk that stops at nested component boards to protect them also skips the board itself, and the
chip then stays `left` in all five instances while the master reads `right`.

**`section-label` — the finding.** The master is one 464 × 20 text with no siblings, no fill and no
rule, so "464 wide" was never a layout decision, only the number someone typed when the master was
made. The 21 instances show it: 19 carry a `label` box equal to their own width (7 × 358, 6 × 464,
3 × 560, 5 × 1152) because each was re-stretched by hand, and two do not — `DSN-11 · Export — phone`
(a 358 instance with a 464 box, 106 px of overflow) and `L02 Ready to ride` (640 instance, 464 box).
With `left+right` the width stops being a number: the test instance reads **1152 at 1152** and
**1920 at 1920**, and the two stray instances keep their 464 boxes until someone resizes them.
Penpot cannot give a free-standing board `fill`: the master root is still 464, so the *instance*
must be as wide as its row. That is the compromise; the label text is 12/600, `growType: fixed`,
`align: left`, so a wider box moves no glyph.

**Where Penpot cannot express the rule, per master.**

- **`cluster-row-wide`** — one cell carries the slack, so at 1920 `controls` is a 984-wide box whose
  ink (`controls Trainer`) still starts at 676: the gap that opens is *inside* its box, before
  `fence` at 1676. A flex row would spread the slack across `owns`/`controls`; that is the one thing
  constraints cannot do, and flex is barred here because the instances carry per-screen layout.
- **`pref-row-wide`** — under the live flex column/row (2026-12-15) `value` and `chevron` are
  `absolute` inside `value-block` and `chevron` is hidden in the master, so a visible `chevron`
  (24 wide) overlaps the value's last 24 px at the drawn width unless the instance sets its box;
  `value-block` is `fix` in the master and `fill` on the screen copies.
- **`cap-row-wide`** — the drawn `state`/`chevron` pair already overlaps by 8 px in the 560 master
  (state ends 544, chevron starts 536); anchoring both holds that 8 px at any width.
- **`permission-row`** — `purpose` grows to 1468 at 1920 and its box passes *under* `action-slot`
  (1472…1592), by 40 px. That overlap exists in the drawn master too (purpose 44…744 vs slot
  704…824); the constraint preserves it rather than introducing it, and a long purpose string in a
  row that shows the action still needs the wrap rule (R3.1).
- **`statement-block`** — height stays 200 and the six slots keep their 26 px pitch; width is the
  only fluid term, which is the same rule as `chart-panel` (height follows the scale, not the width).

**`cap-row-wide` and `log-row-wide` heights differ from the brief**: the masters are `560 × 56` and
`1152 × 44`; the brief's "cap-row-wide 1152" and "log-row-wide 56" are both wrong, and the 13
`cap-row-wide` instances are all 560 — the row never broke at 1200, it is a 560 control like
`stepper-wide`. It is fluid now anyway, for a wider column.

**Off-width proof** (test instances in a scratch area, 30 of them, deleted after the exports; the
PNGs are kept). 1152 is the drawn width, 1440 and 1920 are the next two page widths:

| Master | @1152 (control) | @1440 | @1920 | Rule held |
| --- | --- | --- | --- | --- |
| `cluster-row-wide` | controls 216, fence 908, state 1024 | controls 504, fence 1196, state 1312 | controls 984, fence 1676, state 1792 | gaps 12 / 16 / 12 unchanged; `state` 4 from right |
| `pref-row-wide` | value 300 w852 → 1152 | value 300 w1140 → 1440 | value 300 w1620 → 1920 | value flush right, chevron 24 at the edge |
| `section-label` | label 1152 | label 1440 | label 1920 | box = instance width |
| `log-row-wide` | msg 304 w848 → 1152 | w1136 → 1440 | w1616 → 1920 | rule full width |
| `cap-row-wide` | state 360 w776, chev 1128 | w1064, chev 1416 | w1544, chev 1896 | chevron flush, state 16 before it |
| `device-table-row-wide` | connection 300, signal 860, priority 1080 | 588, 1148, 1368 | 1068, 1628, 1848 | signal 8 before `signal-label`, priority flush |
| `statement-block` | lines 1128 | 1416 | 1896 | 24 px right inset kept |
| `queue-row` | label 700, chip 1032 | 988, 1320 | 1468, 1800 | chip flush, label's 332 gap kept |
| `toggle-row` | label 1000, switch 1108 | 1288, 1396 | 1768, 1876 | switch flush, state 18 before it |
| `permission-row` | purpose 700, status 840, slot 704 | 988, 1128, 992 | 1468, 1608, 1472 | status 116 from right |

The columns did **not** keep their proportions — the trailing cells held the right margin and the
single growing cell absorbed the whole delta. That is the intended behaviour for a data row (a
`state` column that scaled would drift away from the edge); it is why the grower is chosen once, in
the master, and not per instance.

**Superseded rows in the table above (2026-12-15).** The `pref-row-wide` and
`device-table-row-wide` lines are the 2026-12-12 constraint measurements; both masters now read
flex (correction above), so those off-width numbers describe the former constraint mechanism.
The other eight rows stand.

### Two general notes from the V01.1 re-read — 2026-12-15

- **Hidden children (`visible = false`) cannot follow a resize.** Penpot skips a hidden child in
  layout and constraint evaluation, so `subtitle`, `menu-slot`, `back` and `chevron` keep their
  drawn box when the parent shrinks: on a resized frame a hidden child keeps its 1440-width
  coordinates (e.g. `cmp / screen-header/title-block/subtitle` held its 1036 box at 1024 and ended
  292 px past the frame; L02's hidden `menu-slot` stayed at header-local 1376 in a 1024 header).
  It paints nothing while hidden, and a constraint set on a hidden child is not evaluated. Any
  frame that shows one of them must carry it visibly (or inside a visible wrapper) — do not rely
  on the resize to place it.
- **`cmp / segmented/opt-sim` carries `constraintsHorizontal = null`.** In the flex variant of
  `cmp / segmented` (page `3790, 1522`) `opt-sim`, `opt-erg` and their two `Text` layers read
  `null`; the other variant (page `3590, 1522`) reads `left` on both options. Both options are
  flex `fill` children, so the value is unused — a pre-existing asymmetry, not a defect to
  normalise.

**Regression at the drawn width: 0 differing pixels.** Before/after exports of
`DSN-10 · Cluster — laptop`, `L07 Settings`, `L08 Devices`, `L05 Free ride` and
`DSN-09 · Diagnostics — laptop` — `ImageChops.difference` bbox `None` on all five, 1440 × 900, and
re-checked after the 30 test instances were deleted. Exports:
`docs/penpot/exports/resp-row-cluster-1152.png`, `resp-row-cluster-1920.png`,
`resp-row-pref-1920.png`, `resp-row-section-1920.png`.

### The last eleven masters — notice, bars, topbar, table, dialog, stepper, panel, phone rows

Added 2026-12-12, closing the migration: after this pass **every master that has instances is
fluid**. Eleven masters, **129 instance roots** measured on the page (the brief said 100; the count
is higher because `pref-row-phone` 27 and `tab-bar` were not on it — see below, and `notice-row`
has 22, `ride-topbar` 14, `device-table-row-wide` 11, not 21 / 13 / 12). None of the eleven had a
constraint before; all were fully absolute except `pref-row` and `detail-panel`, which were already
flex.

| Master | Box | Inst. | Constraints (`left`/`top` unless stated) | Grows | `right`-anchored |
| --- | --- | ---: | --- | --- | --- |
| `notice-row` | 358 × 44 | 22 | `state-hit` left; `label`, `cause` **left+right** | `label`/`cause` 334 → 1896 @ 1920, flush at the right edge | — |
| `pref-row` | 464 × 56 | 10 | **already flex**: root column `row` fill + `divider` fill; inside `row` (flex row, gap 16) `label` fill, `value` 120 fix | `label` 328 → 1784 @ 1920 | `value` 120, ends flush |
| `pref-row-phone` | 358 × 48 | 27 | `label` left; `value` **left+right**; `chevron` right | `value` 124 → 1686 @ 1920 (28 right inset kept) | `chevron` 22 (0) |
| `bottom-bar-2` | 390 × 88 | 18 | **flex row** (`justifyContent: end`, padding 16/16): `slot-secondary` **fill** + `maxWidth 132`, `slot-primary` **fix** 200 + `leftMargin 26`; labels left+right inside their slots | nothing at ≥ 390 — pair stays 132 / 26 / 200 anchored right; **below 390 the secondary shrinks** (62 @ 320, primary holds 200) | both buttons: secondary 242 from right, primary 16 |
| `bottom-bar-3` | 390 × 88 | 9 | `bar`, `bar-edge` left+right; `slot-prev`/`slot-primary`/`slot-next` **scale**; labels left+right | all three scale: 114 → 561 @ 1920, gaps 8 → 39 | — (symmetric, 79 either side) |
| `ride-topbar` | 1440 × 64 | 14 | `bottom-rule` left+right; `exit` left; `name` **left+right** (240 right inset) | `name` 1116 → 1596 @ 1920, ends 240 before the right edge | — (the state slot is a frame sibling) |
| `device-table-row` | 808 × 56 | 9 | `category`, `device`, `device-sub` left; `connection`, `connection-sub` **left+right**; `signal-dot`, `signal`, `signal-sub`, `priority`, `priority-sub` right; `div` left+right | `connection` 140 → 1252 @ 1920 | `priority` (0), `signal` (80), `signal-dot` (202) |
| `dialog` | 406 × 274 | 6 | `head`, `body`, `rule`, `actions` left+right; `title` left+right, `close` right; `slot-hint` left; `fmt` left+right; `opt-1…3` **scale** and their `Text` left+right; the three action rows left+right; `btn-1` left+right, `btn-2` right; every `bg`/`label` inside a button left+right | nothing at 406; at the 358 shrink the column goes 358 → 310 and `btn-1` 171 → 123 | `btn-2` (16 gap kept), `close` (0) |
| `stepper-wide` | 560 × 96 | 4 | `label`, `bounds` left+right; `btn-minus`/`glyph-minus` left; `value-slot` **left+right**; `value`/`unit` **center**; `btn-plus`/`glyph-plus` right | `value-slot` 456 → 1816 @ 1920 | `btn-plus` 44 (0) |
| `detail-panel` | 320 × 900 | 2 | **already flex column**; `panel-edge` left + **top-bottom** | height, not width: `spacer` fill/fill, footer lands at the bottom (900 → 1200) | — |
| `cluster-row-phone` | 358 × 64 | 8 | `rule` left+right; `dot` left; `name`, `meta` **left+right**; `state` right | `name` 246 → 1808 @ 1920 (96 right inset, so the drawn 16 px overlap under `state` is preserved) | `state` 112 (0) |
| `tab-bar` | 390 × 56 | 0 | `top-rule` left+right; `tab-1…4` **scale**; `icon`/`label` inside **center** | tabs 98 → 480 @ 1920; at 358 the four scale to 89.6, i.e. the hand-drawn 90 | — |

**The phone rows' grower is the label, not a middle cell.** `pref-row-phone` (`label` 206, `value`
124, `chevron` 22) and `cluster-row-phone` (`name` 246, `state` 112) have no free middle cell — they
are three-zone rows like the phone header, so the text column is the only thing that can take the
delta and the trailing control holds the edge. `pref-row` did **not** need constraining at all: its
root is a flex column and `row` is a flex row with a 16 gap, so the 464 was only the master's box.

**Instance copies.** The same rules were applied a second time by child name to all 129 roots (700
child assignments). This session Penpot **did** carry the master save into the copies — 125 of 129
already read the new rule, and only four `notice-row` instances still had `left` — the opposite of
the row-family run, where none did. The second pass stays mandatory: it is idempotent, costs one
call, and is the only thing that guarantees the four. No drawn pixel moved either way.

**Three decisions the brief left open.**

- **`ride-topbar` stays pinned at the right, but the pin is not in the master.** The right cluster is
  a *sibling* in each ride frame (`window-switch` 1200…1416, `session-role` 1216…1416), not a child,
  so no constraint in the master can hold it. What the master can do is reserve the space: `name`
  gets a **240 right inset** (1416 − 1200 = the 216 slot + the 24 margin), so the title mask ends at
  the cluster's left edge at every width — 1200 at 1440, 1680 at 1920 — while `exit` stays at 24 and
  the rule spans the frame. The 240 is a drawn number, like the header's 16, and is the one place
  where a hidden or resized slot would leave slack.
- **A dialog is a fixed width with a max — 406, never wider.** It is sized by its body, not by the
  viewport: at Compact it is 406 in a 358 column (so it shrinks to the column, proven at 358), and at
  Medium and Wide it **stays 406** and is centred. A dialog that stretches to 1152 is a sheet, and
  `NFR-63` gives it no column span. The inner column is therefore `width − 48`, and the action pair
  keeps its 171 + 16 + 171 at 406 while the secondary absorbs the shrink (123 at 358) and the primary
  holds 171.
- **`bottom-bar-2` keeps the primary at 200 and the secondary capped at 132; `bottom-bar-3`
  distributes evenly.** The drawn gaps decide it. Bar-2 is 16 | **132** | 26 | **200** | 16 — two
  *different* widths, the primary 68 px wider: that asymmetry is the hierarchy, so the sizes are
  the constants and the single 26 gap is the free term. The master is a flex row
  (`justifyContent: end`, padding 16/16): `slot-secondary` is `fill` with `maxWidth 132`,
  `slot-primary` is `fix` 200 with `leftMargin 26`. That reproduces the 390 drawing exactly — the
  secondary lands at 16 — and at 1920 keeps the pair together at the right edge (secondary 1546,
  primary 1704, 16 from the right) instead of splitting it to the two ends of a 1920 bar (the split
  leaves a 1556 px hole; measured and rejected). Bar-3 is 16 | **114** | 8 | **114** | 8 | **114** |
  16 — three *equal* slots, an even distribution by construction, so all three scale together: 561
  each at 1920 with the 8 px gaps grown to 39, still three equal thirds. **Below 390 the secondary
  absorbs the deficit, not the primary**: insets 16 and gap 26 stay, the secondary shrinks 132 → 62
  at 320 while the primary holds 200 (**16 | 62 | 26 | 200 | 16**). **The floor is 320**; below it
  the secondary's widest label (`Cancel`, 51.74 px at 18/600) no longer fits and only the wrap would
  serve — not implemented, see the 2026-12-15 section at the end of this file.
- **Bar-3's nine instances carry two slots since 2026-12-12.** `slot-prev` is hidden on every
  instance (the phone has no back control, `LIVE-12`) and the pair re-lays to bar-2's 132 / 200 with
  `slot-next` `left` and `slot-primary` `leftright`, so at 1920 the primary absorbs the slack instead
  of leaving a 114 px hole. The 114 → 561 row above describes the master, which no longer has a drawn
  instance using all three slots.
- **The phone bar's label is 18/600 (2026-12-12).** The two bar masters shipped `13/600` — the label of
  a 40-high button in a 56-high slot, and the reason `Pause` read small beside a `Next` drawn at 18.
  The bar's ramp is by control height: 40 → 13, 48 → 15 (the laptop bar's `Pause`), 56 → 18, so the
  masters were raised to **18/600** (`slot-prev`, `slot-next`, `slot-secondary` `#F2F5F9`; `slot-primary`
  `#0B1020`) and all 72 phone bar labels now read 18/600, one line. Widest run 46.5 px (`Finish`) in the
  200 px primary; `Next` 35.9 px in 132. Overlaps unchanged — `04` 8, `07` 4, `DSN-02 · Stale — phone
  workout` 7; 0 new. The laptop bar stays 15/600 at 48 and is not affected.

**Where Penpot cannot express the rule.**

- **`bottom-bar-2` has no width-conditional wrap or `min-width`.** A free-standing board cannot be
  given `min-width` and Penpot has no breakpoint inside a master; the 320 floor is a consequence of
  the secondary's `fill` + `maxWidth 132` (`maxWidth` caps the growth above 390, not the shrink at
  the bottom). The absolute label-fit limit is 309.74 px (0 padding), so below 320 the secondary
  label overflows until the wrap — not modelled — takes over.
- **`notice-row`** — both text boxes grow, so at 1920 they are 1896 wide and their ink still starts at
  24; the slack is trailing white space inside the box, not a gap between siblings.
- **`stepper-wide`** — `value` and `unit` are a centred pair. `center` keeps each one's offset from the
  box centre (−18 and +40), so the pair stays a pair: 852 / 932 at 1920, centre 908, instead of
  collapsing onto the axis.
- **`dialog`** — the buttons' `bg` and `label` are children of `btn-*`. Constraining only the button
  left the 171-wide background overhanging a 123-wide button by 48 px (the footer-button trap from
  §5 of this file, again). `bg`/`label` `left+right` is what makes the shrink honest; the `opt-*`
  `Text` had the same defect.
- **`detail-panel`** — `panel-edge` is an *absolute* layout child; `top-bottom` is the only property
  that makes the 1 px edge follow 900 → 1200, and the flex `spacer` (`fill`/`fill`) is the vertical
  grower. Width is genuinely fluid already (every child fills).
- **`tab-bar`** — `scale` on the tab boards does not scale their `icon`/`label`; those needed
  `center` of their own, or a 480-wide tab keeps its 20 px glyph at the far left.

**Off-width proof** (14 scratch instances at `x = 10600`, exported, then deleted; page back to 115
roots). 1920 is the next page width above the drawn one; the phone rows are also read at 560:

| Master | @ drawn (control) | @ 1920 / 560 | Rule held |
| --- | --- | --- | --- |
| `notice-row` | 358: label 334 | 1896, ends 1920 | text box = width − 24 |
| `pref-row` | 464: label 328, value 344 | 1920: label 1784, value 1800 | flex gap 16 kept |
| `pref-row-phone` | 358: value 206 w124 | 1920: w1686 → 1892; 560: w326 → 532 | chevron 22 at the edge, 6 gap |
| `bottom-bar-2` | 390: sec 16, prim 174 | 1920: sec 1546, prim 1704 | gap 26, primary 16 from right |
| `bottom-bar-3` | 390: 16 / 138 / 260 | 1920: 79 / 679 / 1280, w 561 | equal thirds, gaps 8 → 39 |
| `ride-topbar` | 1440: title 84 w1116 | 1920: w1596 → 1680, r 240 | slot space reserved |
| `device-table-row` | 808: conn 460 w140 | 1920: conn w1252 → 1712, dot 1712, signal 1724, priority 1840 | 6 / 12 / 8 gaps kept |
| `dialog` | 406: actions 358 | 358: actions 310, btn-1 123, btn-2 139 | bg follows the button |
| `stepper-wide` | 560: slot 52 w456 | 1920: w1816 → 1868, plus 1876 | pair centred (852/932) |
| `detail-panel` | 320 × 900 | 400 × 1200: edge 1 × 1200, spacer 722, footer 1136 | footer at the bottom |
| `cluster-row-phone` | 358: name 246 | 1920: w1808 → 1824, state 1808; 560: w448, state 448 | 16 overlap under `state` kept |
| `tab-bar` | 390: 4 × 98 | 1920: 4 × 480, icons centred | even quarters |

Exports: `resp2-*.png` in `docs/penpot/exports/` — fourteen: ten at 1920, `detail-panel` at
400 × 1200, `dialog` at 358, and the two phone rows at 560.

**Regression at the drawn width: 0 differing pixels.** Before/after exports of `13 History`,
`11 Notice dialog`, `L03 Ride`, `L07 Settings`, `DSN-13 · Pair a device — phone` and
`DSN-09 · Diagnostics — phone` are byte-identical — `ImageChops.difference` bbox `None`, sha256 equal
on all six, 390 × 844 and 1440 × 900. Exports: `regress-before-*.png` / `regress-after-*.png`.

### The nine, re-verified against the page — 2026-12-12

Counted again after the four deletions, with a full-depth walk (`instance.children` recursed to the
leaf, a nested copy's own root included and its inside left to its own component). The **brief said
nine masters / 92 instances / 393 boxes**; the page reads **nine masters / 94 instance roots / 745
rule-carrying child boxes**. The two extra roots are the `DSN-03 · Notice expanded — laptop` clone
(§6), which added the 22nd `notice-row` and the 14th `ride-topbar`; the brief's 21 and 13 are the
pre-clone numbers. 393 could not be reproduced on the page — 383 is the count at first level, 745 at
full depth — so the measured pair is recorded here rather than the brief's figure.

| Master | Roots | Boxes | Rules (left/top unless stated) | Grows | Trailing cell |
| --- | ---: | ---: | --- | --- | --- |
| `notice-row` | 22 | 88 | `state-hit`, `state-dot` left; `label`, `cause` **left+right** | `label`/`cause` 334 → 1896 | flush, 0 |
| `bottom-bar-2` | 18 | 108 | `bar`, `bar-edge` left+right; `slot-secondary`, `slot-primary` **right**; slot labels left+right | `bar` 390 → 1920 | `slot-primary`, 16 |
| `ride-topbar` | 14 | 56 | `bottom-rule` left+right; `exit`, `exit-glyph` left; `name` **left+right** | `name` 1116 → 1596 | `name`, 240 |
| `pref-row` | 6 (10 with the four in `detail-panel`) | 24 | `row`, `divider` left+right; flex row inside: `label` fill, `value` 120 fix | `label` 328 → 1784 | `value`, 0 |
| `device-table-row` | 9 | 99 | `category`, `device`, `device-sub` left; `connection`, `connection-sub` **left+right**; `signal-dot`, `signal`, `signal-sub`, `priority`, `priority-sub` **right**; `div` left+right | `connection` 140 → 1252 | `priority`, 0 |
| `bottom-bar-3` | 9 | 72 | `bar`, `bar-edge` left+right; `slot-prev`/`slot-primary`/`slot-next` **scale**; labels left+right | all three 114 → 561 | `slot-next`, 79 |
| `dialog` | 6 | 192 | `head`, `body`, `rule`, `actions` left+right; `title` left+right, `close` right; `slot-hint` left; `fmt` left+right; `opt-1…3` **scale**, their `Text` left+right; the three action rows left+right; `btn-1`/`btn-full` left+right, `btn-2` right; every `bg`/`label` left+right | `head` 358 → 1872 | `btn-2`, 24 |
| `stepper-wide` | 4 | 36 | `label`, `bounds` left+right; `btn-minus`/`glyph-minus` left; `value-slot` **left+right**; `value`/`unit` **center**; `btn-plus`/`glyph-plus` right | `value-slot` 456 → 1816 | `btn-plus`, 0 |
| `detail-panel` | 2 | 70 | flex column; `panel-edge` left + **top-bottom**; `spacer` fill/fill | height 900 → 1200 | footer, 24 from the bottom |

**Instance pass: 0 changes needed.** The walk compared every one of the 745 boxes against its
master's rule *before* assigning: **745 of 745 already matched**, 0 mismatches, 0 writes. Penpot
carried this set in full — the opposite of the row-family run (§8, 0 of 188) and cleaner than the
last pass (125 of 129). A re-assignment pass still ran in the same call and is a no-op by
construction.

**Off-width, numbers only** (18 scratch instances at `x = 10600`, drawn width and 1920, child boxes
read with `resize()`, then removed — page back to 115 roots, 90 top-level instance roots of the nine
re-counted, no copy left at `x ≥ 10000`):

| Master | Drawn | @1920: grower | @1920: trailing cell from the right edge |
| --- | --- | --- | --- |
| `notice-row` | 358: `label` 334 | `label` **1896** | `label` **0** |
| `bottom-bar-2` | 390: `bar` 390 | `bar` **1920** (slots fixed 132/200) | `slot-primary` **16** |
| `ride-topbar` | 1440: `name` 1116 | `name` **1596** | `name` **240** |
| `pref-row` | 464: `label` 328 | `label` **1784** | `value` **0** (120 wide) |
| `device-table-row` | 808: `connection` 140 | `connection` **1252** | `priority` **0** |
| `bottom-bar-3` | 390: slots 114 | `slot-primary` **561** | `slot-next` **79** |
| `dialog` | 406: `head` 358 | `head` **1872** | `btn-2` **24** |
| `stepper-wide` | 560: `value-slot` 456 | `value-slot` **1816** | `btn-plus` **0** |
| `detail-panel` | 320 × 900 | 400 × 1200: `spacer` **722** | `panel-footer` **24** from the bottom |

`dialog`'s 1920 row is a probe of the anchors, not a permitted width — `NFR-63` caps it at 406 (§4);
the 358 row is the only width it takes below the cap: `head` and `actions` 310,
`btn-1` 123 with its `bg` 123 (no overhang), `btn-2` 171 at 24 from the right. `detail-panel` is
height-fluid only — 1920 is not a width it may take, so its proof is 400 × 1200: `panel-edge` 1 ×
1200, `spacer` 722, footer 24 above the bottom.

**Regression across the deletions and the pass: 0 differing pixels.** Seven frames exported before
and after — `DSN-11 · Export failed — phone`, `DSN-11 · Export failed — laptop`,
`DSN-01 · Devices — roles and states`, `DSN-02 · Stale — phone workout`,
`DSN-03 · Rail — three notices`, `DSN-08 · Heart-rate zones — laptop`, `L06 Setup` — cover all nine
masters and both device classes. Every pair: `ImageChops.difference` **bbox `None`, 0 changed pixels**,
sha256 equal, 390 × 844 and 1440 × 900. Exports: `mig3-before-*.png` / `mig3-after-*.png`.

**Library after the run: 52 components** (56 before the four deletions), 115 page roots unchanged.

### The section gap is a maximum, not a fixed value — 2026-12-12

`DSN-10 · Cluster — read-only` and `— take over` sat with a header→`MEMBERS` gap of 0 while the other
cluster frames hold 60. The 60 could not simply be added: the last row already ends at 890 in a 900
frame, so a fixed 60 would push the table 50 px through the floor. The gap is therefore a **maximum**:
the content column is a flex column and one spacer between the header and the first section takes what
is left, up to 60 — the rows keep their own heights.

**Mechanism, per frame.** A board `content` at 264, 64 (1152 wide, `top-bottom` constrained so the
frame's height reaches it), flex **column**, `rowGap 0`, no padding. Each section is wrapped in a
`blk-*` board whose height is its drawn span; its `topMargin` is the drawn gap (10 between sections,
4 after the failover notice). The first flow child is `gap / section-top`, `verticalSizing: fill` with
`minHeight 0` and `maxHeight 60` — it absorbs the leftover and never adds to it.

| Frame | `content` | Header bottom | `MEMBERS` label | Spacer | Header→`MEMBERS` | Last row bottom | Inset |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `— read-only` | 264,64 · 1152 × 826 | 64 | 64.01 | 0.01 | **0.01** | 890.01 | 9.99 |
| `— take over` | 264,64 · 1152 × 826 | 64 | 64.01 | 0.01 | **0.01** | 890.01 | 9.99 |
| `— failover` | 264,64 · 1152 × 824 | 64 | 124 | 4 | **60** | 884 | 16 |

Frame-relative. `— failover`'s 60 is the notice band (56) plus the 4 px spacer that follows it, so its
spacer budget is 4 = 60 − 56, not 60: the band is fixed, the 4 is the flexible term, and the table
under it does not move.

**Off-width proof, numbers only.** A clone of `— read-only` at 10 600, 47 600, resized after the wrap,
read in a later call, then deleted (page back to 127 roots):

| Frame height | Column | Spacer | Header→`MEMBERS` | Last row bottom | Row boxes |
| ---: | ---: | ---: | ---: | ---: | --- |
| 900 (drawn) | 826 | 0.01 | 0.01 | 890.01 | 10 × 1152 × 56 |
| 940 | 866 | 40 | 40 | 930 | 10 × 1152 × 56 |
| 1000 | 926 | 60 | 60 | 950 | 10 × 1152 × 56 |
| 1200 | 1126 | 60 | 60 | 950 | 10 × 1152 × 56 |

The gap stops at 60 — at 1200 the extra 250 px stays below the table — and every row at every height
is still 1152 × 56, so the drawn row geometry survives the frame change.

**Regression.** Every shape that existed before the wrap in the three frames reads its drawn
x / y / width / height back within 0.03 px (169 + 169 + 165 shapes, 0 mismatches), 0 overlapping row
boxes, and no shape outside the frame except the three pre-existing `cap-*-5` text boxes, whose
200-wide box always overran the right edge by 48 px (unchanged).

**Where Penpot cannot express the rule.** There is no `max-gap` on a layout: the cap lives on the
spacer's `maxHeight`, so the mechanism needs a spacer child and cannot be a `rowGap` number. A fill
child never reaches 0 — the engine floors it at 0.01 px — which is why the two tight frames read 0.01
instead of 0 and their rows sit 0.01 px below the drawn y. Shrinking a frame below its content
collapses the gap first and then lets the table overflow; that is the rule (`shrink the gap, not the
row`) and the reason the column carries no min height.

### The gap family closes — three more frames, 2026-12-12

`— reconverged`, `— proposal` and `— claim conflict` carried the same header→`MEMBERS` gap of 0 as
`— read-only` / `— take over` before their wrap. The same mechanism was applied: a `content` board at
264, 64 · 1152 × 826 (`top-bottom` constrained), flex column, `rowGap 0`, no padding; a
`gap / section-top` spacer as first child (`fill`, `minHeight 0`, `maxHeight 60`); each drawn section
wrapped in a `blk-*` board whose height is its own span and whose `topMargin` is the drawn gap
(10 between sections, 18 / 44 where the clone carried them).

| Frame | `content` | Header bottom | `MEMBERS` label | Spacer | Header→`MEMBERS` | Last block bottom | Inset |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `— reconverged` | 264,64 · 1152 × 826 | 64 | 80 | 16 | **16** | 890 | 10 |
| `— proposal` | 264,64 · 1152 × 826 | 64 | 64.01 | 0.01 | **0.01** | 890.01 | 9.99 |
| `— claim conflict` | 264,64 · 1152 × 826 | 64 | 104 | 40 | **40** | 890 | 10 |

The three differ because the spacer is the leftover, not a constant: `proposal` is full (its block
spans add to 826 exactly, including the 290-high replica block that holds the proposal statement and
its queue row), `reconverged` leaves 16, and `claim conflict` leaves 40 — its statement block ends at
850 in the drawn frame, so the table sits 40 lower and every frame still lands its last element on
890 (10 px inset). On `claim conflict` the `STORE —` line is inside `blk-quorum` (90 high, not 62),
which is where the section already kept it; the 44 px gap that follows the quorum chip was therefore
split as 8 before the store line and 16 after it, exactly as drawn.

**Regression by numbers.** Every shape that existed reads its drawn x / width / height back exactly
and its y shifted by the frame's spacer — 36 / 33 / 32 shapes, 0 mismatches, max Δx 0, max Δy 0;
block boxes 0 overlaps, 0 root overlaps. No row was resized (all 56-high rows still 56).

### `bottom-bar-2` below 390 — primary fixed 200, secondary shrinks to 62 @ 320 — 2026-12-15

Card `t_54cda024`, follow-up to `t_0f3da8d8`. Master `cmp / bottom-bar-2` (`8adcd522…`, 390 × 88),
read at 390 / 600 / 320 / 1920 on fresh instances and on 320 × 927 clones of
`DSN-13 · Enter the code — phone` and `DSN-13 · Incompatible peer — phone`. Two things were wrong
with the rule as recorded:

1. **The master was a flex row with `slot-primary` as the `fill` child and `justifyContent: start`.**
   At 320 the primary shrank 200 → 130 (16 | 132 | 26 | 130 | 16), making the primary 2 px narrower
   than the secondary and reversing the hierarchy; at 1920 it grew to 1730 while the secondary
   stayed at 16, so the pair split to the two ends instead of holding the drawn right-anchored
   132 / 200 pair in the §9 row above.
2. §9 said "the floor is 390 … needs the R3 wrap". R3 has no bottom-bar rule, and a wrap is not
   expressible here: two 56-high rows with an 8 px gap and the 16 px insets need a ≥ 152-high bar
   against the fixed 88 (R5), and Penpot has no width-conditional layout.

**Decision — the secondary absorbs the below-390 shrink, the primary never shrinks.** The 200 px
primary is the hierarchy constant (68 px wider than the 132 secondary; its widest label
`Pair 1 device` inks 97.28 px, 51.36 px slack each side). The secondary's widest label is `Cancel`,
51.74 px at 18/600. Master edit (property writes only; `bar`/`bar-edge`, label boxes and typography
untouched):

- `flex.justifyContent` `start` → `end` (padding 16/16, `alignItems: end`, `wrap: nowrap` kept);
- `slot-secondary.layoutChild`: `horizontalSizing` `fix` → `fill`, `maxWidth` 132;
- `slot-primary.layoutChild`: `horizontalSizing` `fill` → `fix` (200 and `leftMargin` 26 kept).

Read-back of fresh instances in a later call:

| width | secondary | gap | primary | right inset | note |
|---:|---|---:|---|---:|---|
| 390 (drawn) | 132 at 16 | 26 | 200 at 174 | 16 | **delta 0** on all 25 roots (24 on frames + 1 `COMPONENTS` sample): 0 geometry diffs, 0 ink diffs |
| 600 | 132 at 226 | 26 | 200 at 384 | 16 | pair right-anchored, pair width 358 |
| 1920 | 132 at 1546 | 26 | 200 at 1704 | 16 | restores the documented row above (before: primary 1730, split left) |
| 320 | 62 at 16 | 26 | 200 at 104 | 16 | **16 | 62 | 26 | 200 | 16**; `Cancel` 51.74 (5.13 each side), primary unchanged |

Both `DSN-13` frames cloned at 320 × 927: bar `0, 839` · 320 × 88; `slot-secondary` 16…78 (`Cancel`,
ink 51.74, 5.13 slack each side), `slot-primary` 104…304 (`Pair`, ink 30.8, 84.6 slack each side),
0 overlaps, 0 overhang. At 320 the secondary's ink padding is 5.13 px; the absolute label-fit limit
with zero padding is 16 + 51.74 + 26 + 200 + 16 = **309.74**, so **320 is the floor** (narrowest
phone class). Below 320 no rule is stored: the wrap is the fallback and is not implemented (needs a
≥ 152-high bar, R5 fixes 88).

**Why not the R3 wrap:** stacked 56-high rows + 8 gap + 16 padding need 152 > 88; full-width rows
would drop the fixed 132 / 200 slots (the hierarchy constant); either raises the bar over the frame
content on all 24 instances. **Why not permit the shrinking primary** (the previous behaviour): it
took the primary 70 px below 390 (130 at 320, 2 px narrower than the secondary) and stretched it to
1730 at 1920.

**Verification.** Baseline snapshot of all 25 instance subtrees taken before the master edit and
diffed in a later call: **0 geometry diffs, 0 ink diffs at 390**; only the three intended layout
changes per copy (`slot-secondary` hs/maxWidth, `slot-primary` hs, flex justifyContent) differ.
Scratch instances and frame clones created at `x 7000–8800`, measured, deleted: page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**; no exports. Full record:
`fixes-2026-12-15-bottom-bar-2-below-390.md`.

### `11 Notice dialog` — frame-level constraints, 320 and 480 measured — 2026-12-15

Card `t_7f2cbb89`. File `V01.1`, page `Page 1`; root `11 Notice dialog` at `0, 14236`, **390 × 844**,
`frame.flex` **still `null`** (3 direct children constraint-driven; 105 nodes incl. frame: **5
component-instance roots** — `cmp / segmented`, `cmp / notice-badge`, `cmp / scale-stepper`,
`bottom-bar-3`, `cmp / notice-dialog` — and 100 hand-built nodes). Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export.

**Mechanism.** The frame stays layout-less; its three direct children are constrained:
`background-04` and `scrim` `leftright` + `topbottom`, the dialog instance `leftright` + `top`.
`background-04` (the screen-04 backdrop) was already a flex column (gap 16, padding 16) whose
`header` / `gauge` / `progress-bar` were `layoutChild.horizontalSizing = fill`; `stats` and `spacer`
were `fix` and are now **`fill`** (their drawn boxes stay 358 at 390). `bottom-bar` is the column's
absolute child (`layoutChild.absolute = true`, y 756) and follows through its constraints
`leftright` + `bottom`; inside the `bottom-bar-3` instance the `bar` surface is `leftright` +
`topbottom` (`bar-edge` was already `leftright`), so the bar and its hairline follow 320/480 while
the two visible `fill` slots (primary/next, 8 px gap) shrink evenly. The dialog instance stays a
flex column; its `head` / `notice-body` / `actions` / `countdown-caption` / `countdown-track` were
already fill and shrank 326 → 256 / 416 with the instance; the track's `fill` rectangle was
`left` → `leftright`.

Per-child constraints written (**45 constraint writes + 2 layoutChild fills**, property writes only,
no resize, no master edit):

| block | children and constraints |
|---|---|
| `11 Notice dialog` (direct) | `background-04` `leftright`/`topbottom`; `scrim` `leftright`/`topbottom`; `cmp / notice-dialog` `leftright`/`top` |
| `background-04` (flex column) | `header`, `gauge`, `progress-bar` unchanged `fill`; `stats`, `spacer` `layoutChild.horizontalSizing` `fix` → `fill`; `bottom-bar` `leftright`/`bottom` (absolute child); `bar` inside the bar instance `leftright`/`topbottom` |
| `header` | `header` `leftright`; `block-name`, `block-sub` stay `left`; `cmp / segmented` `right` (keeps 16 px right inset) |
| `gauge` | `gauge-graphic` **`center`** (the 358 × 280 arc group stays a true circle, no horizontal squash); `value-watt`, `unit-watt`, `delta-to-target` `leftright` (centred text keeps centre); `cmp / notice-badge` `right` (8 px inset) |
| `progress-bar` | 7 `seg` rectangles **`scale`**; `ss-overlay` `leftright`; 4 `ss-mark` rectangles **`scale`** (marks stay on their segments) |
| `stats` | 11 right-column children **`right`** (`caption-avg`, `average` ×3, right `unit` ×3, time `current` ×2, time `unit` ×2); 5 `label` rows `leftright`; left column `left` (`caption-now`, `current` ×3, left `unit` ×3) |
| `spacer` | `target-label`, `target-value` `leftright` (right-aligned, keep 16 px right inset); `cmp / scale-stepper` stays `left` |
| `cmp / notice-dialog` (instance) | `cmp / notice-dialog` `leftright`/`top`; `countdown-track/fill` `leftright`; flex children already `fill` (incl. `action-primary`, 326 → 256 / 416) |

**390 read-back.** Baseline snapshot of all 105 nodes before the write, diffed in a later call after
the clones were deleted: **0 geometry diffs, 0 ink diffs** (every `px/py/w/h` and `textBounds`
identical); only the 45 constraint values and the two `layoutChild` fills differ. Frame stays
`390 × 844` at `0, 14236`, `flex = null`.

**Off-canvas clones — `320 × 844` and `480 × 844`, measured in calls separate from the write and
from clone creation, then deleted:**

| block | 390 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame | 390 × 844 | 320 × 844 | 480 × 844 |
| `background-04` / `scrim` | 390 × 844 | 320 × 844 | 480 × 844 |
| `header` (frame-local) | `16, 16` 358 × 48 | `16, 16` **288** × 48 | `16, 16` **448** × 48 |
| `cmp / segmented` (header-local → frame) | 182 → 198…374 | 112 → **128…304** | 272 → **288…464** |
| `gauge` | `16, 80` 358 × 280 | `16, 80` **288** × 280 | `16, 80` **448** × 280 |
| `gauge-graphic` (gauge-local x, w) | 0, 358 | **−35, 358** (arcs 44…244, centred) | **45, 358** (arcs 124…324, centred) |
| `value-watt` ink (frame-local, centre) | 144.33…245.67 (195) | 109.33…210.67 (**160**) | 189.33…290.67 (**240**) |
| `cmp / notice-badge` (gauge-local) | 306…350 | **236…280** (8 px inset) | **396…440** (8 px inset) |
| `progress-bar` (frame-local) | `16, 376` 358 × 12 | `16, 376` **288** × 12 | `16, 376` **448** × 12 |
| `seg` widths (7) | 69 / 69 / 21 / 69 / 21 / 69 / 28 | **55.51 / 55.51 / 16.89 / 55.51 / 16.89 / 55.51 / 22.53** (ends 288) | **86.35 / 86.35 / 26.28 / 86.35 / 26.28 / 86.35 / 35.04** (ends 448) |
| `ss-overlay` / `ss-mark` (4) | 358; marks 0 / 71 / 165 / 259, 69 wide | 288; marks **0 / 57.12 / 132.74 / 208.36**, 55.51 wide (on their segs) | 448; marks **0 / 88.85 / 206.48 / 324.11**, 86.35 wide (on their segs) |
| `stats` | `16, 404` 358 × 274 | `16, 404` **288** × 274 | `16, 404` **448** × 274 |
| right column ink (frame-local, avg / caption) | 269.09…306 / 315.66…336 | **199.09…236 / 245.66…266** (−70) | **359.09…396 / 405.66…426** (+90) |
| `label` box (frame-local) | 16…336 (320 wide) | **16…266** (250 wide) | **16…426** (410 wide) |
| left column ink (`current 218` / `unit W`) | 16…52.91 / 58.90…69.11 | unchanged | unchanged |
| `spacer` | `16, 694` 358 × 62 | `16, 694` **288** × 62; target ink ends **304** (16 inset) | `16, 694` **448** × 62; target ink ends **464** (16 inset) |
| `bottom-bar` (frame-local) | `0, 756` 390 × 88 | `0, 756` **320** × 88; `bar`/`bar-edge` **320**; primary **24…160**, next **168…304** (136 each) | `0, 756` **480** × 88; `bar`/`bar-edge` **480**; primary **24…240**, next **248…464** (216 each) |
| `cmp / notice-dialog` | `16, 288` 358 × 228 | `16, 288` **288** × 228; inner **256** | `16, 288` **448** × 228; inner **416** |
| dialog `notice-body` ink | 321.81 wide, 2 lines (37.42 high) | **257.43 wide, 3 lines (55.42 high)** — 1.43 px metric overshoot past its 256 box, 14.57 px inside the dialog edge | 412.49 wide, 1 line (37.42 high) |
| dialog `action-primary` / track fill | 326 | **256** / **256** | **416** / **416** |

**Height proof (extra clone `320 × 927`, measured, deleted):** `background-04` and `scrim` **320 × 927**;
`bottom-bar` moves to **`0, 839` 320 × 88** (floor 927, flush as drawn); `bar` / `bar-edge` 320;
dialog stays `16, 288` 288 × 228; header/gauge/progress/stats/spacer keep their y. The vertical anchors work.

**Audit.** 0 painted-shape overlaps new at 320 or 480 (58 visible painted pairs at 390 / 320 / 480);
0 shapes or inks outside the frame; text-ink-outside-parent count unchanged (6 pre-existing at 390,
same paths at 320/480); **one new ink-vs-control contact at 320**: `block-name` ink ends at frame x
**128.99**, `cmp / segmented` starts at frame x **128** (header-local 112) → **0.99 × 16.02 px**
overlap into the segmented control at its left edge. Header content needs 112.99 + 176 = **288.99**
in the 288 px column, so the zero-gap floor is frame width **321** (at 480 the gap is **159.01**;
at 390, 69.01). Type and control sizes are fixed (R5), so no retitle/resize was made; 320 is 0.99 px
below the header's zero-gap fit.

**Cleanup.** Clones `TMP-11-320`, `TMP-11-480`, `TMP-11-320x927` removed; page back to **170 roots**,
**0 `TMP-`**, **625 interactions**, **0 dangling**; no export files written to `docs/penpot/exports`.

### `12 Sync` — frame-level constraints, 320 and 480 measured — 2026-12-15

Card `t_92d0f61a`. File `V01.1`, page `Page 1`; root `12 Sync` at `0, 46992`, **390 × 1100**,
`frame.flex` **still `null`** (all 21 direct children constraint-driven). 96 nodes incl. frame:
**11 component-instance roots** (`cmp / screen-header-phone`, `cmp / sync-state-chip` ×5,
`segmented-3`, `cmp / list-tile` ×3, `cmp / pref-row`) and 54 nodes inside component instances;
41 hand-built nodes. Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay /
34 close-overlay), **0 dangling**; no export.

**Mechanism.** The frame stays layout-less; all 21 direct children sit on the 16 px column
(`x 16`, `w 358`) and are now `leftright` (right inset 16 kept); `action-disconnect` adds
`bottom` (16 px inset at the 1100 floor, proven on a taller clone). Nested blocks are constrained
where they are not already flex — `pref-row` (`field-map`) and `screen-header-phone` were already
flex rows/columns and needed no child writes. 53 constraint property writes on 52 nodes (property
writes only: no `resize`, no `layoutChild` change, no master edit). Masters read back untouched
after the pass: `list-tile` children `left/top`, `segmented-3` options `left` with their `Text`
children `left`.

Per-child constraints written:

| block | children and constraints |
|---|---|
| `12 Sync` (direct, 21) | `cmp / screen-header-phone`, `over-sync`, `sync-metadata`, `sync-download`, `sync-library`, `sync-upload`, `action-disconnect`, `overline-queue`, `row-metadata-state`, `row-download-state`, `row-library-state`, `row-import-state`, `row-upload-state`, `overline-athlete`, `seg-athlete`, `overline-fields`, `overline-category`, `dest-intervals`, `dest-strava`, `dest-garmin`, `field-map` all `leftright`; `action-disconnect` also `bottom` |
| toggle rows (`sync-metadata` / `-download` / `-library` / `-upload`, 358 × 56) | `label` `leftright`; `toggle-hit` `right` (44 × 44 kept, 16 px frame inset); `switch`/`knob` inside unchanged |
| `action-disconnect` | `label` `leftright` (centre keeps centre) |
| state rows (`row-metadata-state` / `-download-` / `-library-` / `-import-` / `-upload-state`, 358 × 44) | `label` `leftright`; `meta` stays `left`; `cmp / sync-state-chip` `right` (120 × 24 kept, flush to the row end) |
| destination tiles (`dest-intervals` / `dest-strava` / `dest-garmin`, `list-tile` 358 × 72) | `bg` `leftright`; `name` `leftright`; `meta` stays `left`; `status-label` `right` (32 px right inset kept); `status-dot` stays `left` |
| `seg-athlete` (`segmented-3` instance, flex row) | `opt-1` / `opt-2` / `opt-3` stay `fill` flex children; each option's `Text` `leftright` (so the centred label follows its shrinking segment) |
| `field-map` (`pref-row` instance, flex column) | already flex: `row`/`divider` `fill` + `leftright`, `label` `fill`, `value` `fix` 120 + `leftright` — unchanged |
| `cmp / screen-header-phone` (flex row) | instance `leftright`; `title-block` already `fill`/`fix`, `title`/`subtitle` already `leftright` — unchanged |

**Why `meta` stays `left`** (state rows and tiles): the 320 row frees 160 px (row) / 120 px (tile)
between the left edge and the right-anchored chip/status. The longest state meta inks **144.38**
(still fits 160), but the longest tile meta (`upload 2847193642 · ride 8f3c2a1b`) inks **158.53**
and would wrap in the 120 px tile slot; queue-row precedent (`label` `leftright`, `meta` `left`,
`chip` `right`) is followed for both.

**390 read-back.** Baseline snapshot of all 96 nodes before the write, diffed in fresh calls after
the write and again after deleting the clones: **0 geometry diffs, 0 ink diffs** (every `px/py/w/h`
and `textBounds` identical), 0 other diffs; only the 53 constraint property values differ. Frame
stays `390 × 1100` at `0, 46992`, `flex = null`.

**Off-canvas clones — `320 × 1100` and `480 × 1100`, measured in calls separate from the write and
from clone creation, then deleted** (`TMP-SYNC-320` at `7000, 46992`, `TMP-SYNC-480` at
`7600, 46992`):

| block | 390 (drawn) | 320 × 1100 | 480 × 1100 |
|---|---|---|---|
| frame | 390 × 1100 | 320 × 1100 | 480 × 1100 |
| 21 direct children (all) | `16, y` **358** wide | `16, y` **288** wide | `16, y` **448** wide |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288** × 48 | `16, 16` **448** × 48 |
| `title-block` (header-local, w) | 60, 9 · 246 | 60, 9 · **176** | 60, 9 · **336** |
| `title` ink (frame x) | 76–204.10 (128.10) | unchanged | unchanged |
| `action-slot` (header-local → frame) | 314 → 330–374 | **244** → 260–304 | **404** → 420–464 |
| toggle-row `label` box w | 260 | **190** | **350** |
| toggle-row `toggle-hit` (frame x) | 330–374 | **260–304** | **420–464** |
| state-row `label` box w | 230 | **160** | **320** |
| state-row `label` ink right (max) | 16 + 106.58…132.98 | same (148.98 max; chip box starts 184) | same |
| state-row `meta` box w | 230 (`left`) | 230 (`left`; ink ends 16 + 144.38 = **160.38**, chip ink starts **206**) | 230 (`left`) |
| state-row `chip` (frame x) | 254–374 | **184–304** (ink starts 206) | **344–464** (ink starts 366) |
| `action-disconnect` box | `16, 1028` 358 × 56 | **288** × 56; ink 65.47–254.53 (centred) | **448** × 56; ink 145.47–334.53 |
| tile `bg` | 358 × 72 | **288** × 72 | **448** × 72 |
| tile `name` box (tile-local x, w) | 32, **190** | 32, **120** (ink 48–136.31 max) | 32, **280** |
| tile `meta` box (tile-local x, w) | 32, **190** (`left`) | 32, 190 (`left`; Strava ink ends **206.53**, status ink starts **216.39** → 9.86 gap) | 32, 190 (`left`) |
| tile `status-label` box (tile-local → frame) | 230–326 → 246–342 | **160–256** → **176–272** | **320–416** → **336–432** |
| tile `status-label` ink right edge (frame) | 342 | **272** (= 320 − 48) | **432** (= 480 − 48) |
| `seg-athlete` | 16, 956 · 358 × 40; opts 119.33 ×3 | **288** × 40; opts **96 / 96 / 96** | **448** × 40; opts **149.33 ×3** |
| `seg` `Text` boxes (at 320 / 480) | 119 / 119 / 120 | **95.67 / 95.67 / 96.67** | **149 / 149 / 150** |
| `seg` inks (frame x, 3) | 67.65–83.35 · 168.61–221.05 · 291.34–338 | **55.65–71.35 · 133.28–185.72 · 232.67–279.33** | **82.15–97.85 · 213.11–265.55 · 366.34–413** |
| `field-map` row / label / value / divider | 358; 222; `238, 19.5` 120; 358 | **288; 152; `168, 19.5` 120; 288** | **448; 312; `328, 19.5` 120; 448** |
| `field-map` value ink right edge (frame) | 374 | **304** (= 320 − 16) | **464** (= 480 − 16) |

Segment boxes at 320: 16–112 / 112–208 / 208–304 (centres 64 / 160 / 256; inks centred 63.5 / 159.5 / 256).

**Height proof (extra clone `320 × 1200`, measured, deleted):** `action-disconnect` moves to
`16, 1128` **288 × 56** (bottom inset **16**; floor 1200); header, overline, tiles and `seg-athlete`
keep their y (`16 / 80 / 180 / 956`). The bottom anchor works and no direct child carries a stale
top offset.

**Audit.** 16 painted shapes and 41 text layers at all three widths. Painted-shape overlap pairs
identical at 390 / 320 / 480 (3 pre-existing `bg × status-dot` pairs inside the three tiles, 36 px²
each); **0 ink-vs-ink overlaps** at any width; ink-over-painted list identical at all widths (texts
over their tile `bg`, 9 pairs); 0 shapes or inks outside the frame; text-ink-outside-parent count
unchanged (**2 pre-existing**: `title` ink top 24.07 against its `title-block` top 25, 0.93 px glyph
overshoot, and hidden `subtitle`, same at all widths).

**Cleanup.** Clones `TMP-SYNC-320`, `TMP-SYNC-480`, `TMP-SYNC-320x1200` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions**, **0 dangling**; no export files written to
`docs/penpot/exports`.

### `13 History` — frame-level constraints, 320 and 480 measured — 2026-12-15

Card `t_fbded6fd`. File `V01.1`, page `Page 1`; root `13 History` at `0, 25776`, **390 × 844**,
`frame.flex` **still `null`** (all 15 direct children constraint-driven). 84 nodes incl. frame,
80 visible (hidden `back-block`/`back`/`back-glyph`, `subtitle`): **4 component-instance roots**
(`cmp / screen-header-phone`, `menu`, `filters/cmp / segmented`,
`filters/chip-hit/cmp / interval-chip`) and 13 hand-built direct children. Page **170 roots**,
**625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay; 10 of them on this
frame), **0 dangling**; no export; no master edited.

**Mechanism.** The frame stays layout-less; 13 of the 15 direct children are `leftright` — the
twelve on the 16 px column (`x 16`, `w 358`, right inset 16 kept): `cmp / screen-header-phone`,
`filters`, `month`, `row-ride-1…5`, `divider-1…4`, plus `tab-bar`, which adds `bottom` (16 px
inset at the floor, proven on a 927-high clone). `menu` (44 × 44 at `330, 18`) and `tmpl-caret`
(20 × 40 on the chip's right padding) are `right`. Nested blocks follow the same way, with **one deliberate
exception — the `filters` row became a flex row** (§ below). (`tmpl-caret` was later reparented into
`chip-hit` by the visible-defect fix below; the frame has **14** direct children since.) **47 constraint property writes on 46
nodes** (46 horizontal + `tab-bar` `constraintsVertical = bottom`), plus the `filters` flex row
(`columnGap 42`, `justifyContent space-between`, `alignItems start`) with the segmented instance
`layoutChild.horizontalSizing = fill`, `maxWidth = 176`. No `resize`, no `layoutChild` on the frame
itself, no master edit. Masters read back after the pass, untouched: `segmented` options
`left`/`null` with their `Text` children `null`, `interval-chip` `bg` `left/top` + `label`
`left/top`, `screen-header-phone` `title`/`subtitle` `leftright/top`, `menu` dots `left/top`.

| block | children and constraints |
|---|---|
| `13 History` (direct, 15 at this pass; **14** since the caret fix) | `cmp / screen-header-phone`, `filters`, `month`, `row-ride-1…5`, `divider-1…4` `leftright`; `menu` `right`; `tmpl-caret` `right` (since reparented into `chip-hit`); `tab-bar` `leftright` + `bottom` |
| `row-ride-1…5` (358 × 72) | `when`, `duration`, `workout` stay `left`; `sync-dot` `right` (108 px right inset); `sync-state` `right` (14 px right inset, 88 × 16 box kept); `chevron` `right` (0 inset, flush to the row edge) |
| `tab-bar` (358 × 56) | `bar-rule` `leftright`; `tab-home`, `tab-workouts`, `tab-ride`, `tab-history` **`scale`** |
| each tab (89.5 × 56) | `icon` **`center`** (20 × 20 box kept); `label` `leftright` (right inset 17.9 kept); `tab-history/icon` `ring`, `hand-h`, `hand-v` stay `left` (inside the fixed 20 × 20 icon box) |
| `filters` (flex row on the frame child) | `cmp / segmented` `layoutChild` `fill` / `fix`, **`maxWidth 176`**; `chip-hit` `fix` / `fix`, constraint `right`; `chip-hit`'s `cmp / interval-chip` (140 × 40, `bg` `fix/fix`, `label` `fill/fill` already) unchanged — the chip holds 140 at every width |
| `cmp / segmented` (flex row) | options `opt-erg`/`opt-sim` already `fill/fill`; both option `Text` children `leftright` (so the centred label follows the 53-wide option at 320) |
| `cmp / screen-header-phone` (flex row) | instance `leftright`; `title-block` already `fill`/`fix`, `title`/`subtitle` already `leftright/top`, `action-slot` `fix` — no child write; `title-block` is 290 → 220 → 380 by itself |

**Why the `filters` row is a flex row and not constraints.** At 390 the row is `segmented` 176 +
42 gap + `chip-hit` 140 = 358; at 320 the column is **288**, so the two controls need 316 and
cannot both keep their width. Pure constraints leave only two outcomes, both rejected:

- `segmented` `left` + `chip-hit` `right` → the chip's 140 px box lands at `164–304` over the
  `All` segment (`104–192` in the frame): **28 px of chip over the segmented control** (the `All`
  ink at `140.85–155.15` survives, the pill outline and the segment background do not).
- `segmented` `leftright` with the 42 px gap baked in (right inset 182) → 106 wide at 320, but
  **266 wide at 480** (two 133-wide halves). Stretching a control above its drawn width is the
  move `cmp / bottom-bar-2` already rejected.

The flex row does what `cmp / bottom-bar-2` does — the elastic control **absorbs the below-390
deficit and holds its drawn width above it**: `fill` + `maxWidth 176` gives 176 at 390 and 480
and 106 at 320 (`53` per option, `30 days` ink 42.14 → 5.43 px slack each side), the drawn 42 px
gap is the row's `columnGap` and `space-between` puts the free width at 480 into the gap
(42 → 132) so the chip stays on the 16 px right inset. 390 delta is exact (below). The chip side
needs no `fill`: its anatomy is 8 + 96 label box + 8 + 20 caret + 8 = 140, fixed.

**Why the tab contents keep a constant offset.** The four tab boards divide the column exactly
(358 / 4 = 89.5, 288 / 4 = 72, 448 / 4 = 112), so `scale` gives equal cells at every width
without a layout mode. Inside a tab the drawn content is **not centred**: icon box and label box
are centred on tab-local x 35.8 in an 89.5-wide tab (tab centre 44.75), i.e. **8.95 px left of the
tab centre** — a pre-existing defect of the hand-built `tab-bar` (see the finding below).
`icon` `center` + `label` `leftright` keeps that offset **constant** (tab centre − 8.95 at 320 and
480) instead of scaling it, and the label box never overhangs the tab (`54.1` in a 72-wide tab,
`94.1` in a 112-wide tab; `Workouts` ink 43.94 fits with 5.08 px slack at 320). **Superseded
2026-12-15:** the tab boxes were re-centred (icon tab-local x **34.75**, label tab-local x **8.95**)
so the same constraints now hold the content on the tab centre — **0.00** at 320 / 390 / 480 (see
the visible-defect fix below).

**390 read-back.** Baseline snapshot of all 84 nodes (box + `textBounds` ink) taken before the
write, diffed in a later call after it: **0 geometry diffs, 0 ink diffs**, 0 other diffs. Frame
stays `390 × 844` at `0, 25776`, `flex = null`; `filters` reads `row`, `columnGap 42`,
`space-between`, children `segmented` `0, 0` **176** × 40 (`fill`, `maxWidth 176`) and `chip-hit`
`218, 0` 140 × 40 (`fix`).

**Off-canvas clones — `320 × 844`, `480 × 844` and `320 × 927`, measured in calls separate from
the write and from clone creation, then deleted** (`TMP-13H-320` at `6000, 25776`, `TMP-13H-480`
at `6600, 25776`, `TMP-13H-927` at `7200, 25776`; a `TMP-13H-390` clone was measured too so the
clone triple could be compared with itself):

| block | 390 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame | 390 × 844 | 320 × 844 | 480 × 844 |
| 12 column children (header, filters, month, 5 rows, 4 dividers) | `16, y` **358** | `16, y` **288** | `16, y` **448** |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288** × 48 | `16, 16` **448** × 48 |
| `title-block` (header-local) | `16, 9` 290 × 30 | `16, 9` **220** × 30 | `16, 9` **380** × 30 |
| `title` ink (frame x × y) | 32–107.22 × 24.07–56.13 | unchanged | unchanged |
| `action-slot` (header-local → frame) | 314 → 330–374 | **244** → 260–304 | **404** → 420–464 |
| `menu` (frame) | `330, 18` 44 × 44 | `260, 18` 44 × 44 | `420, 18` 44 × 44 |
| `filters` | `16, 72` 358 × 40 | `16, 72` **288** × 40 | `16, 72` **448** × 40 |
| `cmp / segmented` (filters-local → frame, w; options) | 0 → 16–192, 176; 88 / 88 | 0 → **16–122**, **106**; **53 / 53** | 0 → 16–192, **176**; 88 / 88 |
| `seg` inks (frame x) | `30 days` 38.93–81.07 · `All` 140.85–155.15 | **21.43–63.57 · 87.85–102.15** | **38.43–80.57 · 140.85–155.15** |
| `chip-hit` (filters-local → frame, w) | 218 → 234–374, 140 | **148** → **164–304**, 140 | **308** → **324–464**, 140 |
| chip `label` ink (frame x) | 259.58–348.42 | **189.58–278.42** | **349.58–438.42** |
| `tmpl-caret` box / ink (frame x) | 346–366 / 361.19–366.03 | **276–296** / **291.19–296.03** | **436–456** / **451.19–456.03** |
| gap segmented → chip | 42 | 42 | **132** |
| `month` ink | 16–91.34 | unchanged | unchanged |
| row `sync-dot` (row-local → frame) | 242 → 258–266 | **172** → **188–196** | **332** → **348–356** |
| row `sync-state` box (row-local → frame) | 256 → 272–360, ink 272–322 max | **186** → **202–290**, ink **202–252** max | **346** → **362–450**, ink **362–412** max |
| row `chevron` box / ink (row-local → frame) | 340 → 356–374 / 356–360.34 | **270** → **286–304** / **286–290.34** | **430** → **446–464** / **446–450.34** |
| row left cluster (`when`, `duration`, `workout`; max ink right, frame) | 30 + 66.96 / 98.33 / 81.79 | unchanged (never meets `sync-dot`: 128.33 vs 188) | unchanged |
| `tab-bar` | `16, 772` 358 × 56 | `16, 772` **288** × 56 | `16, 772` **448** × 56 |
| `bar-rule` (frame x) | 16–374, y 772 | **16–304** | **16–464** |
| 4 tabs (frame x, w) | 16–105.5 / 105.5–195 / 195–284.5 / 284.5–374, 89.5 | **16–88 / 88–160 / 160–232 / 232–304**, **72** | **16–128 / 128–240 / 240–352 / 352–464**, **112** |
| tab `icon` box (tab-local → frame) | 34.75 → 50.75–70.75 | **26** → **42–62** | **46** → **62–82** |
| tab `label` box (tab-local, w) | 8.95, **71.6** | 8.95, **54.1** | 8.95, **94.1** |
| tab label inks (frame x, Home / Workouts / Ride / History) | 46.6–74.3 · 127.98–171.92 · 229.13–249.77 · 312.35–345.55 | **38.1–65.8 · 101.98–145.92 · 185.63–206.27 · 251.35–284.55** | **58.1–85.8 · 161.98–205.92 · 285.63–306.27 · 391.35–424.55** |
| content centre − tab centre | 0.00 | **0.00** | **0.00** |

*Updated 2026-12-15 after the visible-defect fix below: the tab rows and the row-chevron clone inks
in this table are post-fix values. Before the fix the icon box was `25.8 → 41.8–61.8` (`17.05` /
`37.05` on the clones), the label box started at `0`, the label inks and the content centre sat
8.95 px left, and the chevron clone inks were mis-stated by +16. Box centres are exactly the tab
centre; the label ink centre sits 0.05 (clones) / 0.30 (390) px left of it — glyph metric.*

All inks defined in the table are inside their own boxes and inside the frame at the three widths
(the only overhangs are the metric overshoots listed under *Findings*). Row boxes at the three
widths: `16, 144 / 224 / 304 / 384 / 464` — unchanged at every width; dividers at `220 / 300 /
380 / 460`.

**Height proof (clone `320 × 927`, measured, deleted):** `tab-bar` moves to **`16, 855`
288 × 56** — 855 + 56 = 911 against floor 927 → **bottom inset 16**, `bar-rule` 288 and the four
72-wide tabs follow (label inks at y 884.28, glyph ink 860.12); header `16, 16`, filters `16, 72`,
month `16, 120`, rows `16, 144 / 224 / 304 / 384 / 464`, `menu` `260, 18`, `tmpl-caret`
`276, 72` all keep their y. The bottom anchor works and no direct child carries a stale top
offset.

**Audit.** Per clone: 80 visible nodes, **25 painted shapes** (non-text), **39 text layers**
(`subtitle` hidden), at all widths. The self-consistent comparison is the clone triple (clone-390
vs clone-320 vs clone-480), because the clone rasterises the `⌂` tab glyph shorter than the
source (25.36 vs 34.84 ink height):

| measure | clone 390 | clone 320 | clone 480 |
|---|---|---|---|
| ink-vs-ink overlaps | 3 (tab icon glyph ink over its own label ink, 1.2 / 2.96 / 2.96 px — glyph metric, pre-existing) | identical 3 | identical 3 |
| painted-vs-painted overlaps | 3 (`tab-history/icon` ring × hand-h, ring × hand-v, hand-h × hand-v) | identical 3 | identical 3 |
| text ink over a painted shape | 5 (`action-icon` × 3 menu dots, chip `label` × chip `bg`, `tmpl-caret` × chip `bg`) | identical 5 | identical 5 |
| ink / painted shape outside the frame | 0 / 0 | **0 / 0** | **0 / 0** |
| text ink outside its own box | 35 (metric overshoot −0.22 … −4.64 px on glyph/eyebrow-type texts, all pre-existing) | 35, same paths | 35, same paths |

The source frame at 390 reads 6 ink-over-painted (the sixth is `tab-bar/tab-home/icon/glyph` ink
top 772.38 over `bar-rule` at y 772–773, 0.62 px — the taller source glyph raster the clone does
not reproduce). No overlap pair is added or lost by the resize, and no ink leaves the frame.

**Findings (state after the 2026-12-15 visible-defect fix, card `t_3c67eafc` — see the subsection
below for the measurements):**

- **`menu` was drawn on top of the header's `action-slot` — fixed.** Both were visible at 390:
  `action-icon` `⚙` ink `340.79–363.21 × 29.65–50.75`, `menu` dots `343.5–360.5 × 38.5–41.5` — the
  three dots sat on the gear (3 ink-over-painted pairs, identical at 320 and 480 because both are
  anchored to the 16 px right inset). Following the recorded precedent (coverage-matrix §C: the `⚙`
  slot hidden, the `...` menu in the action zone), `action-icon.visible = false` on all nine frames
  that carry a direct `menu`; the menu box stays 44 × 44 at `330, 18`.
- **Tab contents sat 8.95 px left of their tab centre — fixed** at 390 (and at 320/480). The same
  hand-built `tab-bar` (`bar-rule` + 4 × 89.5-wide tabs) is on five frames — `13 History`,
  `01 Home`, `DSN-06 · Ride actions — phone`, `DSN-06 · No rides match — phone`, `DSN-06 · Rides
  filtered — phone` — 20 tabs: icon box `25.8 → 34.75`, label box `0 → 8.95` (w 71.6 kept, 8.95 insets
  both sides), content centre = tab centre (44.75) on all 20.
- **`tmpl-caret` sat at frame level over the chip's right padding — fixed.** Reparented into
  `chip-hit` at parent `(112, 0)`, `verticalAlign = center`, constraint `right`; box
  `346–366 × 25848–25888`, ink `361.19–366.03 × 25857.16–25879.24` (ink centre 25868.2 vs chip
  centre 25868, +0.2 — the `va = center` font-block quirk), right inset 8. `13 History` direct
  children 15 → 14.
- **`chevron` ink runs 2.34 px past the row box — cancelled (doc error, no shape edit).** Row
  `16–374`; chevron box `356–374`, ink `356–360.34 × 25949.04–25969.76` = **13.66 px inside** the
  row. The earlier bullet mixed the frame-absolute ink (`360.34`) with the row-local box right
  (`358`) and stated the clone inks +16 too high: they read **286–290.34** (320) and **446–450.34**
  (480). The only overhang is the glyph metric (20.72 ink in a 20-high box, 0.96 above top), same
  class as the 35 pre-existing text-ink overshoots.
- **`cmp / segmented/opt-sim` carries `constraintsHorizontal = null`** while `opt-erg` reads
  `left` — pre-existing asymmetry; both are flex `fill` children so the value is unused.
- **`13 History` `filters` at 320 — both controls fit.** `filters` 288 = segmented 106 (53 / 53,
  `30 days` ink `21.43–63.57`, 5.43 px slack each side) + gap 42 + chip 140 (`164–304`); no control
  deleted. Copy options if more room is wanted are listed in the fix subsection below. The same row
  on the three `DSN-06` phone frames is `176 + 124 = 300` in 288 and still constraint-less; those
  frames need the same flex rule when they are converted.

**Cleanup.** Clones `TMP-13H-TEST`, `TMP-13H-390`, `TMP-13H-320`, `TMP-13H-480`, `TMP-13H-927`
removed; page back to **170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0
dangling**; no export files written to `docs/penpot/exports`.

### `13 History` — visible-defect fixes: menu overlap, tab centring, caret, chevron, filters at 320 — 2026-12-15

Card `t_3c67eafc`. File `V01.1`, page `Page 1`; root `13 History` at `0, 25776`, **390 × 844**,
`frame.flex` **still `null`**. Page **170 roots**, **0 `TMP-`**, **625 interactions** (506
navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited.
Every write was read back in a later call, and items 2–5 were re-measured on fresh
`TMP-13H-320` / `TMP-13H-480` clones created after the fixes and then removed.

**1 · `menu` over the header `action-slot` — fixed on the family (9 frames).** Before: `menu`
44 × 44 at frame `330, 18` (dots `343.5–360.5 × 38.5–41.5`), header `action-slot` 44 × 44 at the
same box with `action-icon` (`⚙`) `visible = true`, ink `340.79–363.21 × 29.65–50.75` → 3
text-ink-over-painted pairs (`action-icon` × `menu/dot-1…3`). After: `action-icon.visible = false`
on all nine frames that carry a direct `menu` — `13 History`, `05 Summary`, `DSN-11 · Export /
Export failed / Exported / Exporting — phone`, `DSN-06 · Ride actions / No rides match / Rides
filtered — phone`. `menu` box unchanged (`330, 18`, 44 × 44) and its 1 interaction each kept;
read-back: **0 of 9** gear icons visible, the three `action-icon × dot` pairs **3 → 0**, no pair
added. Recorded precedent: coverage-matrix §C (the `⚙` slot is hidden, the `...` menu sits in the
action zone). The other phone-header instances are untouched (`01 Home` keeps its visible ⚙,
`12 Sync` its ⟳).

**2 · tab contents centred — fixed on the family (5 frames, 20 tabs).** Before: every tab is
89.5 wide at frame x `16 / 105.5 / 195 / 284.5`, icon box tab-local **25.8** (20 × 20), label box
tab-local **0** (71.6 wide) → content centre local 35.8 vs tab centre 44.75 = **−8.95**. After:
icon box tab-local **34.75** (`50.75–70.75` frame on `tab-home`), label box **8.95**
(`24.95–96.55`, 71.6 wide, 8.95 insets both sides) on all 20 tabs of `13 History`, `01 Home`,
`DSN-06 · Ride actions / No rides match / Rides filtered — phone`. 390 read-back: icon centre =
label-box centre = tab centre **44.75** (Δ 0.00 on all 20; label ink centre sits 0.30 px left of
the box centre — glyph metric). Clones of 13 History: 320 tab 72 → icon local 26 / centre 36,
label 8.95 / w 54.1 / centre 36 = tab centre; 480 tab 112 → icon local 46 / centre 56, label 8.95 /
w 94.1 / centre 56 = tab centre; label inks stay inside the tab at both widths (Workouts ink 43.94
in a 54.1 box → 5.08 px slack). Constraints untouched on the four not-yet-converted frames (still
`left`); 13 History's `scale` / `center` / `leftright` constraints now hold the centring at every
width.

**3 · `tmpl-caret` moved into the chip — fixed.** Before: frame-level text at frame `346, 25848`,
20 × 40, `align right`, `verticalAlign null`, constraint `right`; ink `361.19–366.03 ×
25845.16–25867.24` (ink centre y 25856.2 vs chip centre 25868 = **−11.8**; 2.84 px above the chip
top 25848). After: `chip-hit.appendChild(caret)`, parent-relative **`(112, 0)`**,
`verticalAlign = center`, constraint `right`; box and x unchanged (`346–366 × 25848–25888`), ink
`361.19–366.03 × 25857.16–25879.24`, ink centre 25868.2 vs chip centre 25868 (**+0.2**, same as
`L12 History`'s twin), right inset **8**; chip box 140 × 40 unchanged. `13 History` direct children
**15 → 14**. Clones: 320 caret box `276–296` ink `291.19–296.03` (centre 92.2 vs chip centre 92),
480 box `436–456` ink `451.19–456.03`; the caret follows `chip-hit` (the chip is a `fix` child of
the flex `filters` row).

**4 · row `chevron` — cancelled, no shape edit.** Row is `16–374` (row-local `0–358`); chevron box
is frame `356–374` (row-local `340–358`), ink `356–360.34 × 25949.04–25969.76` = row-local
`340–344.34`, **13.66 px inside the row** and 13.96 px inside the box's right edge; rows
`row-ride-2…5` read the same at y `26029.04 / 26109.04 / 26189.04 / 26269.04`. Re-measured before
and after the fix: unchanged; clones 320 box `286–304` ink `286–290.34` (13.66 inside), 480 box
`446–464` ink `446–450.34` (13.66 inside). The old "2.34 px past the row box" compared the
frame-absolute ink right (360.34) with the row-local box right (358); the earlier clone inks were
16 px too high. The only overhang is the glyph metric (20.72 ink in a 20-high box, 0.96 above the top, 0.24
inside the bottom), the same class as the 35 pre-existing text-ink overshoots — not a row overflow.

**5 · `filters` at 320 — both controls fit; copy options reported, nothing changed.** Fresh clone
`TMP-13H-320`: `filters` 288 at `16–304`; `cmp / segmented` **106** at `16–122` (`opt-erg` /
`opt-sim` 53 + 53), `30 days` ink `21.43–63.57` (**5.43 px slack each side**), `All` ink
`87.85–102.15`; gap **42**; `chip-hit` / `cmp / interval-chip` **140** at `164–304`, label ink
`189.58–278.42`, caret ink `291.19–296.03`; 106 + 42 + 140 = 288. The flex row already makes the
segmented absorb the deficit (`fill` + `maxWidth 176`: 176 at 390 / 480, 106 at 320), so no control
yielded and none was deleted. If more width is wanted it is a copy decision, not a layout one —
options, no edit made: (a) keep 53 / 53 per option at 320; (b) shorten the segment copy (`30 d` /
`All`), freeing ~10 px; (c) wrap the row onto two lines (segmented above chip), costing 40 px of
vertical space; (d) icon-only segmented, dropping the copy (not recommended — loses the range
word). 480 read-back: segmented 176 (88 / 88), gap 132, chip `324–464`, caret box `436–456`.

**Read-back and overlap audit.** All inks stay inside their own containers and the frame at 390,
320 and 480 (0 ink or painted shape outside the frame). Geometric overlap pairs (`inkVsInk` /
`paintedVsPainted` / `text ink over a painted shape`) on the 10 frames touched by items 1–2, before
vs after: `13 History` **3 / 35 / 74 → 3 / 35 / 69** — **0 new**; removed are `action-icon` × the
three menu dots, `action-icon` × frame, `tab-home/icon/glyph` × `bar-rule` (glyph raster now the
25.36 ink height the clones always showed), and the two old `/13 History/tmpl-caret` pairs, which
reappear as the same two geometric pairs under `/13 History/filters/chip-hit/tmpl-caret`. Every
other touched frame: **0 new**. One exception is geometric only: `DSN-06 · Ride actions — phone`
shows one extra ink pair `tab-ride/icon/glyph` × `sheet/…/value` — that frame paints a full-frame `scrim`
(index 14) and an opaque `sheet` (index 15, `0–390 × 28204–28356`) over the `tab-bar` (index 13),
so the tab bar is occluded and the pair is not visible. 13 History visible-walk layers 81 → 80 (the
hidden `action-icon`), visible text layers 39 → 38, painted shapes 26 unchanged. **0 new visible
overlaps · 625 interactions · 170 roots · no export.**

**Cleanup.** `TMP-13H-320` and `TMP-13H-480` removed; page back to **170 roots**, **0 `TMP-`**.

### `L01 Workouts` — frame-level constraints, 1280 and 1024 measured — 2026-12-15

Card `t_61b74ed4`. File `V01.1`, page `Page 1`; root `L01 Workouts` at `438, 36`, **1440 × 900**,
`frame.flex` **still `null`** (all 19 direct children constraint- or flex-driven). 312 nodes incl.
frame (303 visible, 9 hidden): 38 text layers, 247 painted leaves, **3 component-instance roots**
(`cmp / screen-header`, `cmp / nav-rail`, `focus-ring · nav-item-2`). Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no
master edited.

**Mechanism.** The frame stays layout-less; **40 constraint property writes on 40 nodes** (property
writes only — no resize, no layout mode, no `layoutChild` change, no master edit). The body is
hand-built absolute rows and section headings on the `264 = 240 rail + 24` column, so **constraints**
are the mechanism that leaves every drawn 1440 box untouched: 16 direct children `leftright`
(`cmp / screen-header`, the five headings, the five rules, the five rows), `action-new` `right`,
`cmp / nav-rail` `topbottom`; inside each of the five rows `name`/`desc`/`meta` `leftright` and
`preview` `right`; plus two instance-level fixes inside the shell instances
(`cmp / screen-header/bottom-rule` `leftright`, `cmp / nav-rail/nav-edge` `topbottom` — see *Shell
masters* below). `focus-ring · nav-item-2` (`9, 69` · 222 × 46, over the fixed-width rail) keeps
`left/top`.

**Why not a flex column like the nine fluid phone frames.** Those nine were built as flow columns;
`L01 Workouts` is a set of absolutely placed sections (10 headings/rules and 5 hand-built rows at
y `104/116/132 … 712/724/740`) whose drawn geometry is the spec (delta 0 demanded). A frame flex
column would re-flow all 19 children and need a gap/spacer mechanism per section, whereas the
constraints answer only the resize and leave 1440 untouched. The one elastic element is the row text
box, which absorbs the column width while the hand-built preview is right-anchored — the same split
as `cluster-row-wide` (`controls` grows, `fence`/`state` right).

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: 1152 at 1440, 992 at 1280, 736 at 1024.
In a row the text box is `leftright` with the `24 gap + 420 preview + 24 right inset = 468` right
inset baked in (660 → 500 → 244), and `preview` keeps its drawn 420 × 68 (`right`, right inset 24:
row-local x 708 → 548 → 292). The gap text → preview is **24 at every width** (`708 − 684`,
`548 − 524`, `292 − 268`). The preview's 16–102 rectangles (8–51 segments plus `seg-top-*`, sum of
widths 840 = body + 1.5 px cap pair) are all `left` and stay untouched inside the fixed 420 × 68
box — nothing was stretched or scaled.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` (header-local) | `280, 6` 1080 × 52 | `280, 6` **920** × 52 | `280, 6` **664** × 52 |
| `title` / `subtitle` box w | 1080 / 1080 | **920 / 920** | **664 / 664** |
| `title` ink (frame x) | `280–378.79` | unchanged | unchanged |
| `subtitle` ink (frame x) | `280–415.66` | unchanged | unchanged |
| `back` (hidden, header-local) | `264, 10` 44 × 44 | unchanged | unchanged |
| `menu-slot` (header-local → frame) | `1376` → 1376–1416 | **1216** → 1216–1256 | **960** → 960–1000 |
| `cmp / nav-rail` | `0, 0` 240 × 900 | 240 × 900 unchanged | 240 × 900 unchanged |
| five headings + five rules (frame) | `264, y` 1152 | `264, y` **992** | `264, y` **736** |
| heading / rule y | 104/116 · 256/268 · 408/420 · 560/572 · 712/724 | unchanged | unchanged |
| five rows | `264, y` 1152 × 108 | `264, y` **992** × 108 | `264, y` **736** × 108 |
| row y | 132 / 284 / 436 / 588 / 740 | unchanged | unchanged |
| row `name` / `desc` / `meta` box | `24, y` 660 | `24, y` **500** | `24, y` **244** |
| row text ink left / max right | 24 / name 161.88 · desc **244.28** · meta 97.71 | 24 / same | 24 / same (**23.72** slack in the 244 box) |
| row `preview` (row-local) | `708, 20` 420 × 68 | `548, 20` 420 × 68 | `292, 20` 420 × 68 |
| preview right inset in row | 24 (ends 1128) | 24 (ends 968) | 24 (ends 712) |
| `action-new` (hidden) | `1200, 12` 160 × 40 | **1040**, 12 | **784**, 12 |
| `focus-ring · nav-item-2` | `9, 69` 222 × 46 | unchanged | unchanged |

`action-new` keeps a 16 px gap before `menu-slot` at every width (1200→1216, 944→960) and the same
80 px right inset; both are also 16 gap from the header's 24 px inset (1376 / 1216 / 960 slot x).
Row text max ink widths: name 137.88, desc 220.28 (`Sweet Spot 3 × 20`), meta 79.86 — all on one line
(ink heights 24.04 / 16.84 / 16.02, identical at all three widths). `desc` ink at 1024: x 24 …
244.28 in a 244-wide box starting at 24 (box right 268).

**1440 read-back.** Baseline snapshot of all 312 nodes (box + `textBounds` ink) taken before the
write, diffed in later calls after the write and again after the clones were deleted: **0 geometry
diffs, 0 ink diffs**, 40 constraint changes (the only diffs). Frame stays `1440 × 900` at `438, 36`,
`flex = null`, 19 direct children.

**Nodes that follow — 42 inside the frame** (path-compared against a fresh 1024 clone, 312 nodes,
same traversal): `cmp / screen-header` (w), its `bottom-rule` (w), `title-block` (w), `title` and
`subtitle` (w), `menu-slot` (x) = 6; 5 headings + 5 rules (w) = 10; 5 rows (w) = 5; per row
`name`/`desc`/`meta` (w) + `preview` (x) = 20; `action-new` (x) = 1. Everything else (rail, focus
ring, preview internals, row y positions, header y's) keeps its drawn box.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after the
write, measured in a call separate from creation and from the write, then deleted** (`TMP-L01-1280`
at `6000, 36`, `TMP-L01-1024` at `7600, 36`, `TMP-L01-1200H` at `9000, 36`; the first pair was
re-created once after the two shell-instance fixes so all clone numbers above are from the final
state):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 312 | 312 | 312 | 312 |
| box outside frame / outside parent | 0 / 0 | **0 / 0** | **0 / 0** | **0 / 0** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| `cmp / nav-rail` instance | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |
| `nav-edge` | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 | **1 × 1200** |
| rail `spacer` | `12, 256` 216 × 468 | 216 × 468 | 216 × 468 | **216 × 768** |
| `rail-foot` | `12, 724` 216 × 122 | `12, 724` | `12, 724` | **`12, 1024`** (bottom 1146 = 1200 − 54) |

**Height proof.** At 1440 × 1200 the rail instance is `topbottom` and its own flex column absorbs the
height: box 240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot` y 724 → 1024 (bottom
inset 54); the header stays 64 high, the content column keeps x 264 / 1152 wide and the drawn y's
(104 … 848), `focus-ring · nav-item-2` stays at 9, 69 because the rail items are top-anchored.

**Shell masters — record-vs-canvas discrepancy and two instance fixes.** §8 records
`cmp / screen-header` as constraint-driven (`title`/`subtitle` leftright, `back` left, `menu-slot`
right, `bottom-rule` leftright) and `cmp / nav-rail` as `nav-edge` right+scale with bottom-anchored
footer. On the page today both masters are **flex-built**, not constraint-driven:

- `cmp / screen-header` is a **flex row** (`dir row`, `alignItems center`, padding left 264 / right 24;
  `bottom-rule` `layoutChild.absolute = true`, `back` fix, `title-block` **fill** + `leftMargin 16`
  — itself a flex column with `title`/`subtitle` fill — and `menu-slot` fix + `leftMargin 16`).
  The instance resizes correctly (title-block 1080 → 920 → 664, menu-slot at the 24 right inset) —
  **except `bottom-rule`**: it stayed 1440 × 1 after resizing the header to 1280 / 1024 and was
  clipped by the header's `clipContent` at both widths. In the **master and all instances** it
  carries `constraintsHorizontal = left` (absolute fix), so the header's own flex layout never
  resizes it. The L01 instance now sets it `leftright` (1 of the 40 writes) and it reads
  1280 × 1 / 1024 × 1 in the clones.
- `cmp / nav-rail` is a **flex column** (padding 24 / 12 / 54 / 12; 5 items fill, `spacer` fill/fill,
  `rail-foot` fix; `nav-edge` `layoutChild.absolute = true`). Resizing the rail to 240 × 1200 grew
  the spacer and moved the footer (468 → 768, 724 → 1024) — **except `nav-edge`**, which stayed
  1 × 900 and left the bottom 300 px of the rail without its hairline; it too carries `left/top` in
  the master and instances. The L01 instance sets `constraintsVertical = topbottom` (the other
  shell write) and reads 1 × 1200.
- §8's `title`/`subtitle` row also predates the header restructure: the master now wraps both in
  `title-block` (`324, 6` 1036 × 52 at the master, `280, 6` 1080 × 52 on L01 where hidden `back` is
  out of the row — 28 px overlap with `back`'s 264–308 box, unchanged from 1440), and `title`/
  `subtitle` have no constraints of their own (`null/null`, flex `fill` children). The record needs
  reconciling with the header work (`fixes-2026-12-14-header-sizes.md`).

**Not fixed here — the master family fix is the operator's.** `cmp / screen-header/bottom-rule` and
`cmp / nav-rail/nav-edge` still carry `left`/`top` on the masters and their 41 / 39 other copies, so
the other eleven laptop frames will clip the header rule and strand the rail edge on resize until
the shell family gets the same two writes (or the masters are fixed and the copies re-passed). That
was deliberately not done on this card: a master edit reaches every laptop screen and belongs in
its own shell card.

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes are frozen):**

- **Row copy floor.** The widest desc (`Sweet Spot 3 × 20`, ink 220.28) leaves **23.72 px** slack at
  1024 (244 box). Zero-gap row width = `24 + 220.28 + 24 gap + 420 preview + 24` = **712.28**, i.e.
  frame width **1000.28** (`264 + 712.28 + 24`); below that the desc wraps in a fixed 18-high box
  inside the fixed 108-high row. 1024 is the narrowest tested and stays on one line; no wrap rule
  (R3) is stored.
- **`name` ink is 24.04 high in a 24-high box** (glyph metric overshoot, pre-existing, identical at
  1440 / 1280 / 1024), and its ink top starts at 11.18 (0.82 above the box y 12).
- **The preview furniture is fixed 420 × 68** — right-anchored, not scaled; bars encode time inside
  it and a preview that must shrink with the column needs the plot-box treatment of §5/§8 (its own
  card), not a constraint on the row.
- **`focus-ring · nav-item-2` is a frame-level 222 × 46 instance** over the fixed-width rail; it
  holds at every width because the rail keeps 240, and is left `left/top` (not part of the column).

**Cleanup.** Clones `TMP-L01-1280`, `TMP-L01-1024`, `TMP-L01-1200H` (and the temporary
`TMP-L01-COUNT` used for the moved-node count) removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; no export files written to
`docs/penpot/exports`.

### `L02 Ready to ride` — frame-level constraints, 1280 and 1024 measured — 2026-12-15

Card `t_109af88e`. File `V01.1`, page `Page 1`; root `L02 Ready to ride` at `438, 3876`, **1440 × 900**,
`frame.flex` **still `null`** (all 7 direct children constraint- or flex-driven). 129 nodes incl.
frame (128 descendants, 61 text layers, 6 hidden), **10 component-instance roots**
(`cmp / screen-header`, `cmp / nav-rail`, 3 × `cmp / stepper`, `cmp / section-label`,
`cmp / segmented`, `action-back`, `action-go`, `focus-ring · action-go`). Page **170 roots**,
**625 interactions**, **0 dangling**; no export; no master edited.

**Mechanism.** The frame stays layout-less; **26 constraint property writes on 26 nodes plus one
layout sizing write** (`duration-derived.layoutChild.horizontalSizing = fill`; it was the only `fix`
child of the flex `setup-column`). The body is two hand-built absolute columns — `setup-column`
640 at 264, `devices` 488 at 928 — whose drawn 1440 geometry is the spec, and a frame flex column
would stack them and reflow the 7 direct children. Constraints leave every 1440 box untouched:

- **direct (6)** — `cmp / screen-header` `leftright`; `cmp / nav-rail` `topbottom`; `setup-column`
  `leftright` (right inset **536** = 24 gap + 488 devices + 24); `devices`, `action-go`,
  `focus-ring · action-go` `right` (right insets 24 / 24 / 21); `action-back` keeps `left`.
- **shell instances (2)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`.
- **setup body (18 + 1)** — per each of the three `cmp / stepper` instances `label` and `bounds`
  `leftright`, `value-slot` `center`, `btn-plus` and `glyph-plus` `right` (`btn-minus` /
  `glyph-minus` stay `left`) = 15; `duration-derived` `label` `leftright`, `value` and `unit`
  `center` = 3; plus its `horizontalSizing = fill`.
- **untouched** — `devices` keeps its fixed 488 × 321 table and moves as a whole; header `back`
  left; rail items left/top; `focus-ring`'s `ring` and all value-slot internals.

**Columns.** Rail 240 fixed; gap 24; `devices` fixed 488 right-anchored at 24 inset;
`setup-column` absorbs the whole delta: **640 → 480 → 224** at 1440 / 1280 / 1024. At 1024 its
controls hold at − 0…44, value-slot 69…155, + 180…224 (gaps 25 / 25); widest ink in the column is
`PLANNED DURATION` 95.57, labels max 78.61, bounds max 66.03. Control floor
`44 + 86 + 44 = 174` at zero gaps → frame floor **974** = `264 + 174 + 24 + 488 + 24`; 1024 leaves
50 px slack and is the narrowest tested. `segmented` options go 320 → 240 → 112 each (Text ink
22.94 / 20.42 centred).

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` (header-local) | `324, 6` 1092 × 52 | `324, 6` **932** × 52 | `324, 6` **676** × 52 |
| `title` / `subtitle` box w | 1092 / 1092 | **932 / 932** | **676 / 676** |
| `title` ink / `subtitle` ink (frame x) | `324–460.30` / `324–438.47` | unchanged | unchanged |
| `back` (header-local) | `264, 10` 44 × 44 | unchanged | unchanged |
| `menu-slot` (hidden, header-local) | `1376, 12` 40 × 40 | **1376** (not moved — see below) | **1376** |
| `cmp / nav-rail` | `0, 0` 240 × 900 | 240 × 900 unchanged | 240 × 900 unchanged |
| `setup-column` | `264, 104` 640 × 452 | `264, 104` **480** × 452 | `264, 104` **224** × 452 |
| 3 × `cmp / stepper` | 640 × 96 | **480** × 96 | **224** × 96 |
| stepper `label` / `bounds` box w | 640 / 640 | **480 / 480** | **224 / 224** |
| stepper `btn-minus` / `glyph-minus` | `0, 20` 44 × 44 | unchanged | unchanged |
| stepper `value-slot` | `277, 20` 86 × 44 | `197, 20` 86 × 44 | `69, 20` 86 × 44 |
| stepper `btn-plus` / `glyph-plus` | `596, 20` 44 × 44 | `436, 20` 44 × 44 | `180, 20` 44 × 44 |
| `cmp / section-label` + `label` | 640 × 20 | **480** × 20 | **224** × 20 |
| `cmp / segmented` | 640 × 44 | **480** × 44 | **224** × 44 |
| `opt-erg` / `opt-sim` | 320 / 320 | 240 / 240 | 112 / 112 |
| `duration-derived` | `0, 388` 640 × 60 | **480** × 60 | **224** × 60 |
| dd `label` / `value` / `unit` | 640 / `277` 54 / `335` 28 | 480 / `197` 54 / `255` 28 | 224 / `69` 54 / `127` 28 |
| `devices` | `928, 104` 488 × 321 | `768, 104` 488 × 321 | `512, 104` 488 × 321 |
| `devices` internals (`head-status` etc.) | `372…488` columns | unchanged (parent-local) | unchanged (parent-local) |
| `action-back` | `264, 820` 120 × 40 | unchanged | unchanged |
| `action-go` | `1216, 820` 200 × 40 | `1056, 820` 200 × 40 | `800, 820` 200 × 40 |
| `focus-ring · action-go` | `1213, 817` 206 × 46 | `1053, 817` 206 × 46 | `797, 817` 206 × 46 |

Gaps and insets hold at every width: setup → devices **24** (`744→768`, `488→512`), devices right
inset **24** (`1256`, `1000`), `action-go` right inset **24**, focus ring wraps it by 3 px each side
(right inset 21), `title-block` ends 24 before the right edge.

**1440 read-back.** Baseline snapshot of all 129 nodes (box + `textBounds` ink) taken before the
write, diffed in later calls after the write and again after the clones were deleted: **0 geometry
diffs, 0 ink diffs**, 26 constraint changes + the one layout sizing as the only diffs. Frame stays
`1440 × 900` at `438, 3876`, `flex = null`, 7 direct children.

**Nodes that follow — 38 inside the frame** (same set at 1280 and 1024, path-compared at ±0.02 px
against fresh resized clones; 129 nodes incl. frame): header 5 (header w, `bottom-rule` w,
`title-block` w, `title` w, `subtitle` w); `setup-column` w = 1; 3 steppers × 6 (instance w, `label`
w, `value-slot` x, `btn-plus` x, `glyph-plus` x, `bounds` w) = 18; `section-label` + `label` = 2;
`segmented` + `opt-erg` + its `Text` + `opt-sim` + its `Text` = 5; `duration-derived` + `label` +
`value` + `unit` = 4; `devices` x = 1; `action-go` x + `focus-ring` x = 2. Everything else (rail,
`back`, devices internals, stepper `btn-minus`/`glyph-minus`, value-slot internals, hidden
`menu-slot`) keeps its drawn box.

**Child that cannot follow — hidden `menu-slot`.** It stays at header-local `1376, 12` (with its
three `dot` rectangles) at 1280 and 1024: the header master is a flex row and Penpot skips a
`visible = false` child when laying the row out, so the shrink does not move it and its box lands
outside the resized header (1376 > 1280 / 1024). It renders nothing (`menu-slot.visible = false`),
so the visible/painted overflow is 0; it was left as drawn because moving it would change a 1440
box, and a constraint on the hidden child would not be evaluated while flex skips it. If the menu
slot is ever shown on this frame the row has to carry it visibly.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after the
write, measured in a call separate from creation and from the write, then deleted** (`TMP-L02-1280`
at `6000, 36`, `TMP-L02-1024` at `7600, 36`, `TMP-L02-1200H` at `9000, 36`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 129 | 129 | 129 | 129 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| hidden subtree outside header | 0 | `menu-slot` + 3 dots at 1376 | `menu-slot` + 3 dots at 1376 | 0 |
| box outside parent (visible) | 3 | 3 | 3 | 3 |
| text ink outside frame | 0 | **0** | **0** | **0** |
| `cmp / nav-rail` instance | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |
| `nav-edge` | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 | **1 × 1200** |
| rail `spacer` | `12, 256` 216 × 468 | 216 × 468 | 216 × 468 | **216 × 768** |
| rail `rail-foot` | `12, 724` 216 × 122 | `12, 724` | `12, 724` | **`12, 1024`** (bottom inset 54) |

The 3 parent overhangs are **pre-existing and identical at 1440**: the 44-high `value` and `unit`
text boxes in `duration-derived` start at y 20 inside a 60-high block (4 px box overhang; ink is
16-ish), and `action-go/label` sits at y `0.8` in a 40-high button (the documented centring
compensation). They do not change at any width.

**Height proof.** At 1440 × 1200 the rail instance is `topbottom` and its own flex column absorbs
the height: box 240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot` y 724 → 1024
(bottom inset 54); header 64 high, content column keeps x 264 / 1152 wide and the drawn y's
(104 … 556, footer 820). 4 nodes inside the frame move (rail, `nav-edge`, `spacer`, `rail-foot`).

**Shell masters — same record-vs-canvas discrepancy as L01.** §8 records `cmp / screen-header` and
`cmp / nav-rail` as constraint-driven; on the page both are flex-built. `bottom-rule` and `nav-edge`
still carry `left` / `top` in the masters and all copies, so the header rule clips and the rail edge
strands on resize; fixed on the L02 instance only (2 of the 26 writes; masters re-read `left` /
`top` after the pass). The other laptop frames still need the shell-family card that fixes the
masters and re-passes the copies.

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes are frozen):**

- **`setup-column` floor.** At 1024 it is 224 wide with 25 / 25 px between − / slot / +; below 1024
  it keeps shrinking until the 174 control floor (frame 974). No wrap/stack rule is stored below
  that; `PLANNED DURATION` ink 95.57 is still 128 px inside the 224 box.
- **`devices` was a fixed 488 × 321 hand-built table — fixed** (card `t_8c76b6c4`, see the
  defect-fix subsection at the end). It now sits in a flex `setup-row` with `setup-column` and
  shrinks 488 → 484 → 356 at 1280 / 1024; its columns scale proportionally and the dots stay
  8 × 8 round in 16-wide slot wrappers. Measurements and the ~964 single-line floor are recorded
  in the subsection.
- **`cmp / stepper` instances are 640 × 96 here** (the master stays 640). Their internals now adapt
  through constraints on the three copies — no master edit. Other frames with `cmp / stepper`
  (`L06`, `L07`) still read `left` on those children and need the same 5 writes per instance when
  they are converted.
- **Value/unit box overhang and +0.8 label** listed under the overflow table are unchanged from
  1440; `value-slot` internals (`value` 0…54, `unit` 58…86) stay drawn inside the 86-wide slot at
  every width because the slot is centred, not resized.

**Cleanup.** Clones `TMP-L02-1280`, `TMP-L02-1024`, `TMP-L02-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (591 destination refs, 0 missing/dangling);
source re-read in a later call: 129 nodes, 0 geometry / 0 ink diffs; no export files written to
`docs/penpot/exports`.

### `L03 Ride` — frame-level constraints, 1280 and 1024 measured — 2026-12-15

Card `t_23bbd31d`. File `V01.1`, page `Page 1`; root `L03 Ride` at `438, 19092`, **1440 × 900**,
`frame.flex` **still `null`** (all 9 direct children constraint- or flex-driven). 173 nodes incl
frame (166 before this pass + 7 new transparent boards; 88 text layers, 0 hidden), **7
component-instance roots** (`cmp / ride-topbar`, `cmp / stat-power`, `cmp / stat-target`, `cmp /
stat-trio`, `interval-queue/cmp / current`, `cmp / overview`, `bottom-bar/cmp / segmented`). Page
**170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0
dangling**; no export; no master edited.

**Mechanism.** The frame stays layout-less; **97 constraint property writes on 90 nodes** (83 of
the 166 existing + all 7 new boards) plus **7 new transparent boards** and **38 reparents** (no
resize, no frame layout mode, no master edit). The body is hand-built absolute: a fixed 360 stats
column at x 32, a chart column `x 424 … frame − 32`, a 1440 × 64 topbar and a 1440 × 88 bottom
bar. A frame flex column would stack the 9 children and reflow every drawn box, so **constraints**
are the mechanism that leaves every 1440 geometry untouched:

- **direct (5 nodes, 6 writes)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`,
  `bottom-bar` `leftright`; `bottom-bar` `bottom` (vertical). `cmp / stat-power`,
  `stat-target`, `stat-trio`, `interval-queue` stay `left/top` (fixed 360 column).
- **ride-topbar instance (3)** — `bottom-rule` `leftright`; `cmp / scale-stepper` `right` (right
  inset 24); `name-block/name` `leftright`. The topbar is a flex row (padding 24 / 240) with
  `name-block` fill and the stepper `layoutChild.absolute`, so the flex absorbs the delta: name
  1116 → 956 → 700, stepper x 1226 → 1066 → 810 (24 inset), gap name-block → stepper **26** at
  every width.
- **bottom-bar (3)** — `top-border` `leftright`; `device-chips` `right` (inset 216); `cmp /
  segmented` `right` (inset 24); `pause` and `next-block` stay left.
- **graph (43 existing + `plot`)** — `rail` and `rail/rail-rule` `leftright`; `window-switch`
  already carried `right` (inset 16) in the baseline. New transparent `plot` board (no fill, no
  stroke, `clipContent = false`) at graph-local `64, 78`, **832 × 379**, `leftright` right inset
  **88** (= 8 + 72 HR gutter + 8) → **832 → 672 → 416**. Inside it: 9 `grid-*` `leftright`
  (width = plot width) and 17 data shapes `scale` (`block-fill-1…7`, `block-line-1…6`,
  `plan-profile`, `cursor`, `trace-power`, `trace-hr`). The 6 `xlabel-*` sit in transparent
  166-wide `xlabel-slot-*` boards (`scale`), each label `center` with its fixed 32-wide box
  (see the wrap finding below). `tick-0…400` and `axis-power-unit` stay `left`;
  `hrtick-60…200` and `axis-hr-unit` `right` (inset 8).
- **overview instance (15)** — `block-0…6`, `ov-label-0…6`, `position` `scale`.
- **session (14)** — all 14 text cells `scale`.

**Columns.** Stats column 360 at x 32 fixed; chart column `x 424 … frame − 32`: **984 → 824 →
568**; plot region 64 → 832 / 672 / 416 wide (ratio 0.8077 / 0.5); HR gutter stays 72 wide with
an 8 px right inset and an 8 px gap to the plot (plot right 896 / 736 / 480 → hrtick x 904 / 744 /
488). Topbar bar and bottom bar run `0 … frame − 0`.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (topbar-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink (frame x) | `522–724.71` | unchanged | unchanged |
| `exit` (topbar-local) | `24, 10` 44 × 44 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88/232/316/436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | `64, 78` 832 × 379 | `64, 78` **672** × 379 | `64, 78` **416** × 379 |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672** × 1 | **416** × 1 |
| `block-fill-1` / `block-fill-7` | 166 / 67 wide | **134.1 / 54.1** | **83 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.8** | **0.5** |
| `plan-profile` (plot-local) | `0, 173.9` 832 × 90.9 | **672** × 90.9 | **416** × 90.9 |
| `trace-power` / `trace-hr` | `0, 0` 832 × 353 | **672** × 353 | **416** × 353 |
| `xlabel-slot-0` / `slot-5` (plot-local) | `-83, 365` / `749, 365` 166 × 14 | **`-67` / `605`** 134.1 × 14 | **`-41.5` / `374.5`** 83 × 14 |
| `xlabel-0…5` ink (frame x) | starts 478.4 · 641.7 · 808.7 · 974.9 · 1141.3 · 1307.7 (w 19.12 / 24.58 each) | starts 478.4 · 609.8 · 744.7 · 878.9 · 1013.3 · 1147.7 | starts 478.4 · 558.7 · 642.2 · 725.3 · 808.5 · 891.7 |
| `tick-0…400` | `0, y` 56 × 14 | unchanged | unchanged |
| `hrtick-60…200`, `axis-hr-unit` | `904, y` 72 × 14 | **744** | **488** |
| `axis-power-unit` | `64, 58` 60 × 14 | unchanged | unchanged |
| `rail` / `rail-rule` (graph-local) | 984 / 984 | **824 / 824** | **568 / 568** |
| `window-switch` / `window-span` | `752` / `64` 216 · 320 wide | **592** / `64` | **336** / `64` |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` (overview-local) | 196.8 / 59 wide | **164.8 / 49.4** | **113.6 / 34.1** |
| `ov-label-6` / `position` x | `905.3` (78.7) / `737` (2) | **`758.1`** (65.9) / **`617.2`** (1.7) | **`522.6`** (45.4) / **`425.4`** (1.2) |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `cell-0…4-label` / `-value` box | 196 wide, x 0/197/394/591/788 | **164.1**, x 0/165/329.6/494.9/659.9 | **113.1**, x 0/113.7/227.5/341.1/454.9 |
| `cell-4-unit` | `849` 60 wide | **`711`** 50.2 | **`490.1`** 34.6 |
| `bottom-bar` | `0, 812` 1440 × 88 | `0, 812` **1280** × 88 | `0, 812` **1024** × 88 |
| `top-border` (bottom-bar-local) | 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `pause` / `next-block` | `32, 20` 168 / `400, 20` 144 | unchanged | unchanged |
| `device-chips` / `segmented` | `920` 304 / `1240` 176 | **`760`** / **`1080`** | **`504`** / **`824`** |

At every width: graph right inset **32** (`1248`, `992`), overview and session share it; hrtick
right inset **8**; `scale-stepper` and `segmented` right inset **24**; `device-chips` right inset
**216** = 24 + 176 + 16; `pause`/`next-block` stay at 32/400; `xlabel` ink gaps at 1024 are 61.2 /
58.9 / 58.5 / 58.6 / 58.6 px, all above the chart law's 48 px rule; `session` values (max ink
58.11) and labels (max ink 64.39) fit the 113.1-wide cell at 1024.

**Trace geometry scales horizontally only — proved on the 1024 clone.** `plan-profile` content
bbox x `8088 … 8504` = **416** wide (clone plot x 8088) and y `19431.85 … 19522.75` = **90.9**
(same height as 1440); `trace-power` and `trace-hr` x **416** wide, y `19258 … 19611` = **353**
unchanged. Block fills scale x/w only (`block-fill-1` 166 → 83 × 98.8 high unchanged).

**1440 read-back.** Baseline snapshot of all 166 pre-existing nodes (box + `textBounds` ink) taken
before the first write, diffed in later calls after the constraint pass, after the xlabel-slot fix
and again after the clones were deleted: **0 geometry diffs, 0 ink diffs**. Frame stays
`1440 × 900` at `438, 19092`, `flex = null`, 9 direct children. Seven new nodes: `plot` at graph
`64, 78` 832 × 379 and six `xlabel-slot-0…5` at plot-local `-83 / 83 / 250 / 416.2 / 582.6 /
749, 365`, 166 × 14, each with `fills = []`, `strokes = []`, `clipContent = false`.

**Nodes that follow — 105 of the 166 pre-existing nodes inside the frame** (same set at 1280 and
1024, path-compared at ±0.02 px against fresh resized clones): **topbar 13** (`ride-topbar`, its
`bottom-rule`, `name-block`, `name`, `scale-stepper` and its 8 children move with the stepper);
**graph 47** (`graph` w; 31 inside/around plot: 9 grid, 7 fills, 6 block-lines, `plan-profile`, 5
`xlabel-1…5`, `cursor`, `trace-power`, `trace-hr`; 9 hrtick/`axis-hr-unit` x; 6 rail group:
`rail`, `rail-rule`, `window-switch`, its `b` and 2 labels); **overview 16** (instance + 15
children); **session 15** (session + 14 cells); **bottom-bar 14** (`bottom-bar`, `top-border`,
`device-chips` + 6 children, `segmented` + `opt-erg` + `opt-sim` + their two `Text`). The other
**61** keep their drawn box: the fixed 360 stats column and its children, `exit`/`exit-glyph`,
`pause`/`next-block` and their labels, `tick-0…400`, `axis-power-unit`, `xlabel-0` (centered on
the plot's left edge, box x stays -16), `window-span`, and the fixed controls inside statuses.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after
the final write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L03-1280` at `6000, 19092`, `TMP-L03-1024` at `7600, 19092`, `TMP-L03-1200H` at `9000,
19092`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 173 | 173 | 173 | 173 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 3 | 3 | 3 | 3 |
| text ink outside frame | 0 | **0** | **0** | **0** |
| `bottom-bar` y | 812 | 812 | 812 | **1112** (bottom inset 0) |
| `graph` / plot width | 984 / 832 | **824 / 672** | **568 / 416** | 984 / 832 |

The 3 parent overhangs are identical at 1440 and every clone: (1) **pre-existing**
`interval-queue/cmp / current/main-row/name-block/current-sub` — a 18-high box at y 24 inside a
40-high `name-block` (+2 px, unchanged from 1440); (2, 3) the two **transparent** `xlabel-slot-0`
and `xlabel-slot-5` boards, whose 166-wide boxes are centered on the plot's left/right tick and
overhang the plot box by 83 px at 1440 (67 at 1280, 41.5 at 1024). Both slots stay inside
`graph` at every width (slot 5 right edge: `1403` / `1227.1` / `945.5` against graph right
`1408` / `1248` / `992`) and paint nothing; `plot.clipContent = false` keeps the end labels
visible. **Height proof:** at 1440 × 1200 only the bar subtree follows (**18 nodes**): bottom-bar
y 812 → 1112, every other box (including the stats column, graph and session) keeps its drawn
y.

**Iteration finding — `xlabel` under `scale` wraps at 1024, fixed with `xlabel-slot` boards.** The
first pass gave the six `xlabel-*` `constraintsHorizontal = 'scale'` inside `plot`. At 1280 that
reads one line (box 25.85 ≥ ink 24.58), but at 1024 the 32-wide box scales to 16 while the 11 px
text stays 24.58 wide, so the label wrapped to **two lines** (`textBounds` height 14.24 → 27.24).
The six labels were reparented into transparent `xlabel-slot-*` boards (166 wide at 1440, centered
on each tick: x `-83 / 83 / 250 / 416.2 / 582.6 / 749`), the slots got `scale` and each label
`center` with its 32-wide box kept. At 1024 the slot is 83 wide, the label box stays 32, ink is one
line (height 14.24 at every width) and its centre lands on the scaled tick (ink starts listed in
the table). The 166-wide slot is what keeps the label box inside its parent at all measured
widths (83 > 32 at 1024).

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes are frozen):**

- **Box-only collisions at 1024, ink clears.** (a) Bottom bar: `next-block` box 400…544 and
  `device-chips` box 504…808 overlap by **40 px**; `Next` ink is 457.06…486.94 and the first
  device dot sits at 504 — **17.1 px ink gap**. (b) Graph rail: `window-span` box 64…384 and
  `window-switch` box 336…552 overlap by **48 px**; `window-span` ink is 64…182.89 and the switch
  starts at 336 — **153.1 px ink gap**. Both are fixed-width boxes that cannot shrink without
  changing their 1440 geometry; ink never overlaps.
- **No nav rail on this screen** — the ride is full-screen, so the frame carries no
  `cmp / nav-rail` and the height proof is the bottom bar's `bottom` constraint only.
- **`plot` z-order.** The 32 shapes inside `plot` were appended in their original graph order and
  `plot` inserted at graph index 0, so fills stay under grid, block-lines/profiles stay under
  the data traces, and `rail` stays on top. The graph siblings left outside (`tick-*`,
  `hrtick-*`, `axis-*`, `rail`) do not overlap the plot data region (ticks x < 64, hrtick x ≥
  904, `axis-power-unit` y 58 < plot y 78). `grid-*` had to move into `plot` so their width
  follows the plot; after the move they read 832 / 672 / 416 wide.
- **Masters untouched.** `cmp / ride-topbar` (flex row, padding 24 / 240) and `cmp / overview`
  masters still carry `left` on `bottom-rule`, `scale-stepper` and every overview child; the 3
  topbar writes and 15 overview writes are instance overrides on L03 only. Other frames using
  these instances (`ride-topbar` 14 instances, `overview`) need the same overrides until the
  family card fixes the masters.
- **`window-switch` already `right`** in the baseline — not counted among the 97 writes.

**Cleanup.** Clones `TMP-L03-1280`, `TMP-L03-1024`, `TMP-L03-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read
in a later call: 173 nodes, 0 geometry / 0 ink diffs; no export files written to
`docs/penpot/exports`.

### `L04 Summary` — frame-level constraints + two flex stat rows, 1280 and 1024 measured — 2026-12-15

Card `t_07d53dc0`. File `V01.1`, page `Page 1`; root `L04 Summary` at `438, 22932`, **1440 × 900**,
`frame.flex` **still `null`** (all 12 direct children constraint- or flex-driven). 138 nodes incl.
frame (133 descendants before this pass + 4 new transparent boards; 75 text layers, 7 hidden),
**3 component-instance roots** (`cmp / screen-header`, `cmp / nav-rail`, `cmp / button-secondary`).
Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**; `L04` itself carries 10 (9 navigate-to + 1 open-overlay); no export; no master edited.

**Mechanism.** The frame stays layout-less; **constraints** carry the screen, with **two flex rows**
for the 3-up stat grid (the one place a constraint cannot distribute three cards) — **78 constraint
property writes on 78 nodes** (72 pre-existing + `nav-rail`/`nav-edge` vertical = 74 pre-existing,
plus all 4 new boards), **12 `layoutChild` sizings** on the six stat cards (`fill` / `fix`), **4 new
transparent boards** and **46 reparents** (no resize, no frame layout mode, no master edit). The body
is hand-built absolute on the `264 = 240 rail + 24` column (stat rows at y 104/216, zone bar 336,
zone table 376, note 672, status 700, actions on the y 812 baseline), so a frame flex column would
stack and reflow all 16 drawn children — constraints leave every 1440 box untouched:

- **direct (9 pre-existing + 2 new rows, 10 ch writes + 1 cv)** — `cmp / screen-header` `leftright`;
  `cmp / nav-rail` `topbottom` (vertical only); new `stats-row-1`, `stats-row-2` `leftright`; `zone-bar`,
  `zone-table`, `ss-note` `leftright`; `action-done` `right` (inset **24**), `action-details` `right`
  (**80**), `cmp / button-secondary` `right` (**240**), `action-quit` `right` (**456**). `sync-state`
  stays `left/top`.
- **shell instances (2)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. The header and rail are flex-built masters, so their own
  layout absorbs the width/height change (as on L01–L03): `title-block` 1080 → 920 → 664,
  `menu-slot` x 1376 → 1216 → 960 (24 inset), rail `spacer` 468 → 768 at height 1200.
- **stat grid (12 + 6 sizings, 20 nodes follow)** — new transparent `stats-row-1` (`264, 104`,
  1152 × 96) and `stats-row-2` (`264, 216`, 1152 × 96), flex **row**, `columnGap 24`, padding 0,
  `alignItems start`; cards `stat-1…3` / `stat-4…6` become their children at `horizontalSizing fill`
  / `verticalSizing fix` (equal split, 3 × 368 + 2 × 24 = 1152; the §2 4-column card: 4 × 74 + 3 × 24).
  Each card's `caption` and `value` are `leftright` (insets 16 / 16: 336 → 282.67 → 197.33).
- **zone bar (1 + 3)** — `zone-bar` `leftright`; `seg-z1…z3` **scale** (horizontal, `cv top`), so the
  three zone widths stay proportional to time: 321 / 138 / 689 → 276.42 / 118.83 / 593.31 →
  205.08 / 88.17 / 440.19.
- **zone table (48 pre-existing + 2 new inner boards, 51 nodes follow)** — `zone-table` and
  `zone-table-header` `leftright` (header fill runs the full 1152 → 992 → 736); seven `div-*`
  `leftright` (1152 → 992 → 736 × 1). New transparent `zt-head-inner` (`280, 376`, 1120 × 40) in the
  header and `zt-body-inner` (`280, 376`, 1120 × 292) in the table, both `leftright` with **16 px**
  insets (so the table's left/right padding stays 16 instead of scaling to 10.22); the five
  `col-*` labels moved into `zt-head-inner` (x 380 → 0/380/580/760/960) and the 35 `cell-*` texts into
  `zt-body-inner` (same x offsets, y unchanged), all `scale` (box x and w follow, type stays 13 px).
- **note (1)** — `ss-note` `leftright` (right inset 456: 720 → 560 → 304; ink 211.96).

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at 1024**
(§2 medium 8 columns). Header `title-block` ends at 1360 / 1200 / 944 and `action-details` is pinned
by its 80 px right inset to exactly that edge (120 wide, 40 gap to `menu-slot`); the three actions keep
200 × 40 on gaps of **16** at every width (`quit` 784 / 624 / 368, `log` 1000 / 840 / 584, `done`
1216 / 1056 / 800; last right edge 1416 / 1256 / 1000 = 24 inset).

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` / `title` box w | `280, 6` 1080 × 52 | `280, 6` **920** | `280, 6` **664** |
| `title` ink (frame x) | `280–427.57` (w 147.57) | unchanged | unchanged |
| `back` (hidden, header-local) | `264, 10` 44 × 44 | unchanged | unchanged |
| `menu-slot` (header-local) | `1376, 12` 40 × 40 | **1216**, 12 | **960**, 12 |
| `cmp / nav-rail` | `0, 0` 240 × 900 | 240 × 900 unchanged | 240 × 900 unchanged |
| `nav-edge` (rail-local) | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 |
| `stats-row-1` / `stats-row-2` | `264, 104` / `264, 216` 1152 × 96 | **992** × 96 | **736** × 96 |
| `stat-1…6` box | 368 × 96 at x 264 / 656 / 1048 | **314.67** at 264 / 602.67 / 941.33 | **229.33** at 264 / 517.33 / 770.67 |
| card-local `stat-2` / `stat-3` x | 392 / 784 | **338.67 / 677.33** | **253.33 / 506.67** |
| `caption` / `value` box | `16, 16` / `16, 40` 336 wide | 282.67 | 197.33 |
| `caption` ink max (`stat-1`) | 193.48 (h 16.02, one line) | one line | one line (**3.85** slack) |
| `value` ink max (`stat-6`) | 118.83 (h 42.74) | unchanged | unchanged |
| `zone-bar` | `264, 336` 1152 × 16 | `264, 336` **992** × 16 | `264, 336` **736** × 16 |
| `seg-z1` / `seg-z2` / `seg-z3` w | 321 / 138 / 689 | **276.42 / 118.83 / 593.31** | **205.08 / 88.17 / 440.19** |
| seg x (bar-local) | 0 / 323 / 463 | 0 / 278.14 / 398.69 | 0 / 206.36 / 295.81 |
| seg gaps | 2 / 2 | **1.72 / 1.72** | **1.28 / 1.28** |
| `zone-table` | `264, 376` 1152 × 292 | **992** × 292 | **736** × 292 |
| `zone-table-header` / `div-*` w | 1152 | **992** | **736** |
| `zt-head-inner` / `zt-body-inner` | `280, 376` 1120 × 40 / 1120 × 292 | **960** | **704** |
| `col-zone … col-avghr` x (frame) | 280 / 660 / 860 / 1040 / 1240 | 280 / 605.71 / 777.14 / 931.43 / 1102.86 | 280 / 518.86 / 644.57 / 757.71 / 883.43 |
| column widths | 380 / 200 / 180 / 200 / 160 | 325.71 / 171.43 / 154.29 / 171.43 / 137.14 | 238.86 / 125.71 / 113.14 / 125.71 / 100.57 |
| `cell-6-0` / `cell-6-4` ink | 100.19 / 10.40 (h 16.84) | one line | one line (238.86 / 100.57 box) |
| `cell-*` row y | 416 … 632 (36 pitch) | unchanged | unchanged |
| `ss-note` | `264, 672` 720 × 18 | **560** × 18 | **304** × 18 |
| `ss-note` ink | 211.96 (h 16.83) | one line | one line |
| `sync-state` (+ dot, `sync-label`) | `264, 700` 360 × 20 | unchanged | unchanged |
| `action-details` | `1240, 10` 120 × 44 | **1080**, 10 | **824**, 10 |
| `action-quit` | `784, 812` 200 × 40 | **624**, 812 | **368**, 812 |
| `cmp / button-secondary` | `1000, 812` 200 × 40 | **840**, 812 | **584**, 812 |
| `action-done` | `1216, 812` 200 × 40 | **1056**, 812 | **800**, 812 |

At every width: content right edge `frame − 24` (1416 / 1256 / 1000), table padding **16** both ends
(`zt-head-inner` 280 … 1400 at 1440 in a 264 … 1416 table; 280 … 1240 in 264 … 1256 at 1280;
280 … 984 in 264 … 1000 at 1024), header `title-block` right = `action-details` right, action gaps 16.

**1440 read-back.** Baseline snapshot of all 133 descendants (box + `textBounds` ink) taken before
the first write, diffed in later calls after the transform, after the clones were created and again
after they were deleted: **0 geometry diffs, 0 ink diffs** (box, `textBounds`; 74 constraint changes
are the only diffs). Frame stays `1440 × 900` at `438, 22932`, `flex = null`, **12 direct children**
(was 16; six stat cards now live in the two row boards). Four new nodes: `stats-row-1` `264, 104`
1152 × 96, `stats-row-2` `264, 216` 1152 × 96, `zt-head-inner` table-local `16, 0` 1120 × 40,
`zt-body-inner` `16, 0` 1120 × 292 — each `fills = []`, `strokes = []`, `clipContent = false`. The
two rows are the only flex containers added to the body (`dir row`, `columnGap 24`, padding 0).

**Nodes that follow — 94 of the 137 descendants** (90 pre-existing + the 4 new boards; same set at
1280 and 1024, path-compared at ±0.02 px against fresh resized clones): **header 8**
(`screen-header`, `bottom-rule`, `title-block`, `title`, `menu-slot` and its 3 `dot`); **stats 20**
(2 row boards, 6 cards, 12 caption/value texts); **zone-bar 4** (bar + 3 segments); **zone-table 51**
(table, header, `zt-head-inner`, 5 column labels, 7 dividers, `zt-body-inner`, 35 cells); **ss-note
1**; **actions 10** (`action-details` + `label-details`, `action-done` + `label`,
`cmp / button-secondary` + `bg` + `label`, `action-quit` + `bg` + `label`). All y values and heights
stay drawn at both widths. The other **43** keep their drawn box: the **37-node nav-rail subtree**
(240 × 900 fixed, items top-anchored), hidden header `back` + `chevron`, hidden `subtitle`,
`sync-state` + `dot` + `sync-label`.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after
the write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L04-1280` at `6000, 22932`, `TMP-L04-1024` at `7600, 22932`, `TMP-L04-1200H` at `9000,
22932`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 137 | 137 | 137 | 137 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 2 | 2 | 2 | 2 |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 3 | 3 | 3 | 3 |
| `cmp / screen-header` / `title-block` w | 1440 / 1080 | **1280 / 920** | **1024 / 664** | 1440 / 1080 |
| `stat-1` w | 368 | **314.67** | **229.33** | 368 |
| `zone-table` / `col-zone` w | 1152 / 380 | **992 / 325.71** | **736 / 238.86** | 1152 / 380 |
| `cmp / nav-rail` | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |

The 2 box out-of-parent nodes are **pre-existing and identical at 1440**: `cmp / button-secondary/label`
and `action-quit/label` sit at y 0.8 inside their 40-high button (the documented `verticalAlign =
center` +0.8 compensation). The 3 ink out-of-parent are pre-existing glyph overshoots in the rail:
`rail-device-1…3` (ink 14.25 high in 14-high boxes). **Height proof:** at 1440 × 1200 the rail
instance is `topbottom` and its own flex column absorbs the height — **16 nodes** follow: `nav-rail`
240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot` y 724 → 1024 and its 12 children
y +300; the header stays 64 high, every content node keeps its drawn y (104 … 852) and width 1152.

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes are frozen):**

- **Hidden `subtitle` cannot follow.** `cmp / screen-header/title-block/subtitle` is `visible = false`
  and its box stays at 1036 wide when `title-block` shrinks to 920 / 664 (Penpot skips a hidden child
  in a flex column, same class as L02's hidden `menu-slot`). It renders nothing (visible/painted
  overflow 0) and was left as drawn because moving it would change a 1440 box; if the subtitle is
  ever shown on this frame the title-block has to carry it visibly.
- **Stat caption copy floor.** The widest caption (`DURATION · 50:00 REC · 14:12 PAUSED`, ink 193.48)
  leaves **3.85 px** slack in the 197.33 box at 1024; the box hits the ink at frame **1012.44**
  (`3 × (193.48 + 32) + 48 + 264 + 24`), below which the fixed 16-high caption wraps. 1024 is the
  narrowest tested and keeps one line (ink h 16.02 at all widths); values (ink max 118.83) have 78 px
  slack. No wrap rule is stored below that.
- **Zone-bar segment gaps shrink with the bar** (2 → 1.72 → 1.28 px), because the three fills scale
  with the bar (their widths encode the time shares 321 / 138 / 689). A fixed 2 px gap would need
  three weight-carrying slots — flex in Penpot splits `fill` children equally, so it cannot express
  this ratio; `scale` on the segments is the mechanism that keeps the proportions exact.
- **Table columns scale, type does not.** Cells and column labels take `scale` (x and w follow the
  704 / 960 px inner width), the 13 px type stays; the widest cell ink (100.19) still has 138 px
  slack at 1024 and the narrowest column (100.57) holds its 37.93-wide header.
- **`zt-body-inner` z-order.** The 35 cells were moved into the new `zt-body-inner` board, which is
  appended **last** in `zone-table`, so cell boxes now sit above the seven 1 px `div-*` rules instead
  of below them. The cells are transparent text and their ink is clear of the rules at every width
  (row 0 ink 425.78–442.62 against `div-0` at 451), so nothing paints differently; the header fill
  stays the first child.
- **`sync-state` is not elastic.** It is a 360 × 20 status line (`sync-label` ink 117.05 in a 300
  box at x 14) and keeps `left/top`: at 1024 it ends at 624, 376 px inside the frame. `ss-note` is
  `leftright` instead (right inset 456) and its ink 211.96 fits the 304 box down to frame 932;
  below that it would wrap — a copy floor, not a broken constraint.
- **Shell masters untouched.** `cmp / screen-header/bottom-rule` still reads `left` and
  `cmp / nav-rail/nav-edge` still `top` on the masters and their other copies; the two writes are
  instance overrides on L04 only (re-read after the pass). The other eleven laptop frames still clip
  the header rule and strand the rail edge on resize until the shell-family card lands.
  `cmp / button-secondary` needs no internal change — its 200 × 40 box only shifts by `right`.
- **No nav-rail height coupling beyond the rail itself.** The frame has no bottom bar; the actions sit
  on the drawn y 812 baseline and stay `top`-anchored, so a taller frame moves only the rail subtree.

**Cleanup.** Clones `TMP-L04-1280`, `TMP-L04-1024`, `TMP-L04-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in
a later call: 138 nodes incl. frame, 0 geometry / 0 ink diffs; no export files written to
`docs/penpot/exports`.

### `L05 Free ride` — frame-level constraints + a flex-centred 592 column, 1280 and 1024 measured — 2026-12-15

Card `t_cd5c97cf`. File `V01.1`, page `Page 1`; root `L05 Free ride` at `438, 20988`, **1440 × 900**,
`frame.flex` **still `null`** (all 3 direct children constraint- or flex-driven). 58 nodes incl.
frame (57 before this pass + 1 new transparent board; 31 text layers, 9 hidden), **3
component-instance roots** (`cmp / ride-topbar` with its nested hidden `cmp / scale-stepper`,
`cmp / segmented`). Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**; `L05` itself carries 1 (`Pause` click → `DSN-14 · Paused —
laptop`); no export; no master edited.

**Mechanism.** The frame stays layout-less. **Constraints** carry the shell and the width of the
frame (15 property writes on 14 nodes: 13 pre-existing + the new wrapper; `bottom-bar` carries
horizontal + vertical), and **one transparent flex column** carries the centring of the 592-wide
instrument column. The body is hand-built absolute on a single 592-wide column at x **424** =
`(1440 − 592) / 2` — equal 424 margins — so a frame flex column would stack the shell and
reflow every drawn child, and constraints cannot centre a fixed-width block:

- `leftright` on `stat-elapsed` / `stat-grid` / `sim-hint` would shrink the panel itself
  **592 → 432 → 176** at 1280 / 1024 (cells 288 → 204.8 → 85.6; the `avg` box 76 → 22.6 against
  ink 59.92) and wrap every label.
- `scale` would shrink the panel proportionally (factor 0.711 at 1024): cells 204.8, `avg` box
  54.04 < ink **59.92** (`avg 88 rpm`) → wraps.
- `left` or `right` keeps width 592 but breaks the symmetry: `left` leaves 424 / 264 at 1280 and
  424 / 8 at 1024; `right` mirrors it.

So new transparent `ride-column` (`0, 120`, **1440 × 472**, `fills = []`, `strokes = []`,
`clipContent = false`) spans the frame width with `leftright`; inside it a **flex column**
(`rowGap 28`, `alignItems center`, padding 0) holds the three drawn blocks at their fixed
592 × 152 / 592 × 220 / 592 × 44 boxes. `(W − 592) / 2` puts them at x **424 / 344 / 216**;
their y stays drawn (`120 / 300 / 548`). Every drawn 1440 box is untouched, and the panel never
scales, so no text box changes size or wraps.

- **direct (3 nodes, 4 writes)** — `cmp / ride-topbar` `leftright`; `ride-column` `leftright`;
  `bottom-bar` `leftright` + `bottom`.
- **ride-topbar instance (3)** — `bottom-rule` `leftright`; `name-block/name` `leftright`;
  `cmp / scale-stepper` `right` (**24** right inset). The topbar is a flex row (padding 24 / 240)
  with `name-block` fill and the stepper in the row, so its flex absorbs the width:
  `name-block`/`name` 1116 → **956 → 700**, `name` ink unchanged at `84–286.71`, hidden
  `scale-stepper` x 1226 → **1066 → 810** with its 8 children; `exit` stays `24, 10`.
- **bottom-bar (8 nodes)** — `top-border` `leftright`; `pause` stays `left` (`32, 20` 168 × 48);
  the six device status items `right` with insets **514 / 438 / 416 / 327 / 305 / 216**
  (`device-dot-0` … `device-2`); `cmp / segmented` `right` (**24**). The device group moves as a
  block: dots/labels x 920 / 932 / 1018 / 1030 / 1129 / 1141 → **760 / 772 / 858 / 870 / 969 /
  981** → **504 / 516 / 602 / 614 / 713 / 725**; `segmented` x 1240 → **1080 → 824**
  (176 × 40, its two 88-wide options move with the box, unchanged internally).

**Columns.** Rail-less full-screen ride: the only column is the centred 592 instrument —
margins **424 / 344 / 216** at 1440 / 1280 / 1024. Topbar and bottom bar run `0 … frame − 0`;
`name-block` and the two bars keep the 24 px right inset.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (topbar-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink (frame x) | `84–286.71` (w 202.71) | unchanged | unchanged |
| `exit` / `exit-glyph` ink | `24, 10` 44 × 44 / `41.39` | unchanged | unchanged |
| `scale-stepper` (hidden, topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `ride-column` (new) | `0, 120` 1440 × 472 | `0, 120` **1280** × 472 | `0, 120` **1024** × 472 |
| `stat-elapsed` | `424, 120` 592 × 152 | `344, 120` 592 × 152 | `216, 120` 592 × 152 |
| `stat-elapsed` `label` / `value` / `sub` box | 180 × 16 / 420 × 72 / 592 × 24 | unchanged | unchanged |
| `value` ink (`12:41`) | `424` w 154.31, h 88.1 | `344` | `216` |
| `sub` ink | `424` w 181.16, h 19.43 | `344` | `216` |
| `stat-grid` | `424, 300` 592 × 220 | `344, 300` 592 × 220 | `216, 300` 592 × 220 |
| `cell-power` / `cell-hr` / `cell-cadence` / `cell-resistance` | 288 × 100 at 424 / 728 / 424 / 728 | **344 / 648 / 344 / 648** | **216 / 520 / 216 / 520** |
| cell `avg` box (all four) | `196, 34` 76 × 20 | box unchanged, x + parent | box unchanged, x + parent |
| `avg` ink max (`avg 88 rpm`) | 59.92 wide, h 16.83 (one line) | one line | one line (16.08 slack) |
| cell `label` / `value` ink max | 57.22 / 56.42 | unchanged | unchanged |
| `sim-hint` / `top-rule` | `424, 548` 592 × 44 / 592 × 1 | `344, 548` | `216, 548` |
| `bottom-bar` | `0, 812` 1440 × 88 | `0, 812` **1280** × 88 | `0, 812` **1024** × 88 |
| `top-border` (bottom-bar-local) | 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `pause` / label | `32, 20` 168 × 48 | unchanged | unchanged |
| device group dots/labels x | 920 / 932 / 1018 / 1030 / 1129 / 1141 | **760 / 772 / 858 / 870 / 969 / 981** | **504 / 516 / 602 / 614 / 713 / 725** |
| `cmp / segmented` | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |

At every width: `segmented` right edge `frame − 24` (1416 / 1256 / 1000), 16 px to `device-2`
(1224 / 1064 / 808), 12 px dot→label pairs, `pause` ends at 200 — the bottom bar has **no box
collisions at 1024** (pause→devices 304, devices→segmented 16). Panel side margins are equal at
every width; the drawn content heights (152 / 220 / 44) and the 28 px gaps stay pixel-exact.

**1440 read-back.** Baseline snapshot of all 57 nodes (frame + 56 descendants; box +
`textBounds` ink) taken before the first write, diffed in later calls after the transform, after
the clones were created and again after they were deleted: **0 geometry diffs, 0 ink diffs**; the
13 constraint changes (14 writes on pre-existing nodes) are the only diffs. Frame stays
`1440 × 900` at `438, 20988`, `flex = null`, **3 direct children** (was 5; the three content
blocks now live in `ride-column`). One new node: `ride-column` `0, 120` 1440 × 472
(`fills = []`, `strokes = []`, `clipContent = false`, flex column, `rowGap 28`,
`alignItems center`, padding 0; children at x 424, y 0 / 180 / 428).

**Nodes that follow — 52 of the 56 pre-existing descendants** (same set at 1280 and 1024,
path-compared at ±0.02 px against fresh resized clones): **topbar 13** (`ride-topbar` w,
`bottom-rule` w, `name-block` / `name` w, hidden `scale-stepper` x and its 8 children);
**centred column 26** (`stat-elapsed` + 3 texts, `stat-grid` + 4 cells + 15 texts, `sim-hint` +
`top-rule` — all move x by **−80** at 1280 / **−208** at 1024 with y, w and h unchanged);
**bottom-bar 13** (`bottom-bar` w, `top-border` w, 6 device items x, `segmented` x, `opt-erg` /
Text, `opt-sim` / Text). The other **4** keep their drawn box by design: `exit` + `exit-glyph`
(left inset 24) and `pause` + its `label` (left inset 32). **No child fails to follow** — see
the hidden `scale-stepper` note below.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after
the write, measured in a call separate from creation and from the write, then deleted**
(`TMP-L05-1280` at `6000, 20988`, `TMP-L05-1024` at `7600, 20988`, `TMP-L05-1200H` at
`9000, 20988`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 58 | 58 | 58 | 58 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 0 | **0** | **0** | **0** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 0 | **0** | **0** | **0** |
| `stat-elapsed` x | 424 | **344** | **216** | 424 |
| `stat-grid` / `cell-hr` x | 424 / 728 | **344 / 648** | **216 / 520** | 424 / 728 |
| `cmp / scale-stepper` (hidden) x | 1226 | **1066** | **810** | 1226 |
| `bottom-bar` y | 812 | 812 | 812 | **1112** |

There are **0** parent overhangs at every width including 1440 — every text box in this frame
fits its parent as drawn (`exit-glyph` 24 in 24, `pause/label` 168 × 48 in 168 × 48, cell
labels/values/units inside their 288 × 100 cells, `sub` 592 in 592). **Height proof:** at
1440 × 1200 only the bottom-bar subtree follows (**15 descendants** + the frame's own height =
16 nodes vs baseline): `bottom-bar` y 812 → 1112, `top-border`, `pause` + `label`, the 6 device
items and `segmented` + 2 options + 2 texts all y +300; the header (15 nodes), `ride-column` and
the whole instrument column (26 nodes) keep their drawn y and width (41 unchanged).

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes are frozen):**

- **The instrument column was a fixed 592-wide board — fixed** (card `t_8c76b6c4`, see the
  defect-fix subsection at the end). The three blocks are now `fill` + `maxWidth 592` in the
  flex `ride-column` with 24 px horizontal padding; they still read 592 at 1440 / 1280 / 1024 /
  640 and shrink together below 640 (552 at 600, 432 at 480). The text-driven single-line floor
  is frame **387.6**; below that no 1-up stat rule is stored.
- **Value ink is taller than its box, as drawn at 1440.** `stat-elapsed/value` is 64/700 in a
  420 × 72 box at y 144; its ink is **88.1** high (135.95 … 224.05). It stays inside
  `stat-elapsed` (120 … 272) and 8.36 px clear of `sub` ink (232.41), and does not change at
  any width; it is a pre-existing box/ink mismatch, not a wrap.
- **Device labels are a tight copy floor.** `device-0/1/2` boxes are 70 / 83 / 83 wide with
  ink 68.77 / 81.69 / 81.59 (1.23–1.41 slack) at 12/400; the boxes do not shrink, so a longer
  device name wraps at every width. No constraint rule stored for that.
- **Hidden `cmp / scale-stepper` follows (unlike L02's hidden `menu-slot`).** The `ride-topbar`
  master keeps the hidden child's slot in its flex row, so `right` moves it 1226 → 1066 → 810
  together with its 8 children and `name-block` keeps 1116 → 956 → 700; it renders nothing
  (`visible = false`), contributes no visible or ink overflow, and would already sit at the
  24 px right inset if it were shown on this frame.
- **No nav rail on this screen** — the ride is full-screen, so nothing is `topbottom`; the only
  vertical constraint is `bottom-bar` `bottom`. The instrument column is top-anchored at y 120.
- **Shell masters untouched.** `cmp / ride-topbar` copies elsewhere still read `left` on
  `bottom-rule` and `scale-stepper` (re-read after the pass: `DSN-02 · Stale — laptop free
  ride`, `DSN-15 · Scale at min — laptop`, `DSN-10 · Cluster — peer catching up — laptop ride`,
  `L03 Ride — 10 min`, `DSN-04 · Target in SIM — laptop ride`; `L03 Ride` carries its own
  overrides from `t_23bbd31d`). The 3 topbar writes are instance overrides on L05 only;
  `cmp / segmented` needs no internal change — its fixed 176 × 40 box only shifts by `right`.
  The other ride frames still need the shell-family card.
- **`sim-hint` carries only a 1 px `top-rule`** (592 × 1 at y 0 in a 592 × 44 board); it moves
  with the column and contains no copy to wrap.

**Cleanup.** Clones `TMP-L05-1280`, `TMP-L05-1024`, `TMP-L05-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source
re-read in a later call: 58 nodes incl. frame, 0 geometry / 0 ink diffs, frame `flex = null`,
3 direct children; L05 carries its 1 interaction (`Pause` click → `DSN-14 · Paused — laptop`);
no export files written to `docs/penpot/exports`.

### `L06 Setup` — frame-level constraints + a flex stepper row, 1280 and 1024 measured — 2026-12-15

Card `t_45702c35`. File `V01.1`, page `Page 1`; root `L06 Setup` at `438, 4824`, **1440 × 900**,
`frame.flex` **still `null`** (all 4 direct children constraint-driven). 153 nodes incl. frame
(152 before this pass + 1 new transparent board; 61 text layers, 25 hidden), **11 component-instance
roots** (`cmp / screen-header`, `cmp / nav-rail`, 5 × `permission-row`, `section-label` as
`section-numbers`, 2 × `stepper-wide`, `button-primary` as `btn-continue`). Page **170 roots**,
**625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; `L06`
itself carries 11 (5 nav items, 5 `row-hit`, `btn-continue`); no export; no master edited.

**Mechanism.** The frame stays layout-less. **Constraints** carry the shell and the 264-column body
(15 property writes on 15 nodes: 14 pre-existing + the new `stepper-row`), and **one transparent
flex row** splits the two `stepper-wide` controls equally. The body is hand-built absolute
(`setup-column` at `264, 104`, 1152 wide = rail 240 + 24 on the left, 24 on the right), so a frame
flex column would stack and reflow the 4 drawn children — constraints leave every 1440 box
untouched:

- **direct (4 nodes, 4 writes)** — `cmp / screen-header` `leftright`; `cmp / nav-rail`
  `topbottom`; `setup-column` `leftright`; `btn-continue` `right` (inset **24**).
- **shell instances (2)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs
  the resize (as on L01–L04): header `title-block` / `title` / `subtitle` 1136 → **976 → 720**;
  rail `spacer` 468 → 768 at height 1200.
- **setup-column (8 pre-existing + 1 new row, 9 writes)** — the 5 `perm-*` rows (`permission-row`,
  master already constraint-driven per §8), `div-setup`, `section-numbers`, `rule-numbers` and
  new `stepper-row` all `leftright`. The row instances follow the resize through their own
  constraints (`purpose` leftright; `status` / `action-slot` right; `row-hit` leftright).
- **stepper row (1 new board, 2 `layoutChild` sizings)** — the two steppers are drawn
  560 + 32 + 560 = 1152, so neither `leftright` (each would become full width) nor `scale`
  (357.8 at 1024, and the 32 gap shrinks to 20.4) reproduces the pair. New transparent
  `stepper-row` (`0, 429`, 1152 × 96, `fills = []`, `strokes = []`, `clipContent = false`) is a
  flex **row** (`columnGap 32`, padding 0, `alignItems start`) with both steppers
  `horizontalSizing fill` / `verticalSizing fix`: **560 / 480 / 352** each, gap **32** at every
  width (`2 × 560 + 32 = 1152`). Inside each stepper the master's constraints (`label`,
  `value-slot`, `bounds` leftright; `btn-plus`, `glyph-plus` right; `value`, `unit` center) carry
  the shrink: `value-slot` 456 → **376 → 248** (52 left inset, 52 right), `btn-plus` /
  `glyph-plus` 516 → **436 → 308**, `value` 172 → **132 → 68**, `unit` 252 → **212 → 148**
  (4 px gap kept).

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at
1024** (§2 medium 8 columns). `btn-continue` is pinned by its 24 px right inset; the stepper pair
runs the full 1152 / 992 / 736 with the 32 gap unchanged.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` / `title` / `subtitle` box w | 1136 (at x 280) | **976** | **720** |
| `title` / `subtitle` ink | 176.81 / 212.81 (w) | unchanged | unchanged |
| `back` (hidden) + `chevron`, `menu-slot` (hidden) + 3 `dot` | `264, 10` / `1376, 12` | unchanged | unchanged |
| `cmp / nav-rail` | `0, 0` 240 × 900 | unchanged | unchanged |
| `nav-edge` (rail-local) | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 |
| `setup-column` | `264, 104` 1152 × 525 | `264, 104` **992** × 525 | `264, 104` **736** × 525 |
| `perm-*` rows (5) | `0, 0…288` 1152 × 64 | **992** × 64 | **736** × 64 |
| row `checkbox` / `title` box | `0, 20` 24 × 24 / `44, 14` 600 × 20 | unchanged | unchanged |
| row `purpose` box (`perm-location`) | `44, 36` 660 × 18 | **500** × 18 | **244** × 18 |
| row `purpose` box (other 4; bluetooth hidden) | `44, 36` 700 × 18 | **540** × 18 | **284** × 18 |
| row `status` board | `840, 20` 196 × 24 | **680**, 20 | **424**, 20 |
| row `action-slot` | `704, 12` 120 × 40 | **544**, 12 | **288**, 12 |
| row `row-hit` | `0, 0` 1152 × 64 | **992 × 64** | **736 × 64** |
| `div-setup` | `0, 360` 1152 × 1 | **992 × 1** | **736 × 1** |
| `section-numbers` / `label` | `0, 384` 1152 × 20 | **992** | **736** |
| `rule-numbers` | `0, 416` 1152 × 1 | **992 × 1** | **736 × 1** |
| `stepper-row` (new) | `0, 429` 1152 × 96 | **992** × 96 | **736** × 96 |
| `cmp / stepper-wide` (FTP) | `0, 429` 560 × 96 | **0, 429** 480 × 96 | **0, 429** 352 × 96 |
| `cmp / stepper-wide` (MAX HR) | `592, 429` 560 × 96 | **512** × 480 | **384** × 352 |
| stepper `label` / `bounds` box w | 560 | **480** | **352** |
| stepper `value-slot` | `52, 20` 456 × 44 | **376** × 44 | **248** × 44 |
| stepper `value` / `unit` box x | 172 / 252 | **132 / 212** | **68 / 148** |
| stepper `btn-minus` / `glyph-minus` | `0, 20` 44 × 44 | unchanged | unchanged |
| stepper `btn-plus` / `glyph-plus` | `516, 20` 44 × 44 | **436**, 20 | **308**, 20 |
| `btn-continue` | `1216, 820` 200 × 40 | **1056**, 820 | **800**, 820 |

At every width: `btn-continue` right edge `frame − 24` (1416 / 1256 / 1000); steppers fill the
column with a 32 px gap; the rows keep their drawn insets (`status` 116 from the right edge,
`action-slot` 328) so the status column and action slot stay right-aligned under each other.

**1440 read-back.** Baseline snapshot of all 152 nodes (frame + 151 descendants; box +
`textBounds` ink) taken before the first write, diffed in later calls after the transform, after
the clones were created and again after they were deleted: **0 geometry diffs, 0 ink diffs**; the
14 constraint changes are the only diffs on pre-existing nodes. Frame stays `1440 × 900` at
`438, 4824`, `flex = null`, **4 direct children** (unchanged). One new node: `stepper-row`
`0, 429` 1152 × 96 (`fills = []`, `strokes = []`, `clipContent = false`, flex row,
`columnGap 32`, padding 0, `alignItems start`; children at x 0 / 592, y 0, 560 × 96). Two reparents
(the two steppers into the new row); no master edited, no resize of any drawn node.

**Nodes that follow — 92 of the 152 descendants** (91 pre-existing + the new row; same set at 1280
and 1024, path-compared at ±0.02 px against fresh resized clones): **header 5** (`screen-header`,
`bottom-rule`, `title-block`, `title`, `subtitle`); **setup-column 1**; **rows 60** (5 row
instances, 5 `purpose`, 5 × (`status`, `status-label`, `icon`, `dot`, `triangle`, `bang`,
`action-slot`, `bg`, `label`), 5 `row-hit` — including the hidden parts, constraints apply to
hidden children of a non-flex parent); **rules/labels 4** (`div-setup`, `section-numbers` +
`label`, `rule-numbers`); **steppers 19** (`stepper-row`, FTP stepper + 7 children, MAX HR stepper
+ 9 children that move at the first stepper's pattern, `btn-minus` / `glyph-minus` of the left
stepper stay at x 0); **continue 3** (`btn-continue`, `bg`, `label`). All y values and heights
stay drawn at both widths. The other **60** keep their drawn box: the **37-node nav-rail subtree**
(240 × 900 fixed, items top-anchored), hidden header `back` + `chevron` and hidden `menu-slot` +
3 `dot`, 5 × `checkbox` + `tick`, 5 × row `title`, stepper `btn-minus` + `glyph-minus` of the
first stepper. **No visible child fails to follow** — see the hidden `menu-slot` note below.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after
the write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L06-1280` at `6000, 4824`, `TMP-L06-1024` at `7600, 4824`, `TMP-L06-1200H` at `9000, 4824`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 153 | 153 | 153 | 153 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 2 | **2** | **2** | **2** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 3 | **3** | **3** | **3** |
| `cmp / screen-header` / `title-block` w | 1440 / 1136 | **1280 / 976** | **1024 / 720** | 1440 / 1136 |
| `setup-column` w | 1152 | **992** | **736** | 1152 |
| `perm-location` `purpose` box w / ink lines | 660 / 1 | **500 / 1** | **244 / 2** | 660 / 1 |
| `cmp / stepper-wide` w | 560 | **480** | **352** | 560 |
| `stepper-row` / `stepper-2` x (frame) | 264 / 856 | 264 / **776** | 264 / **648** | 264 / 856 |
| `btn-continue` x | 1216 | **1056** | **800** | 1216 |
| `cmp / nav-rail` | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |

The 2 visible box out-of-parent nodes are **pre-existing and identical at 1440**:
`action-slot/label` (perm-location) and `btn-continue/label` sit at y 0.8 inside their 40-high
button (the documented `verticalAlign = center` +0.8 compensation). The 3 ink out-of-parent are
pre-existing glyph overshoots in the rail: `rail-device-1…3` (ink 14.25 high in 14-high boxes).
**Height proof:** at 1440 × 1200 the rail is `topbottom` and its flex column absorbs the height —
**16 nodes** follow: `nav-rail` 240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot`
y 724 → 1024 and its 12 children y +300; the header stays 64 high, every content node keeps its
drawn y (104 … 525, button 820) and width 1152.

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes and copy are
frozen):**

- **`perm-location/purpose` is the copy floor of this screen.** Its ink is 283.31 wide (12/400) in
  a box constrained right-inset 448 (44 + 448): the box is 660 / 500 / **244** at
  1440 / 1280 / 1024, so at 1024 it **wraps to two lines** — ink 234.93 × **32.84** over an 18-high
  box, row-local y 28.78 … 61.62 (still inside the 64-high row and its `clipContent`, 2.38 px
  clear of the row bottom) — and overlaps the row `title` ink band (13.98 … 34.02) by **5.24 px**
  (x 44 … 100.15). It is the only ink-overlap in the frame at any width. One line needs
  `283.31 + 492` = 775.31 of row → **frame 1064** (at which the ink ends 0.69 px before the
  `action-slot` button). The other four purposes fit: ink 133.41 / 184.88 / 210.51 (and hidden
  207.07) in the 284-wide box at 1024, slack ≥ 73.49. The master's documented `purpose` under
  `action-slot` (§8) is what puts a 283-wide string against a 244-wide slot; no wrap rule stored.
- **Hidden `menu-slot` cannot follow.** `cmp / screen-header/menu-slot` is `visible = false`; the
  header is a flex row and Penpot skips a hidden flex child, so the slot stays at `1376, 12` (its
  3 `dot` at frame x 1394.5) at 1280 and 1024 — beyond the frame edge from 1024 down. It renders
  nothing (its own `visible = false`, header and frame `clipContent = true`), visible overflow
  0. Same class as L02's hidden `menu-slot`, unlike L05's hidden `scale-stepper` (which kept its
  row slot). Would need the header's own layout to carry it if it were ever shown on this frame.
- **Row `title` keeps its drawn 600 box.** `title` is `left` (box 44 … 644) in the 736-wide row at
  1024, so its box passes 196 px under the `status` board box (424 … 620); the ink is ≤ 134.20
  wide (ends 178.2) and `status-label` ink starts at 450 — 271.8 px clear, nothing visible
  overlaps. At 1280 (`status` 680) the boxes are clear too. Master-drawn width, not changed.
- **Nav icon glyphs are taller than their boxes** (pre-existing, identical at 1440): `nav-item-1…4`
  icons ink 26.86–30.58 high in 24-high boxes, the five status `bang` glyphs 14.68 in 13, plus the
  rail `rail-device` overshoot above. All inside the rail/frame; not a resize effect.
- **Shell masters untouched.** `cmp / screen-header/bottom-rule` still reads `left` and
  `cmp / nav-rail/nav-edge` still `top` on the masters and their other copies; the two writes are
  instance overrides on L06 only (re-read after the pass: **47** page roots still carry a `left`
  header `bottom-rule`, **44** a `left` rail `nav-edge`). Those frames still clip the header rule
  and strand the rail edge on resize until the shell-family card lands.
  `cmp / stepper-wide`, `permission-row`, `section-label` and `button-primary` needed no internal
  change — their masters' constraints already carry the resize.
- **No bottom bar on this screen.** `btn-continue` sits on the drawn y 820 baseline and stays
  `top`-anchored (right inset 24); the only vertical constraint is the rail, so a taller frame
  moves only the rail subtree.

**Cleanup.** Clones `TMP-L06-1280`, `TMP-L06-1024`, `TMP-L06-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read
in a later call: 153 nodes incl. frame, 0 geometry / 0 ink diffs, frame `flex = null`, 4 direct
children; L06 carries its 11 interactions; no export files written to `docs/penpot/exports`.

### `L07 Settings` — frame-level constraints + a flex column-pair row, 1280 and 1024 measured — 2026-12-15

Card `t_60ce2e1c`. File `V01.1`, page `Page 1`; root `L07 Settings` at `438, 32508`, **1440 × 900**,
`frame.flex` **still `null`** (all 9 direct children constraint- or flex-driven). 159 nodes incl. frame
(158 before this pass + 1 new transparent board; 63 text layers, 22 hidden), **17 component-instance
roots** (`cmp / screen-header`, `cmp / nav-rail`, 4 × `section-label` (`section-athlete`,
`section-workouts`, `section-signals`, `section-sync`), 2 × `stepper-wide`, 5 × `pref-row-wide`
(`row-restore`, `row-hr-zones`, `row-privacy`, `row-sync`, `cmp / pref-row`), 3 × `toggle-row`,
`focus-ring`). Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**; `L07` itself carries 10 (0 dangling); no export; no master edited.

**Mechanism.** The frame stays layout-less. **Constraints** carry the shell, the full-width sync band,
both hand-built columns and every column child, and **one transparent flex row** `settings-columns`
splits the two 560-wide columns equally at a 32 px gap. The body is hand-built absolute (two columns
at `264, 104` and `856, 104` plus a full-width sync band at `y 502`), so a frame flex column would
stack and reflow the 9 drawn children; constraints leave every 1440 box untouched:

- **direct frame children (9 constraint writes: 8 `leftright` + `nav-rail` `topbottom`)** —
  `cmp / screen-header`, `settings-columns` (new), `section-sync`, `rule-sync`, `div-sync`,
  `row-sync`, `cmp / pref-row`, `focus-ring · row-sync`; `cmp / nav-rail` `topbottom`.
- **shell instances (2)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs the
  resize (as on L01–L06): header `title-block` / `title` 1080 → **920 → 664**, `menu-slot` follows the
  header's 24 px right padding 1376 → **1216 → 960**; rail `spacer` 468 → 768 at height 1200.
- **column pair (`settings-columns`, 1 new board)** — drawn pair is 560 + 32 + 560 = 1152;
  neither `leftright` (each would become full width) nor `scale` reproduces it (text and the 32 gap
  would shrink). New transparent row (`264, 104`, 1152 × 382, `fills = []`, `strokes = []`,
  `clipContent = false`) is a flex **row** (`columnGap 32`, padding 0, `alignItems start`) with
  `col-athlete` (560 × 382) and `col-signals` (560 × 361) `horizontalSizing fill` /
  `verticalSizing fix`: **560 / 480 / 352** each, gap **32** at every width. Both columns stay
  layout-less; their own children follow by constraints.
- **col-athlete (9 `leftright` writes)** — `section-athlete`, `rule-athlete`, `section-workouts`,
  `rule-workouts`, `div-workouts`, both `stepper-wide` instances, `row-restore`, and
  `ftp-boundary-hint` (**reparented** from the frame into `col-athlete` at `0, 133` = frame y 237 − 104,
  so it tracks the 560 → 480 → 352 column instead of sitting as a 560-wide frame child).
- **col-signals (11 `leftright` writes)** — `section-signals`, `rule-signals`, the 3 `toggle-row`
  instances (`sig-countdown`, `sig-end`, `sig-tones`), the 4 dividers (`div-sig-end`,
  `div-sig-tones`, `div-signals-end`, `div-more`), `row-hr-zones`, `row-privacy`.
- **pref-row widenings (`5 × 3` layout/constraint writes)** — `row-sync` and `cmp / pref-row`
  `value-block` `horizontalSizing fill`: 1152/992/736 row → **852 / 692 / 436** value-block
  (= row − 300 label, exact drawn 852 at 1152). The three 560-wide rows (`row-restore`, `row-hr-zones`,
  `row-privacy`) also get `maxWidth 200`: available 260 at 560 is capped to the drawn **200** (delta 0),
  and below 500 row width the cell shrinks flush to the row end: **200 / 180 / 52**. In all five the
  absolute `value` text inside `value-block` is `leftright` (follows the block's width) and the
  absolute `divider` is `leftright` (follows the row root). See the master finding below.
- **stepper / toggle / ring interiors** — all already carried by their migrated masters (no master
  edit): stepper `value-slot` 456 → **376 → 248**, `value`/`unit` box x 172/252 → **132/212 → 68/148**,
  `btn-plus` 516 → **436 → 308** (same as L06); toggle-row `label` 460 → **380 → 252**, `switch-slot`
  right-anchored 516 → **436 → 308**; `focus-ring · row-sync` is itself `leftright` (1158 → **998 →
  742** at x 261) and its `ring` is `fill/fill` inside the ring master's flex row, so the 3 px halo
  stays around `row-sync` (1152/992/736).

Total: **41 constraint property writes on 41 nodes** (40 pre-existing + the new wrapper) and **10
`layoutChild` sizing writes** (2 column `fill`/`fix`, 5 `value-block` `fill`, 3 `maxWidth 200`); 3
reparents (both columns into `settings-columns`, `ftp-boundary-hint` into `col-athlete`); 1 new board;
no drawn node resized and no master edited.

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at 1024**
(§2 medium 8 columns). The pair splits the content equally with the 32 gap unchanged; the full-width
sync band runs the full 1152 / 992 / 736.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` / `title` box w | 1080 (at x 280) | **920** | **664** |
| `title` ink | 84.69 (w) | unchanged | unchanged |
| `back` (hidden) / `menu-slot` | `264, 10` / `1376, 12` | `264, 10` / **1216, 12** | `264, 10` / **960, 12** |
| `cmp / nav-rail` | `0, 0` 240 × 900 | 240 × 900 unchanged | 240 × 900 unchanged |
| `nav-edge` (rail-local) | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 |
| `settings-columns` (new) | `264, 104` 1152 × 382 | `264, 104` **992** × 382 | `264, 104` **736** × 382 |
| `col-athlete` | `0, 0` 560 × 382 | `0, 0` **480** × 382 | `0, 0` **352** × 382 |
| `col-signals` | `592, 0` 560 × 361 | `512, 0` **480** × 361 | `384, 0` **352** × 361 |
| `section-*` / `rule-*` / `div-*` in columns | 560 | **480** | **352** |
| `cmp / stepper-wide` (FTP / MAX HR) | 560 × 96 (y 45 / 153) | **480** × 96 | **352** × 96 |
| stepper `value-slot` | `52, 20` 456 × 44 | **376** × 44 | **248** × 44 |
| stepper `value` / `unit` box x | 172 / 252 | **132 / 212** | **68 / 148** |
| stepper `btn-minus` / `btn-plus` | `0, 20` / `516, 20` | `0` / **436** | `0` / **308** |
| `ftp-boundary-hint` (col-athlete-local) | `0, 133` 560 × 16 | **480** × 16 | **352** × 16 |
| `row-restore` / `row-hr-zones` / `row-privacy` | 560 × 56 | **480** × 56 | **352** × 56 |
| their `value-block` (maxWidth 200) | `300, 0` 200 | `300, 0` **180** | `300, 0` **52** |
| their `value` ink (single line 16.84 h) | 63.89 / 96.19 / 74.03 w | same, 1 line | **wraps**: 48.84 / 48.84 / 32.84 h |
| `toggle-row` (`sig-*`) | 560 × 56 | **480** × 56 | **352** × 56 |
| toggle `label` box w / max ink | 460 / 126.36 | **380** | **252** |
| toggle `switch-slot` (row-local) | 516 | **436** | **308** |
| `section-sync` / `rule-sync` / `div-sync` | 1152 | **992** | **736** |
| `row-sync` / `cmp / pref-row` | `264, y` 1152 × 56 | **992** × 56 | **736** × 56 |
| their `value-block` | 852 (at x 300) | **692** | **436** |
| their `value` ink (right-aligned, ends at row right) | 58.97 / 78.44 w, end 1416 | same, end **1256** | same, end **1000** |
| their `divider` | 1152 | **992** | **736** |
| `focus-ring · row-sync` | `261, 544` 1158 × 62 | **998** × 62 | **742** × 62 |
| `ring` | 1158 × 62 | **998** × 62 | **742** × 62 |

At every width the ring sits 3 px outside `row-sync` on both sides (261 … 1419 / 1259 / 1003 around
the 264 … 1416 / 1256 / 1000 row); the toggles' switches end flush with the column's right edge and
`row-sync` values end flush with the sync band's right edge (`frame − 24`).

**1440 read-back.** Baseline snapshot of all 158 nodes (frame + 157 descendants; box + `textBounds`
ink) taken before the first write, diffed in later calls after the structural change, after the
transform and again after the clones were deleted: **0 geometry diffs, 0 ink diffs**; the 40
constraint changes on pre-existing nodes (plus the wrapper's own constraint) are the only property
diffs. Frame stays `1440 × 900` at `438, 32508`, `flex = null`, **9 direct children** (was 11: the two
columns moved under `settings-columns`, `ftp-boundary-hint` into `col-athlete`). One new node:
`settings-columns` `264, 104` 1152 × 382 (`fills = []`, `strokes = []`, `clipContent = false`, flex
row, `columnGap 32`, padding 0, `alignItems start`; children at x 0 / 592, y 0, 560 × 382 / 560 × 361).

**Nodes that follow — 102 of the 158 descendants** move at both 1280 and 1024 (same count and same
name family at both widths; path-compared at ±0.02 px against fresh resized clones): header shell 8
(`screen-header`, `bottom-rule`, `title-block`, `title`, `menu-slot`, 3 `dot`); the wrapper 1 and both
columns 2; column content (sections, rules, steppers and their label/bounds/value-slot/value/unit/plus
children, toggles and their labels/switches/knobs, the five pref rows and their `row`/`value-block`/
`value`/`divider`); sync band (3 rules + `section-sync` label); `row-sync`, `cmp / pref-row`, their
value blocks/values/dividers; `focus-ring · row-sync` + `ring`; `ftp-boundary-hint`. The other **56**
keep their drawn box — the **37-node nav-rail subtree** (240 fixed), hidden header nodes (`back`,
`chevron`, `subtitle`), the 4 stepper minus controls (`btn-minus`/`glyph-minus` ×2), and fixed-size
row cells (e.g. `row-restore`'s 300-wide `label-block` with its label and hidden meta/chevron).

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after the
write, measured in calls separate from creation and from the write, then deleted** (`TMP-L07-1280` at
`6000, 32508`, `TMP-L07-1024` at `7600, 32508`, `TMP-L07-1200H` at `9000, 32508`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 159 | 159 | 159 | 159 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 2 | **2** | **2** | **2** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 3 | **3** | **6** | **3** |
| `settings-columns` w | 1152 | **992** | **736** | 1152 |
| `col-athlete` / `col-signals` w | 560 / 560 | **480 / 480** | **352 / 352** | 560 / 560 |
| `row-sync` / `value-block` | 1152 / 852 | **992 / 692** | **736 / 436** | 1152 / 852 |
| `row-restore` / `value-block` | 560 / 200 | **480 / 180** | **352 / 52** | 560 / 200 |
| `row-restore` `value` ink w × h | 63.89 × 16.84 | 63.89 × 16.84 | **51.99 × 48.84** (3 lines) | 63.89 × 16.84 |
| `focus-ring · row-sync` w | 1158 | **998** | **742** | 1158 |
| `cmp / nav-rail` | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |

The 2 visible box out-of-parent nodes are **pre-existing and identical at 1440**:
`cmp / pref-row/void-row/label-block` and `value-block` are 56 high in the 55-high `void-row`
(master-drawn; the four other pref rows have a 56-high `row` and fit). The 3 ink out-of-parent are
pre-existing glyph overshoots in the rail: `rail-device-1…3` (ink 14.3 high in 14-high boxes). At
1024 three more inks cross their parent: the wrapped pref-row values overshoot their 52-wide
`value-block` by **2.62 px** on the right (inside the frame, clipped by the row's `clipContent`).
**Height proof:** at 1440 × 1200 the rail is `topbottom` and its flex column absorbs the height —
**16 nodes** follow: `nav-rail` 240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot`
y 724 → 1024 and its 12 children y +300; the header stays 64 high, both columns and the sync band
keep their drawn y and width (142 unchanged).

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes and copy are frozen):**

- **The three short pref rows are the copy floor of this screen at 1024.** At column 352 the
  `value-block` shrinks to **52** (`fill` with `maxWidth 200`, label-block 300 fixed): `value`'s
  right-aligned text wraps — `8 templates` ink 51.99 × **48.84** (3 lines), `Z1–Z5 · estimated`
  50.23 × **48.84** (3 lines), `2 of 5 granted` 45.04 × **32.84** (2 lines) against 16.84 on one
  line at 1440/1280 — and its ink starts **2.63 px** right of the 52-wide box (`566.63` vs `564`,
  etc.), ending 2.62 px past the row's right edge, clipped by the row's `clipContent`. Vertically the
  3-line ink (`432.78 … 481.62` in the 429 … 485 row) stays inside the 56-high row with 3.4 px
  slack. **0 ink overlaps** between any two visible texts in the frame at any width (global pairwise
  check). A single line needs `300 + 96.19 = 396.19` column (widest value `Z1–Z5 · estimated`, ink
  96.19) → **frame 1112.38** (`264 + 2 × 396.19 + 32 + 24`); at 1280 column 480 / `value-block` 180
  all three fit on one line. §2's "below ~420 the label/control pair collides → wrap to label over
  control" has no stored rule; implemented here only as shrink-and-wrap of the value cell.
- **`pref-row-wide`: the record and the canvas disagree.** §8 records the master as constraints
  (`row` + `divider` left+right, `value` left+right). The live master is **flex**: root column with
  `row` `fill` + `divider` `fill`; inside `row` (flex row) `label-block` 300 `fix` and `value-block`
  852 `fix`; `value`/`chevron` are `absolute` `fix` children of `value-block`; the five copies on L07
  carry local overrides (`value-block` 200 on the three 560 rows, `divider` absolute `fix`, hidden
  `chevron` at the row edge). A plain resize therefore leaves `value-block` and `value` at their drawn
  widths and clips the value once row width < label + value (e.g. 480 < 500), and leaves an
  absolute `divider` at 560/1152. Repaired **on L07 only** (the 5 copies above, master and other
  copies untouched). The other frames built on this master still need the family card.
- **Hidden `subtitle` cannot follow.** `cmp / screen-header/title-block/subtitle` is `visible = false`
  in a flex column; Penpot skips a hidden flex child, so it keeps its drawn 1036 box at 1280/1024
  (box unchanged; at 1024 it ends at 1316, 292 px past the frame edge). It renders nothing (hidden,
  `title-block` `clipContent = false`, header and frame `clipContent = true`); visible overflow 0.
  Same class as L06's hidden `menu-slot`; here the header's `menu-slot` does follow (flex row,
  1376 → 1216 → 960).
- **Hidden `back` / `chevron` stay at the drawn x 264** (left-anchored, header flex child `fix`),
  unchanged at all widths as on L01/L06.
- **Shell masters untouched.** `cmp / screen-header/bottom-rule` and `cmp / nav-rail/nav-edge` still
  read `left`/`top` in the masters and other copies; the two writes are instance overrides on L07
  only. Re-read after the pass: **46 of 51** direct header instances still carry `left` on
  `bottom-rule`, **43 of 48** direct rail instances still `top` on `nav-edge` (each one fewer than
  before this card, i.e. L07 itself). Those frames still clip the header rule and strand the rail
  edge on resize until the shell-family card lands.
- **No bottom bar on this screen**; the only vertical constraint is the rail (`topbottom` + its
  `nav-edge`), so a taller frame moves only the rail subtree.
- **Stepper, toggle and hint copy fit at 1024**: stepper `value-slot` 248 with `value` 68 / `unit`
  148 and `btn-plus` 308 (identical to L06), `label`/`bounds` boxes 352 (ink unchanged); toggle
  `label` box 252 vs max ink 126.36 (slack 125.64), switch 44 wide at the column's right edge;
  `ftp-boundary-hint` box 352 vs ink 186.75.

**Cleanup.** Clones `TMP-L07-1280`, `TMP-L07-1024`, `TMP-L07-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in
a later call: 159 nodes incl. frame, 0 geometry / 0 ink diffs, frame `1440 × 900` at `438, 32508`,
`flex = null`, 9 direct children; L07 carries its 10 interactions; no export files written to
`docs/penpot/exports`.

### `L08 Devices` — frame-level constraints + flex table columns, 1280 and 1024 measured — 2026-12-15

Card `t_10c7f183`. File `V01.1`, page `Page 1`; root `L08 Devices` at `438, 52324`, **1440 × 900**,
`frame.flex` **still `null`** (all 4 direct children constraint- or flex-driven). 163 nodes incl.
frame (unchanged count, **no new node**; 65 text layers, 26 hidden), **9 component-instance roots**
(`cmp / screen-header`, `cmp / nav-rail`, 7 × `device-table-row-wide`). Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; `L08` itself
carries 7 (5 navigate-to, 2 open-overlay); no export; no master edited.

**Mechanism.** The frame stays layout-less. **Constraints** carry the shell, the table frame, the
seven row boxes and every rule; **capped fill columns** in a flex row carry the five table columns.
The body is a hand-built absolute table (`table` at `264, 104`, 1152 wide = rail 240 + 24 on the
left, 24 on the right; rows and dividers are absolute children of a layout-less board), so a frame
flex column would stack and reflow the 4 drawn children — constraints leave every 1440 box
untouched:

- **direct frame children (4 constraint writes)** — `cmp / screen-header` `leftright`;
  `cmp / nav-rail` `topbottom`; `table` `leftright`; `btn-add-device` `right` (right inset **80** =
  16 px before the header's `menu-slot`, which follows the header's 24 px right padding: button
  `1200 → 1040 → 784`, slot `1376 → 1216 → 960`).
- **shell instances (2 writes)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs
  the resize: header `title-block` / `title` 1080 → **920 → 664**, `menu-slot` 1376 → **1216 → 960**;
  rail `spacer` 468 → 768 at height 1200.
- **table (15 constraint writes)** — `table-header`, `div-header`, all 7
  `cmp / device-table-row-wide` rows and the 6 row dividers (`div-cadence`, `div-hr`, `div-control`,
  `div-second`, `div-row-fallback-trainer`, `div-row-fallback-power`) `leftright`. Table width
  1152 → **992 → 736**, content `x 264 … frame − 24` (§2 medium 8 columns).
- **table-header (existing board, 5 `layoutChild` writes; no new node)** — converted from absolute
  to a flex **row** (padding 0, gaps 0, `alignItems start`, order restored to
  `h-category`, `h-device`, `h-connection`, `h-signal`, `h-priority`). `h-category` and `h-device`
  are `fill` with `maxWidth 260` / `300`, `h-connection` is `fill`; `h-signal` stays `fix 220` and
  `h-priority` `fix 72`. At 1152 the caps redistribute to exactly **260 / 300 / 300 / 220 / 72**
  (delta 0); at 992 the three text columns are **233.33** each; at 736 they are **148** each.
- **7 row instances (14 `layoutChild` writes + 7 hidden-`div` constraint writes)** — each row is a
  flex row in the live master (`category` 260 fix, `device` 300 fix, `connection` fill,
  `signal-cell` 220 fix, `priority` 72 fix; `div` and `conn-dot` absolute). The copies got the same
  caps as the header: `category` **`fill` + `maxWidth 260`**, `device` **`fill` + `maxWidth 300`**;
  `connection` was already `fill`. Each row's hidden `div` got `leftright` (master already
  `left+right`; the copy read `left`). Row cells at 1152: **260 / 300 / 300 / 220 / 72**; at 992:
  **233.33 × 3 / 220 / 72**; at 736: **148 × 3 / 220 / 72**. `signal-cell` keeps its fixed 220 with
  the bars and label at drawn offsets; `priority` keeps its fixed 72.
- **Why not the §8 single grower.** §8 records `device-table-row-wide` as constraint-migrated with
  `connection` `left+right` and the trailing cells `right`. The live master is a **flex row** (its
  children carry `layoutChild`), and the 7 copies carry local overrides. With one growing
  `connection` cell the fixed sum 260 + 300 + 220 + 72 = **852** floors the table at 852 →
  **frame 1140**; at 1024 (table 736) `connection` would be −116 and the trailing cells would
  overlap the device column or cross the frame. Capping `category` and `device` at their drawn
  widths reproduces the drawn row exactly at 1152 (cap redistribution gives 260 / 300 / 300), keeps
  §8's wide behaviour above 1152 (caps hold 260 / 300 and `connection` alone absorbs — 780 at
  table 1632), and below 1072 table width shrinks the three text columns together so all five
  columns still fit the 736 table at 1024.

Total: **28 constraint property writes on 28 nodes** (4 frame + 2 shell + 15 table children + 7
hidden row `div` copy overrides) and **19 `layoutChild` writes** (5 header cells + 14 on the 7 row
instances, including 16 `maxWidth` caps); one existing board (`table-header`) gained a flex layout;
no new node, no drawn node resized and no master edited.

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at
1024**. The table columns are 260 / 300 / 300 / 220 / 72 at 1440; 233.33 × 3 / 220 / 72 at 1280;
148 × 3 / 220 / 72 at 1024 — header and rows share the same rule, so every column edge lines up at
every width.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` / `title` box w | 1080 (at x 280) | **920** | **664** |
| `title` ink | 78.33 × 32.06 | unchanged | unchanged |
| hidden `subtitle` box w | 1036 | unchanged | **1036** (ends 1316) |
| `back` (hidden) + `chevron` | `264, 10` | unchanged | unchanged |
| `menu-slot` | `1376, 12` 40 × 40 | **1216**, 12 | **960**, 12 |
| `cmp / nav-rail` | `0, 0` 240 × 900 | unchanged | unchanged |
| `nav-edge` (rail-local) | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 |
| `table` | `264, 104` 1152 × 432 | `264, 104` **992** × 432 | `264, 104` **736** × 432 |
| `table-header` | `0, 0` 1152 × 40 | **992** × 40 | **736** × 40 |
| header cells w | 260 / 300 / 300 / 220 / 72 | **233.33 × 3** / 220 / 72 | **148 × 3** / 220 / 72 |
| header cell ink w (5) | 54.74 / 37.12 / 69.40 / 38.04 / 48.69 | unchanged | unchanged |
| 7 rows `cmp / device-table-row-wide` | `0, 40…376` 1152 × 56 | **992 × 56** | **736 × 56** |
| row `category` | `0, 0` 260 × 56 | **0, 0 233.33** × 56 | **0, 0 148** × 56 |
| row `device` | `260, 0` 300 × 56 | **233.33** × 233.33 | **148** × 148 |
| row `connection` | `560, 0` 300 × 56 | **466.67** × 233.33 | **296** × 148 |
| row `signal-cell` | `860, 0` 220 × 52 | **700**, 0 | **444**, 0 |
| row `priority` | `1080, 0` 72 × 56 | **920**, 0 | **664**, 0 |
| `div-header` + 6 `div-*` | 1152 × 1 | **992 × 1** | **736 × 1** |
| `btn-add-device` | `1200, 12` 160 × 40 | **1040**, 12 | **784**, 12 |
| `btn-add-device/label` ink | 69.94 × 20.04 | unchanged | unchanged |

At every width `btn-add-device` ends 16 px before `menu-slot` (button right edge 1360 / 1200 / 944;
`menu-slot` left 1376 / 1216 / 960), the rows end at `frame − 24` and the columns line up with the
header cells; the 6 row dividers and `div-header` span the table exactly.

**1440 read-back.** Baseline snapshot of all 163 nodes (frame + 162 descendants; box + `textBounds`
ink) taken before the first write, diffed in later calls after the structural change, after the
clones were created and again after they were deleted: **0 geometry diffs, 0 ink diffs**. Frame
stays `1440 × 900` at `438, 52324`, `flex = null`, **4 direct children** (unchanged). No new node;
`table-header` keeps its 5 children and gains a flex row; 28 constraint property diffs on 28 nodes
are the only property changes on pre-existing nodes (21 constraint writes + 7 hidden row `div`
overrides). 9 instance roots, 0 interactions added.

**Nodes that follow — 115 of the 162 descendants** (plus the frame itself) move at both 1280 and
1024, the same set at both widths (0 symmetric difference, path-compared at ±0.02 px against fresh
resized clones): header shell 8 (`screen-header`, `bottom-rule`, `title-block`, `title`,
`menu-slot`, 3 `dot`); button 2 (`btn-add-device`, `label`); table 1; table-header + its 5 cells 6;
divider lines 7 (`div-header` + the 6 `div-*`); rows 91 (7 row instances + per row 12 descendants:
hidden `div`, `category`, `device`, `connection`, `signal-cell`, hidden `signal-word`, `signal` +
3 bars, `signal-label`, `priority`). The other **47** keep their drawn box: the **37-node nav-rail
subtree** (240 fixed, items top-anchored), hidden header `back` + `chevron` + `subtitle`, and 7
hidden row `conn-dot` (absolute fix at row-local x 560).

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after
the write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L08-1280` at `6000, 52324`, `TMP-L08-1024` at `7600, 52324`, `TMP-L08-1200H` at
`9000, 52324`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 163 | 163 | 163 | 163 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 7 | **7** | **7** | **7** |
| box outside parent (incl. hidden) | 14 | **15** | **15** | **14** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 3 | **3** | **3** | **3** |
| text ink overlaps (pairwise) | 0 | **0** | **0** | **0** |
| `table` w | 1152 | **992** | **736** | 1152 |
| columns w | 260/300/300/220/72 | **233.33×3**/220/72 | **148×3**/220/72 | 260/300/300/220/72 |
| row `device` cell ink (widest row) | 190.81 × 20.04 | 190.81 × 20.04 | **101.02 × 38.04** (2 lines) | 190.81 × 20.04 |
| `btn-add-device` x | 1200 | **1040** | **784** | 1200 |
| `cmp / nav-rail` | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |

The 7 visible box out-of-parent nodes are **pre-existing and identical at 1440**: `signal-label`
is a 56-high text box inside the 52-high `signal-cell` (master-drawn, seven rows). The 14
out-of-parent boxes including hidden are those seven plus the seven hidden `signal-word` (220 × 56
in 220 × 52). At 1280/1024 one hidden box adds: `cmp / screen-header/title-block/subtitle` (1036
wide in the 920 / 664 `title-block`). The 3 ink out-of-parent are pre-existing glyph overshoots in
the rail: `rail-device-1…3` (ink 14.25 high in 14-high boxes). **Height proof:** at 1440 × 1200 the
rail is `topbottom` and its flex column absorbs the height — **17 nodes incl. frame** follow:
`nav-rail` 240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot` y 724 → 1024 and its 12
children y +300; the header stays 64 high, table and both columns keep drawn y / width / height
(146 unchanged).

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes and copy are
frozen):**

- **`device-table-row-wide` is recorded as constraints, but the live master is flex.** §8 records
  `connection` `left+right`, `signal*` / `priority` `right`. The live master is a flex **row**:
  `category` 260 `fix`, `device` 300 `fix`, `connection` `fill`, `signal-cell` 220 `fix`,
  `priority` 72 `fix`, with `div` and `conn-dot` absolute `fix`; the copies carry local
  overrides. A plain resize left `category` / `device` at their drawn widths, which clips once the
  row is narrower than 500 and pushes the trailing cells out below 852 (frame floor 1140). Repaired
  **on L08 only** (the 7 copies: `category` `fill` + `maxWidth 260`, `device` `fill` +
  `maxWidth 300`, hidden `div` `leftright`); master and other copies untouched — the other rows on
  other frames still need the family card.
- **`Fallback power measurement` is the copy floor of the table at 1024.** At the 148-wide DEVICE
  column the widest device string (ink 190.81 wide at 15/600, one line at 1440/1280) wraps to two
  lines — ink **101.02 × 38.04** in the 56-high row (vertically centred, inside the row, 0 ink
  overlaps). The other six device strings fit on one line (max 100.98). Single-line floor for that
  cell: column 190.81 → since below table 1072 all three text columns share the width equally,
  table 3 × 190.81 + 292 = **864.43** → **frame 1152.43** (at 1280 the columns are 233.33, slack
  42.52). Each row keeps its fixed 56 height and 20.04 line height.
- **Hidden `subtitle` cannot follow.** `cmp / screen-header/title-block/subtitle` is
  `visible = false` in a flex column; Penpot skips a hidden flex child, so it keeps its drawn 1036
  box at 1280/1024 (box unchanged; at 1024 it ends at 1316, 292 px past the frame edge). It renders
  nothing (hidden, `title-block` `clipContent = false`, header and frame `clipContent = true`);
  visible overflow 0. Same class as L06's hidden `menu-slot` and L07's hidden `subtitle`.
- **Hidden `back` / `chevron` stay at the drawn x 264** (left-anchored, header flex child `fix`),
  unchanged at all widths as on L01 / L06 / L07.
- **`signal-cell` keeps its drawn internal layout.** `signal-word` is hidden (220 × 56 in the
  220 × 52 cell) and `signal-label` is a 56-high text box in the 52-high cell at every width
  (master-drawn, present at 1440 too); ink fits inside the cell and row, box-out-of-parent count 7
  at all widths. The hidden `conn-dot` stays at row-local x 560 (inside the 736 row at 1024).
- **Shell masters untouched.** `cmp / screen-header/bottom-rule` and `cmp / nav-rail/nav-edge` still
  read `left` / `top` in the masters and other copies; the two writes are instance overrides on L08
  only. Re-read after the pass: **45 of 51** header instances still carry `left` on `bottom-rule`,
  **42 of 48** rail instances still `top` on `nav-edge` (each one fewer than before this card,
  i.e. L08 itself). Those frames still clip the header rule and strand the rail edge on resize
  until the shell-family card lands.
- **No bottom bar on this screen**; the only vertical constraint is the rail (`topbottom` + its
  `nav-edge`), so a taller frame moves only the rail subtree.

**Cleanup.** Clones `TMP-L08-1280`, `TMP-L08-1024`, `TMP-L08-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in
a later call: 163 nodes incl. frame, 0 geometry / 0 ink diffs, frame `1440 × 900` at `438, 52324`,
`flex = null`, 4 direct children, 9 instance roots; L08 carries its 7 interactions; no export files
written to `docs/penpot/exports`.

### `L08 Devices` — Live column + Value-types strip (ISSUE-238), measured in Chromium — 2026-12-21

Card `t_ac1976e8` (UI/UX follow-up to the #238 review). Penpot is off (2026-12-20), so this section
is a **code measurement** of the built screen in Chromium (Playwright harness, `?route=devices`),
not a Penpot read-back; the 2026-12-15 section above stays as the frozen-frame record and is not
rewritten. **Three drawn-doc deviations, as decided in the #238 review (E7):**

- **A sixth table column `Live`** between `Device` and `Connection`: the values a device currently
  supplies (`205 W · 88 rpm`, `218 W`, `142 bpm`), `—` for a stale metric at its place and one `—`
  for a device that is not connected. Fixed **152 px**; `Signal` 220 and `Priority` 72 stay fixed;
  `Category` / `Device` are `fill` capped at **216 / 252**, `Connection` takes the remainder.
- **`Value types` strip** between the regulation sentence and the table/panel layout: a
  `sb-section-label` and a 5-column grid (`repeat(5, minmax(0, 1fr))`, gap 16 px) of tiles in the
  L04 stat-card recipe (`bg-surface`, 1 px `border-surface`, 8 px radius, 16 px inset, 128 px
  min-height, value `type.metric.medium` 32/600). The 128 px floor holds all four rows (label /
  figure / source / optional secondary or stale marker), so a value turning stale never grows the
  tile. Target sits last.
- **`LIVE` block** in the detail panel directly under the panel head (one row per metric, label left
  / value right), only for a connected device (`ready` / `degraded`) with at least one metric.

**Measured column widths (header cells, Chromium, 2026-12-21).** The review's derived sketch printed
`216 / 252 / 240` at 1152; flexbox's iterative cap rule freezes `Category` at 216 and then splits
the remaining 492 px equally between `Device` and `Connection` (246 / 246, under the 252 cap) — the
measured values are the ones the tests and CSS pin:

| window | table | Category | Device | Live | Connection | Signal | Priority |
|---|---|---|---|---|---|---|---|
| 1200 | 1088 | 215 | 215 | 152 | 215 | 220 | 72 |
| 1280 / 1440 / 1920 | 1152 | 216 | 246 | 152 | 246 | 220 | 72 |
| 1440, panel open | 808 | 121 | 121 | 152 | 121 | 220 | 72 |

Strip tiles: 218 × 130 px at 1440 (`default` set and `devices-stale`, identical when a value turns
stale), 218 × 128 px (`devices-fault`); strip block 158 / 158 / 156 px high. Table rows stay 56 px
at every width with the panel closed; with the panel open at 1440 the device name wraps and the
selected row measures 58 px (no clipping).
`assertLayout` (no horizontal overflow, 0 clipped text, no control under 44 px) passes at
1200 / 1280 / 1440 / 1920 and at the forced-wide 1024, on `default`, `devices-stale`,
`devices-fault` and `devices-empty`.

### `L09 Notice rail` — frame-level constraints + a transparent plot box and cell wrappers, 1280 and 1024 measured — 2026-12-15

Card `t_030413ae`. File `V01.1`, page `Page 1`; root `L09 Notice rail` at `438, 21936`,
**1440 × 900**, `frame.flex` **still `null`** (all 9 direct children constraint- or flex-driven).
179 nodes incl. frame (167 before this pass + **12 new transparent boards**; 87 text layers, 0
hidden), **8 component-instance roots** (`cmp / ride-topbar`, `cmp / stat-power`, `cmp /
stat-target`, `cmp / stat-trio`, `interval-queue/cmp / current`, `graph/rail/notice-row · warning`,
`cmp / overview`, `bottom-bar/cmp / segmented`). Page **170 roots**, **625 interactions** (506 navigate-to / 85
open-overlay / 34 close-overlay), **0 dangling**; `L09` itself carries 2 navigate-to; no export; no
master edited.

**Mechanism.** The frame stays layout-less. **Constraints** carry the shell, the chart column, the
notice rail, the overview, the session strip and the bottom bar; the two existing flex masters
(`ride-topbar` row, `notice-row` row) absorb their own interiors. This is the L03 Ride shell with
one notice band instead of the window controls: a fixed 360 stats column at x 32, the right column
`x 424 … frame − 32` (984 → 824 → 568), a 1440 × 64 topbar and a 1440 × 88 bottom bar. A frame flex
column would stack the 9 drawn children and reflow every box, so **constraints** are the mechanism
that leaves every 1440 geometry untouched; three kinds of **transparent wrapper boards** carry the
parts a constraint alone cannot express (the chart plot box, the x-label slots, the session cells):

- **direct frame children (5 nodes, 6 writes)** — `cmp / ride-topbar`, `graph`, `cmp / overview`,
  `session`, `bottom-bar` `leftright`; `bottom-bar` `bottom` (vertical). `cmp / stat-power`,
  `stat-target`, `stat-trio` and `interval-queue` stay `left/top` (fixed 360 column, never
  resizes).
- **ride-topbar instance (3 writes)** — `bottom-rule` `leftright`; `cmp / scale-stepper` `right`
  (inset 24); `name-block/name` `leftright`. The topbar is a flex row with `name-block` `fill`, so
  name 1116 → **956 → 700**, stepper x 1226 → **1066 → 810** (gap name-block → stepper 26 at every
  width).
- **bottom-bar (3 writes)** — `top-border` `leftright`; `device-chips` `right` (inset 216);
  `cmp / segmented` `right` (inset 24); `pause` stays left 32. Chips x 920 → **760 → 504**,
  segmented x 1240 → **1080 → 824** (16 px gap chips → segmented at every width). No `next-block`
  on this frame, so the L03 1024 box collision between `next-block` and `device-chips` does not
  exist here.
- **graph — new transparent `plot` board at graph-local `64, 78`, 832 × 379, `leftright` right
  inset 88** (`fills = []`, `strokes = []`, `clipContent = false`, inserted at graph index 0):
  width 832 → **672 → 416**. Inside it the 9 `grid-*` are `leftright` (width = plot width), the 17
  data shapes are `scale` (`block-fill-1…7`, `block-line-1…6`, `plan-profile`, `cursor`,
  `trace-power`, `trace-hr`) and six transparent `xlabel-slot-0…5` boards are `scale` (see below).
  Outside the plot: `tick-0…400` and `axis-power-unit` stay `left`; the eight `hrtick-60…200` and
  `axis-hr-unit` are `right` (inset 8) → x 1328 → **1168 → 912**; `rail` and `rail-rule`
  `leftright` → 984 → **824 → 568**.
- **xlabel slots — 6 new transparent boards inside `plot`** at plot-local x `-83 / 83 / 250 /
  416.2 / 582.6 / 749`, y 365, **166 × 14**, `fills = []`, `strokes = []`, `clipContent = false`,
  `scale`. Each holds one existing `xlabel-0…5` at slot-local `67, 0`, box 32 × 14, constraint
  `center`. At 1280 the slot is 134.08 wide, at 1024 it is 83 wide (> 32), so the 11 px label stays
  one line (ink height 14.24 at every width) and its centre lands on the scaled tick; under bare
  `scale` the 32-wide box would shrink to 16 at 1024 and the 24.58 ink would wrap to two lines (the
  L03 iteration finding, applied here from the start). Ink x starts at 1440 `478.44 / 641.71 /
  808.71 / 974.91 / 1141.31 / 1307.71`; at 1280 `478.44 / 609.79 / 744.67 / 878.91 / 1013.31 /
  1147.71`; at 1024 `478.44 / 558.71 / 642.21 / 725.31 / 808.51 / 891.71` — widest gap at 1024 is
  58.52 px, above the chart law's 48 px floor.
- **notice rail — 4 writes on the existing rail subtree** — `rail` and `rail-rule` `leftright`;
  `notice-row · warning` (flex row instance, padding 5/0/5/24) `leftright` with left 12 and right
  inset 232 → width 740 → **580 → 324**, its `text-block` `fill` 716 → **556 → 300** (label/cause
  fill inside it); `action-pause` `right` (inset 116) → x 1196 → **1036 → 780**, keeping the drawn
  **20 px gap** to the notice row at every width (row right 1176 / 1016 / 760). Label `Stale ·
  18 s` (ink 54.43 × 16.02) and cause `last sample 18 s ago` (ink 91.85 × 14.24) stay one line in
  the 300-wide text block at 1024; `state-hit` (absolute 44 × 44), `state-dot` (8 × 8) and
  `action-pause/label` keep their drawn offsets.
- **overview instance (15 writes)** — `block-0…6`, `ov-label-0…6`, `position` all `scale`.
- **session — 5 new transparent `session-cell-0…4` boards at session-local x `0 / 197 / 394 /
  591 / 788`, y 0, 196 × 64, `fills = []`, `strokes = []`, `clipContent = false`, `scale`**;
  inside each cell the `-label` and `-value` are `leftright` (box 196 → 164.13 → 113.14) and the
  `-unit` (cells 1–4, no unit on cell 0) stays `left`, so the unit keeps its drawn offset after
  the value ink: gap **3.27 / 4.27 / 3.18 / 2.89 px** at every width. Why the wrapper: with all
  14 cells on bare `scale` (the L03 approach) the unit x scaled with the cell (cell-4 unit offset
  61 → 51.13 → 35.2) while the glyph ink stayed 21.07 wide, so the unit ink overlapped the value
  ink by **7.03 px at 1280 and 21.07 px at 1024** (`12:30` + `min`); the wrapper moves the cell
  box and keeps the offset. `cell-0…4-label` ink max 64.39 and `-value` ink max 58.11 fit the
  113.14-wide cell at 1024; the four unit boxes (60 wide, left anchored at x 29–61) stay fully
  inside their wrapper at 1280 and 1440; at 1024 `session-cell-4/cell-4-unit`'s **box** overhangs
  its 113.14 wrapper by 7.86 px (ends 121) while its ink ends 82.07, inside — box only, reported
  below.

Total: **82 constraint property changes on 81 pre-existing nodes** (5 direct, 3 topbar, 3
bottom-bar, 45 graph subtree, 15 overview, 10 session label/value) + **12 new transparent boards**
with their own constraints (`plot` `leftright`, 6 `xlabel-slot-*` `scale`, 5 `session-cell-*`
`scale`); no drawn node resized and no master edited. (The four units were first written `scale`
with the rest of the session and then put back to `left` inside their cell wrappers — the net
change is left/left, i.e. not a constraint diff.)

**Columns.** Stats column 360 at x 32 fixed; content `x 424 … frame − 32`: **984 / 824 / 568**;
plot `64…896` → **672 wide** at 1280 → **416 wide** at 1024, with the 72 px HR gutter (`hrtick`
right inset 8, 8 px gap to the plot: plot right 896 / 736 / 480 → hrtick x 904 / 744 / 488 local).

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (topbar-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink | 202.71 × 32.06 | unchanged | unchanged |
| `exit` (topbar-local) | `24, 10` 44 × 44 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88/232/316/436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | `64, 78` 832 × 379 | `64, 78` **672** × 379 | `64, 78` **416** × 379 |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672** × 1 | **416** × 1 |
| `block-fill-1` / `block-fill-7` | 166 / 67 wide | **134.08 / 54.12** | **83 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` (plot-local) | `0, 173.85` 832 × 90.9 | **672** × 90.9 | **416** × 90.9 |
| `trace-power` / `trace-hr` | 832 × 353 | **672 × 353** | **416 × 353** |
| `xlabel-slot-0` / `slot-5` (plot-local) | `-83, 365` / `749, 365` 166 × 14 | **`-67.04` / `604.96`** 134.08 × 14 | **`-41.5` / `374.5`** 83 × 14 |
| `xlabel-0…5` ink x starts | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · 609.79 · 744.67 · 878.91 · 1013.31 · 1147.71 | 478.44 · 558.71 · 642.21 · 725.31 · 808.51 · 891.71 |
| `tick-0…400` / `axis-power-unit` | `0, y` 56 × 14 / `64, 58` 60 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` | `904, y` 72 × 14 | **744** | **488** |
| `rail` / `rail-rule` (graph-local) | 984 / 984 | **824 / 824** | **568 / 568** |
| `notice-row · warning` | `436, 94` 740 × 44 | `436, 94` **580** × 44 | `436, 94` **324** × 44 |
| `text-block` (row-local 24, 5) | 716 × 34 | **556** × 34 | **300** × 34 |
| `label` / `cause` ink | 54.43 × 16.02 / 91.85 × 14.24 | unchanged | unchanged |
| `action-pause` | `1196, 100` 96 × 32 | **1036**, 100 | **780**, 100 |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` / `block-6` | 196.8 / 59.04 / 78.72 | **164.8 / 49.44 / 65.92** | **113.6 / 34.08 / 45.44** |
| `position` x / w | `1161` / 2 | **`1041.16`** / 1.67 | **`849.42`** / 1.15 |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `session-cell-0…4` | x 0/197/394/591/788 196 wide | **x 0/164.97/329.93/494.9/659.87, 164.13 wide** | **x 0/113.72/227.43/341.15/454.86, 113.14 wide** |
| `cell-4-unit` ink gap after `cell-4-value` | 2.89 | **2.89** | **2.89** |
| `bottom-bar` | `0, 812` 1440 × 88 | `0, 812` **1280** × 88 | `0, 812` **1024** × 88 |
| `top-border` (bottom-bar-local) | 1440 × 1 | **1280** × 1 | **1024** × 1 |
| `pause` | `32, 20` 168 × 48 | unchanged | unchanged |
| `device-chips` / `cmp / segmented` | `920` 304 / `1240` 176 | **`760` / `1080`** | **`504` / `824`** |

(`session-cell-*` x in the table is session-local; frame x = 424 + those values.)

**1440 read-back.** Baseline snapshot of all 167 nodes incl. frame (box + `textBounds` ink) taken
before the first write, diffed in later calls after the constraint pass, after the plot wrappers,
after the session wrappers, after the clones were created and again after they were deleted:
**0 geometry diffs, 0 ink diffs**. Frame stays `1440 × 900` at `438, 21936`, `flex = null`, 9
direct children. **12 new nodes**, all transparent boards (`fills = []`, `strokes = []`,
`clipContent = false`): `plot` at graph-local `64, 78` 832 × 379; `xlabel-slot-0…5` at plot-local
`-83 / 83 / 250 / 416.2 / 582.6 / 749, 365`, 166 × 14; `session-cell-0…4` at session-local
`0 / 197 / 394 / 591 / 788, 0`, 196 × 64. No drawn node resized; no master edited; 0 interactions
added.

**Nodes that follow — 119 of the 178 descendants (incl. the 12 new boards) move at both 1280 and
1024, the same set at both widths (0 symmetric difference, path-compared at ±0.02 px against fresh
resized clones)**: topbar 13 (`ride-topbar`, `bottom-rule`, `name-block`, `name`, `scale-stepper`
and its 8 children); graph 56 (`graph`, `plot`, 7 fills, 9 grids, 6 block-lines, `plan-profile`, 6
xlabel slots, `xlabel-1…5`, `cursor`, `trace-power`, `trace-hr`, 8 hrtick + `axis-hr-unit`,
`rail` + `rail-rule`, `notice-row` + `text-block` + `label` + `cause`, `action-pause` + `label`);
overview 16 (instance + 15 children); session 20 (`session`, 5 session-cell boards, 14 cell
texts); bottom-bar 14 (`bottom-bar`, `top-border`, `device-chips` + 6 children, `segmented` +
`opt-erg`/`opt-sim` + their two `Text`). Of the **166 pre-existing descendants, 107 move and 59
keep their drawn box**: the fixed 360 stats column + `interval-queue` (42 nodes), `exit` +
`exit-glyph` (2), `pause` + `label` (2), `tick-0…400` + `axis-power-unit` (10), `state-hit` +
`state-dot` (2), and `xlabel-0` (1 — its slot scales, the label stays centered on the plot's left
edge, box x 472 at every width, as on L03).

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after
the final write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L09-1280` at `6000, 21936`, `TMP-L09-1024` at `7600, 21936`, `TMP-L09-1200H` at `9000,
21936`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| nodes measured | 179 | 179 | 179 | 179 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 3 | **3** | **4** | **3** |
| box outside parent (incl. hidden) | 3 | **3** | **4** | **3** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 9 | **9** | **9** | **9** |
| text ink overlaps (pairwise) | 1 | **1** | **1** | **1** |
| `graph` / `plot` width | 984 / 832 | **824 / 672** | **568 / 416** | 984 / 832 |
| `notice-row` / `text-block` w | 740 / 716 | **580 / 556** | **324 / 300** | 740 / 716 |
| `notice-row` label / cause ink h | 16.02 / 14.24 | 16.02 / 14.24 | 16.02 / 14.24 | 16.02 / 14.24 |
| `action-pause` x | 1196 | **1036** | **780** | 1196 |
| session cell w | 196 | **164.13** | **113.14** | 196 |
| unit ink gap (cells 1–4) | 3.27 / 4.27 / 3.18 / 2.89 | same | same | same |
| `bottom-bar` y | 812 | 812 | 812 | **1112** (bottom inset 0) |

The 3 box overhangs present at every width are: the **pre-existing**
`interval-queue/cmp / current/main-row/name-block/current-sub` (18-high box at y 24 inside a
40-high `name-block`, +2 px, unchanged from 1440) and the two **transparent** `xlabel-slot-0` and
`xlabel-slot-5` boards centered on the plot edges (166 wide overhanging 83 at 1440 → 67.04 at 1280
→ 41.5 at 1024; slots stay inside `graph` at every width: slot-5 right edge 1403 / 1227.04 / 945.5
against graph right 1408 / 1248 / 992) — both clip-free wrappers that paint nothing. The fourth
at 1024 is the box-only overhang `session-cell-4/cell-4-unit` noted above. The 9 ink-out-of-parent
nodes are identical at 1440 and every clone: `scale-stepper/label`, `current-sub`, the six
`xlabel-0…5` labels (ink rises 0.22 px above the slot box; slot `clipContent = false`) and
`notice-row · warning/text-block/label` (ink 0.21 px above the flex text-block top). The one
pairwise ink overlap is **pre-existing at 1440 and identical at every width**: `graph/hrtick-200`
and `graph/axis-hr-unit` overlap by 16.39 × 1.24 px (adjacent tick boxes, glyph overshoot); no new
ink collision is introduced, and no text wraps at 1280 or 1024 (all ink widths and heights equal
to 1440; `scale-stepper/glyph-minus` `−` reads 30.58 high instead of 36.90 in the clones at the
same 5.80 width, centred in its 44 × 44 box — a fallback-glyph metric, not a wrap; the source
re-reads 36.90/19.75). **Height proof:** at 1440 × 1200 only the bar subtree follows (**16
nodes**): `bottom-bar` y 812 → 1112, `top-border` y 812 → 1112, `pause` + `label` y 832 → 1132,
`device-chips` y 840 → 1140 + its 6 children, `segmented` y 836 → 1136 + `opt-erg`/`opt-sim` +
their two `Text`; every other box keeps its drawn y. No nav rail on this screen; the only vertical
constraint is `bottom-bar` `bottom`.

**Findings (pre-existing or left open, not fixed here — 1440 boxes and copy are frozen):**

- **L03's session cells keep the bare `scale` that L09 had to wrap.** The L09 first pass set all
  14 session texts `scale`; at 1280 the unit `min` ink started at 1134.95 and `12:30` ink ended at
  1141.98 (overlap 7.03 px), at 1024 unit ink 914.07…935.14 against value ink 878.86…936.97
  (overlap 21.07 px — the whole unit string inside the number). L09's 5 `session-cell-*` wrappers
  fix that. `L03 Ride`'s live session carries the same 14 texts `scale` (verified: source values
  and offsets identical, ink 58.11 / 21.07); at its recorded 1024 boxes (session-local
  `cell-4-value` x 454.9, `cell-4-unit` x 490.1) its unit ink 490.1…511.17 overlaps value ink
  454.9…513.01 by 21.07 px as well. Not changed here — the L03 section's "fit the 113.1-wide
  cell" only checked against the cell, not the value/unit pair.
- **Bottom bar sits flush at y 812 → bottom inset 0**, drawn geometry like L03 (the taller clone
  keeps the bar at 1112, inset 0, not the 16 px phone inset); no box was moved at 1440.
- **No hidden children on this frame** (0 hidden), so none of the L06–L08 hidden-subtitle cases
  arises; `state-hit` and `state-dot` are visible and fixed-left inside the notice row.
- **Masters untouched.** `cmp / ride-topbar`, `cmp / notice-row`, `cmp / overview`, `cmp /
  segmented`, `cmp / current`, `cmp / stat-*` masters still carry their original `left` constraints
  on the children touched here; the 82 writes are instance/frame overrides on L09 only. Other
  frames using these instances still need the same overrides until the family card lands.
- **Action-sim slot absent.** `laptop-screens.md` describes two 96 × 32 slots (`Pause` at 772,
  `Sim` at 876); the live rail has only `action-pause` (rail-local x 772, frame x 1196, 96 × 32)
  and no `action-sim`, with 116 px between `action-pause` and the rail's right edge at 1440. Not
  added or moved here.
- **`notice-row` internals keep their drawn offsets**: `state-hit` 44 × 44 at row-local `0, 0`,
  `state-dot` 8 × 8 at `8, 18`, `text-block` at `24, 5` in the flex row — nothing inside the
  master instance was edited.

**Cleanup.** Clones `TMP-L09-1280`, `TMP-L09-1024`, `TMP-L09-1200H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in
a later call: 179 nodes incl. frame, 0 geometry / 0 ink diffs, frame `1440 × 900` at `438, 21936`,
`flex = null`, 9 direct children, 8 instance roots; L09 carries its 2 navigate-to interactions; no
export files written to `docs/penpot/exports`.

### `L10 Sync` — frame-level constraints + capped fill text in queue rows, 1280 and 1024 measured — 2026-12-15

Card `t_f4b68c00`. File `V01.1`, page `Page 1`; root `L10 Sync` at `438, 54268`, **1440 × 1172**,
`frame.flex` **still `null`** (all 33 direct children constraint- or flex-driven). 181 nodes incl.
frame (unchanged count, **no new node**; 71 text layers, 26 hidden, 16 hidden texts), **18
component-instance roots** (`cmp / screen-header`, `cmp / nav-rail`, 4 × `toggle-row` (`row-metadata`,
`row-workout-download`, `row-workout-library`, `row-ride-upload`), 5 × `queue-row`
(`row-metadata-q`, `row-download-q`, `row-library-q`, `row-upload-q`, `row-import-q`),
`segmented-3` (`seg-athlete`), `button-secondary` (`sync-now`), 4 × `pref-row-wide`
(`dest-intervals`, `dest-strava`, `dest-garmin`, `field-map`), `focus-ring` (`focus-ring ·
field-map`)). Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**; `L10` itself carries 8 (7 navigate-to, 1 open-overlay); no export; no
master edited.

**Mechanism.** The frame stays layout-less. **Constraints** carry the shell and every row, rule and
overlay root; the row families already carry live flex layouts (`screen-header`, `nav-rail`,
`queue-row`, `pref-row-wide`, `focus-ring`) or migrated constraint children (`toggle-row`), so **no
transparent wrapper board is needed**. The body is a hand-built absolute page of 33 direct children
(header at 0, 0, rail 240 × 1116, content column `x 264 … frame − 24`, 1172 high with the actions
docked at the bottom), so a frame flex column would stack and reflow all 33 drawn children —
constraints leave every 1440 box untouched. Nothing is split into new boards: the page stays 181
nodes.

- **direct frame children (32 nodes, 34 constraint writes)** — 28 `leftright`: `cmp / screen-header`,
  the five overlines (`overline-sync`, `overline-queue`, `overline-athlete`, `overline-fields`,
  `overline-category`), the four `toggle-row` rows (`row-metadata`, `row-workout-download`,
  `row-workout-library`, `row-ride-upload`), the four toggle dividers (`div-metadata`,
  `div-workout-download`, `div-workout-library`, `div-ride-upload`), the five `queue-row` rows, the
  four `div-queue` dividers, the four `pref-row-wide` rows (`dest-intervals`, `dest-strava`,
  `dest-garmin`, `field-map`) and `focus-ring · field-map`; `action-disconnect` and `sync-now`
  `right` (right inset 24) **and `bottom`** (insets 16 and 72); `audit-link` `bottom` (inset 92);
  `cmp / nav-rail` `topbottom` (vertical only, 240 fixed, bottom inset 56 kept). `seg-athlete` keeps
  `left`/`top` (fixed 300 × 40 control, ends at frame x 564 even at 1024).
- **shell instances (2 writes)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs the
  resize: header `title-block` / `title` 1036 → **876 → 620** (back 44 + 16 margins + menu-slot 40
  inside the 264/24 padding), `menu-slot` 1376 → **1216 → 960**; rail `spacer` 684 → **812** and
  `rail-foot` y 940 → **1068** at height 1300.
- **toggle-row ×4 (no interior write)** — the live copies already carry the §8 rule (`label`
  `leftright`, `meta` `left`, `state`/`switch-slot` `right`), so the row root's `leftright` is
  enough: label 1000 → **840 → 584** (ink `Metadata …` 153.44 fits), switch-slot 1108 → **948 →
  692** (flush to column right), hidden `state` 940 → **780 → 524**, hidden `meta` stays left 700
  (inside the 736 row at 1024).
- **queue-row ×5 (7 constraint writes + 20 `layoutChild` writes on 10 nodes: 10 fill + 10 caps)** —
  `row` is a flex
  row: `text-block` `fill`, `cmp / sync-state-chip` `fix` + `leftMargin 132`, `divider` absolute.
  Each hidden `divider` gets `leftright` (5 writes, 1152 → 992 → 736); the chip root gets `right`
  on the two copies that still read `left` (`row-download-q`, `row-upload-q`, 2 writes) — matching
  §8's "chip right" and the other three. The two text children of `text-block` are flex `fix`
  children of a flex **column**, so they do not follow a shrinking column by themselves (at 1024
  `text-block` is 484 while label keeps 700 and meta keeps 900, overflowing their parent box). Each
  label gets `horizontalSizing = fill` + `maxWidth 700` and each meta `fill` + `maxWidth 900` (10
  `fill`, 10 caps): at 1440 the caps reproduce the drawn **700 / 900** exactly (delta 0), at 1280
  the column is 740 so label stays capped at 700 and meta is **740**, at 1024 both are **484**.
  `text-block` 900 → **740 → 484**, chip x 1032 → **872 → 616** (flush right), left-aligned ink
  unchanged at x 264.
- **pref-row-wide ×4 (12 writes)** — the live master is the flex column L07 found: `row` is already
  `fill` in the column, but each copy's `value-block` is `fix` 852 inside the flex `row` (so the row
  would overflow once narrower than 1152). Each `value-block` gets `horizontalSizing = fill`
  (852 → **692 → 436** = row − 300 label-block), the absolute `value` text gets `leftright`
  (width 852 → **692 → 436**, right-aligned ink ends flush at the content edge 1416 → **1256 →
  1000**), and the absolute `divider` gets `leftright` (1152 → **992 → 736**). `label-block` stays
  fixed 300; hidden `chevron` stays at its drawn absolute offset (see findings).
- **focus-ring · field-map (1 write on the root)** — `leftright` at x 261 with insets 261 / 21
  (1158 → **998 → 742**); its `ring` is already `fill`/`fill` in the ring master's flex row, so the
  3 px halo stays around `field-map` (264 … 1256 / 1000).
- **segmented / buttons (no interior write)** — `seg-athlete` keeps its 300 box (flex row of three
  `fill` options); `sync-now` and `action-disconnect` keep 200 × 40 with their fixed 200-wide
  labels (ink 53.50 / 151.24) — only the roots move with the right edge.

Total: **51 constraint property writes on 49 pre-existing nodes** (46 horizontal + 5 vertical) and
**24 `layoutChild` writes on 14 pre-existing nodes** (14 `horizontalSizing = fill` + 10 `maxWidth`
caps) = **75 property changes on 63 distinct nodes**; no new node, no drawn node resized and no
master edited.

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at
1024**. Queue rows keep a 132 px gap between the text block and the right-flush chip; the pref rows
keep a fixed 300 label block and a value cell that ends flush with the content edge.

| block | 1440 (drawn) | 1280 × 1172 | 1024 × 1172 |
|---|---|---|---|
| frame | 1440 × 1172 | 1280 × 1172 | 1024 × 1172 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `title-block` / `title` box w | 1036 (at x 324) | **876** | **620** |
| `title` / `subtitle` ink | 49.46 × 32.06 / 107.35 × 16.84 | unchanged | unchanged |
| `back` + `chevron` (header-local x) | 264 | unchanged | unchanged |
| `menu-slot` (header-local) | `1376, 12` 40 × 40 | **`1216`**, 12 | **`960`**, 12 |
| `cmp / nav-rail` / `nav-edge` | 240 × 1116 / 1 × 1116 | unchanged | unchanged |
| `overline-*` box w (5) | 1152 | **992** | **736** |
| `toggle-row` rows ×4 | `264, y` 1152 × 56 | **992** × 56 | **736** × 56 |
| toggle `label` box w | 1000 | **840** | **584** |
| toggle `switch-slot` (row-local x) | 1108 | **948** | **692** |
| toggle hidden `state` (row-local x) | 940 | **780** | **524** |
| `div-metadata` … `div-ride-upload` (4) | 1152 × 1 | **992 × 1** | **736 × 1** |
| `action-disconnect` | `1216, 1116` 200 × 40 | **`1056`**, 1116 | **`800`**, 1116 |
| `action-disconnect/label` ink x | 1240.38 | **1080.38** | **824.38** |
| `audit-link` | `264, 1060` 240 × 20 | unchanged | unchanged |
| `sync-now` | `1216, 1060` 200 × 40 | **`1056`**, 1060 | **`800`**, 1060 |
| `sync-now/label` ink x | 1289.25 | **1129.25** | **873.25** |
| `queue-row` rows ×5 | `264, 672/728/784/840/896` 1152 × 56 | **992** × 56 | **736** × 56 |
| queue `text-block` (row-local) | `0, 8` 900 × 40 | **740** × 40 | **484** × 40 |
| queue `label` / `meta` box w | 700 / 900 | **700 / 740** | **484 / 484** |
| queue label ink / meta ink | 132.98 × 17.36 / 179.81 × 14.24 at x 264 | unchanged | unchanged |
| queue chip (row-local x) | 1032 | **872** | **616** |
| queue chip label ink x | 1318 | **1158** | **902** |
| queue `divider` (5 hidden, row-local) | 1152 × 1 | **992 × 1** | **736 × 1** |
| `div-queue` (4 frame dividers) | 1152 × 1 | **992 × 1** | **736 × 1** |
| `dest-*` / `field-map` rows ×4 | `264, y` 1152 × 56 | **992** × 56 | **736** × 56 |
| pref `row` / `label-block` | 1152 / 300 | **992** / 300 | **736** / 300 |
| pref `value-block` (row-local) | `300, 0` 852 × 56 | **692** × 56 | **436** × 56 |
| pref `value` box w | 852 | **692** | **436** |
| pref `value` ink right edge | 1416 | **1256** | **1000** |
| pref `value` ink x (dest "Connected") | 1357.03 | **1196.03** | **941.03** |
| pref `value` ink x (field-map) | 1343.90 | **1182.90** | **927.90** |
| pref `divider` | 1152 × 1 | **992 × 1** | **736 × 1** |
| `focus-ring · field-map` / `ring` | `261, 309` 1158 × 62 | **998 × 62** | **742 × 62** |
| `seg-athlete` | `264, 988` 300 × 40 | unchanged | unchanged |

**1440 read-back.** Baseline snapshot of all 181 nodes incl. frame (box + `textBounds` ink) taken
before the first write, diffed in later calls after the constraint pass and again after the clones
were deleted: **0 geometry diffs, 0 ink diffs** across every `px/py/w/h` and `textBounds`; the only
diffs are the **75 property values on 63 nodes** listed above. Frame stays `1440 × 1172` at
`438, 54268`, `flex = null`, 33 direct children. No new node; no drawn node resized; no master
edited; 0 interactions added.

**Nodes that follow — 108 of the 180 descendants at 1280 and 113 at 1024 (path-compared at ±0.02 px
against fresh resized clones; the 1024 set is the 1280 set plus the five queue-row labels, which are
capped at 700 at 1280 and shrink to 484 at 1024)**: header 9 (`screen-header`, `bottom-rule`,
`title-block`, `title`, `subtitle`, `menu-slot` + its 3 dots); 5 overlines; 4 toggle rows × 6
(`row`, `label`, hidden `state`, `switch-slot`, `switch`, `knob`); 8 frame-level dividers (4 toggle
plus 4 `div-queue`); `action-disconnect` + its label box 2; 5 queue rows × 7 (`row`, `text-block`, `meta`,
chip + dot + chip label, hidden `divider`; × 8 at 1024 with `label`); 4 pref rows × 5 (`row`,
`value-block`, `value`, `divider`); `sync-now` + `bg` + `label` 3; `focus-ring` + `ring` 2. Of the
180 descendants, **72 keep their drawn box at 1280 and 67 at 1024**: the fixed 240 rail subtree
(37), `seg-athlete` + its 6 children (7), the four pref `label-block`s + labels + hidden `meta` +
hidden `chevron` (16), header `back` + `chevron` (2), `audit-link` (1), the four hidden toggle
`meta`s (4), and the five queue labels at 1280 (5; they follow at 1024). Visible text ink moves only
where its anchor is centred or right-aligned — **11 visible texts** (action-disconnect label, 5
chip labels, `sync-now` label, 4 pref values); left-aligned ink stays at its x, and **0 text ink
sizes change at either width (no wrap)**.

**Off-canvas clones — `1280 × 1172`, `1024 × 1172` and a height proof `1440 × 1300`, created after
the final write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L10-1280` at `2500, 54268`, `TMP-L10-1024` at `3900, 54268`, `TMP-L10-1300H` at `5300,
54268`):

| measure | 1440 × 1172 (source) | 1280 × 1172 | 1024 × 1172 | 1440 × 1300 |
|---|---|---|---|---|
| nodes measured | 181 | 181 | 181 | 181 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 9 | **9** | **9** | **9** |
| box outside parent (incl. hidden) | 13 | **13** | **13** | **13** |
| text ink outside frame (visible) | 0 | **0** | **0** | **0** |
| text ink outside parent (visible) | 8 | **8** | **8** | **8** |
| text ink overlaps (pairwise, visible) | 0 | **0** | **0** | **0** |
| text ink sizes changed (wrap) | — | **0** | **0** | **0** |
| `cmp / screen-header` | 0, 0 1440 × 64 | **1280 × 64** | **1024 × 64** | 1440 × 64 |
| `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** | 1036 / 1376 |
| toggle `label` w / `switch-slot` x | 1000 / 1108 | **840 / 948** | **584 / 692** | 1000 / 1108 |
| `queue-row` w / `text-block` w | 1152 / 900 | **992 / 740** | **736 / 484** | 1152 / 900 |
| queue label / meta box w | 700 / 900 | **700 / 740** | **484 / 484** | 700 / 900 |
| queue chip x (row-local) | 1032 | **872** | **616** | 1032 |
| pref `value-block` w / value ink end | 852 / 1416 | **692 / 1256** | **436 / 1000** | 852 / 1416 |
| `focus-ring · field-map` | 261, 309 1158 × 62 | **998 × 62** | **742 × 62** | 1158 × 62 |
| `action-disconnect` | 1216, 1116 | **1056**, 1116 | **800**, 1116 | 1216, **1244** |
| `sync-now` / `audit-link` y | 1060 / 1060 | 1060 / 1060 | 1060 / 1060 | **1188 / 1188** |
| `cmp / nav-rail` / `nav-edge` | 240 × 1116 / 1 × 1116 | unchanged | unchanged | **240 × 1244 / 1 × 1244** |
| rail `spacer` h / `rail-foot` y | 684 / 940 | unchanged | unchanged | **812 / 1068** (+128 on its 12 children) |
| `seg-athlete` | 264, 988 300 × 40 | unchanged | unchanged | unchanged |

The 9 visible box out-of-parent nodes, the 13 incl. hidden and the 8 visible ink out-of-parent
nodes are **pre-existing and identical at every width**: `sync-now/label` is a 40-high box at
y 0.8 inside the 40-high button (master-drawn), the four pref `label-block`s and `value-block`s are
56 high in the 55-high `row` (master-drawn), the three rail device texts ink 14.25 high in 14-high
boxes and the five queue-row labels ink 0.48 px above the 40-high `text-block` (glyph overshoot,
`clipContent = false`). The four hidden pref `chevron`s are the extra 4 hidden out-of-parent boxes
and are also **outside the frame already at 1440** (`value-block`-local x 1128 → frame x 1692,
hidden, drawn there before this pass) — identical at all widths. No new overflow, no new ink
collision, no text wrap.

**Height proof.** At `1440 × 1300` **22 descendants (23 incl. frame)** follow: the rail subtree 16
(`nav-rail` 240 × 1244, `nav-edge` 1 × 1244, `spacer` 684 → **812**, `rail-foot` y 940 → **1068**
plus its 12 children y +128), `action-disconnect` y 1116 → **1244** + its label (ink y 1127.79 →
1255.78), `sync-now` y 1060 → **1188** + `bg` + `label`, `audit-link` y 1060 → **1188** (ink
1189.52). The bottom insets hold: action-disconnect **16**, sync-now **72**, audit-link **92**,
rail **56**. The other 158 descendants keep their drawn y; the frame has no bottom bar or scrim.

**Findings (pre-existing or left open, not fixed here — 1440 boxes and copy are frozen):**

- **Queue-row copy was duplicated across all five rows — fixed** (card `t_8c76b6c4`, see the
  defect-fix subsection at the end). Each row now carries its own label and meta, using the
  wording already drawn on `12 Sync` and recorded in `dsn-07-sync.md` / `coverage-matrix.md`;
  only text overrides were written, geometry unchanged.
- **Hidden pref `chevron`s cannot follow.** Absolute at `value-block`-local x 1128 (24 × 56), they
  stay at frame x 1692 as `value-block` shrinks to 692 / 436 — already outside the 1440 frame before
  the pass, hidden at all widths (box outside frame incl. hidden = 4 everywhere). Same class as the
  §8 `pref-row-wide` note (chevron hidden, right inset 0).
- **Capped fill on the queue-row texts is a local override.** `label` (`maxWidth 700`) and `meta`
  (`maxWidth 900`) sit in a flex **column** whose `fix` widths §8 never gave a cap; the 10 copies
  here got `horizontalSizing = fill` + cap. The queue-row master and its other copies still carry
  the uncapped 700/900 and would overflow a 484-wide `text-block` on any other frame until the
  family card lands.
- **Queue-row second and fourth copies carried chip `left`.** `row-download-q` and
  `row-upload-q` read `chip` `left` while the other three and §8 read `right`; the two overrides
  are fixed here (right inset 0, inside the flex row the `leftMargin 132` was already doing the
  work).
- **`sync-now` sits at y 1060 and `action-disconnect` at 1116 with 16 px to the frame bottom**;
  their bottom anchors (72 / 92 / 16 insets) are instance-level frame overrides. `sync-now` and
  `audit-link` share the 1060 row (button 40 high, link box 20 high) and move together at +128 on
  the taller clone.
- **Masters untouched.** `screen-header`, `nav-rail`, `toggle-row`, `queue-row`, `pref-row-wide`,
  `segmented-3`, `button-secondary`, `focus-ring` masters still carry their original constraints on
  the children touched here; the 75 writes are instance/frame overrides on L10 only. Other frames
  using these instances still need the same overrides until the family card lands.
- **No dialog, no bottom bar, no notice rail on this page** — the §7/§8 masters present here are
  the shell, the rows (`toggle-row`, `queue-row`, `pref-row-wide`), `segmented-3`,
  `button-secondary` and `focus-ring`; there is no `dialog`/`notice-dialog`/`bottom-bar` instance to
  exercise.

**Cleanup.** Clones `TMP-L10-1280`, `TMP-L10-1024`, `TMP-L10-1300H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in
a later call: 181 nodes incl. frame, 0 geometry / 0 ink diffs, frame `1440 × 1172` at `438, 54268`,
`flex = null`, 33 direct children, 18 instance roots; L10 carries its 8 interactions (7
navigate-to, 1 open-overlay); no export files written to `docs/penpot/exports`.

### `L11 Summary details` — frame-level constraints + a chart plot box and six x-label slots, 1280 and 1024 measured — 2026-12-15

Card `t_327cb770`. File `V01.1`, page `Page 1`; root `L11 Summary details` at `438, 23880`,
**1440 × 900**, `frame.flex` **still `null`** (all 8 direct children constraint- or flex-driven).
114 nodes incl. frame (107 before this pass + **7 new transparent boards**; 47 text layers, 6
hidden, 1 hidden text), **3 component-instance roots** (`cmp / screen-header`, `cmp / nav-rail`,
`action-export` = `cmp / button-secondary`). Page **170 roots**, **625 interactions** (506
navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; `L11` itself carries 8 (7
navigate-to, 1 open-overlay); no export; no master edited.

**Mechanism.** The frame stays layout-less; **constraints** carry the shell, the chart column, the
body lines and the export action, with one transparent **`plot`** box and six transparent
**`xlabel-slot-*`** boxes inside the hand-built `chart` — the documented "a chart that must shrink:
the plot box, not a scale on the card". The screen is 8 hand-built absolute children on the
`264 = 240 rail + 24` column (header 64, `chart` 1152 × 520 at y 104, `facts`/`devices`/two
`snapshot` lines at y 648 / 680 / 704 / 728, `action-export` on the y 812 baseline), and the chart
is a 50-shape board with a 1032 × 432 plot, a 64 px left power gutter (`tick-*` at x 0) and a 56 px
right HR gutter (`hrtick-*`, `axis-hr-unit`). A frame flex column would stack and reflow all 8
drawn children, so constraints leave every 1440 box untouched; a bare `scale` on the chart would
have scaled both tick gutters and the axis labels with the plot, so the data lives in a wrapper
whose width is constrained, not scaled, and the x-axis time marks ride in scaled slots:

- **direct frame children (8 nodes, 9 writes)** — `cmp / screen-header`, `chart`, `facts`,
  `devices`, both `snapshot` texts `leftright`; `action-export` `right` (inset 24) **and** `bottom`
  (inset 48); `cmp / nav-rail` `topbottom` (vertical only, 240 fixed, bottom inset 0).
- **shell instances (2 writes)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs the
  resize: header `title-block` / `title` 1036 → **876 → 620** (back 44 + 16 margins + menu-slot 40
  inside the 264/24 padding), `menu-slot` 1376 → **1216 → 960**; rail `spacer` 468 → **668** and
  `rail-foot` y 724 → **924** at height 1100.
- **chart — new transparent `plot` board** at chart-local `64, 35`, **1032 × 458**, `leftright`
  (insets 64 / 56), `fills = []`, `strokes = []`, `clipContent = false`, inserted at chart index 0;
  width 1032 → **872 → 616**. Height 458 = the 432 px plot (`grid-400` at y 0 … `grid-0` at y 432,
  traces 432 high) plus the 26 px x-label row (slots at plot-local y 444).
- **plot interior (25 reparents, 25 writes)** — the 9 `grid-*` `leftright` (width = plot width,
  1032 → **872 → 616**); the 16 data shapes `scale` horizontal / `top` vertical: 7
  `block-fill-*`, 6 `block-line-*`, `plan-profile`, `trace-power`, `trace-hr`. Bars and boundaries
  keep their height; x and width follow the plot by width / 1032 (0.8450 at 1280, 0.5969 at 1024),
  so block widths still encode time.
- **x-label slots — 6 new transparent boards inside `plot`** at plot-local x
  `-50 / 156 / 363 / 569.2 / 775.6 / 982`, y 444, **100 × 14**, `fills = []`, `strokes = []`,
  `clipContent = false`, constraint `scale`; each holds one existing `xlabel-0:00 … 50:00` moved in
  at slot-local `26, 0` (box **48 × 14**, constraint `center`, 6 writes on the labels). Slot widths 100 → **84.5 → 59.69**;
  centres frame x 328 / 534 / 741 / 947.2 / 1153.6 / 1360 → **328 / 502.06 / 676.97 / 851.2 /
  1025.6 / 1200 → 328 / 450.96 / 574.52 / 697.6 / 820.8 / 944**. Slot width 100 is chosen so the
  48-wide label still fits at 1024 (59.69) and slot-5's right edge stays inside the chart at 1440
  (1410 ≤ 1416; half-width 50 < the 56 px right gutter).
- **chart furniture left in `chart` (9 writes)** — `hrtick-60 … 200` (8) and `axis-hr-unit`
  `right` (inset 0): boxes chart-local x 1104 / 1042 → **944 / 882 → 688 / 626**, ink flush at the
  content edge 1416 → **1256 → 1000**, keeping the drawn **8 px gap** to the plot right edge
  1096 / 936 / 680. `tick-0 … 400` and `axis-power-unit` stay `left` at frame x 264 / 328.
- **body and action (no interior write)** — `facts`, `devices` and both `snapshot` lines follow
  `leftright` (1152 → **992 → 736**), all left-aligned one-liners (widest ink 613.52 fits 736 with
  122.48 slack); `action-export` keeps its 200 × 40 box and moves by `right` (1216 → **1056 →
  800**) + `bottom` (inset 48: y 812 at 900, y 1012 at 1100); its `bg` and `label` follow the
  instance.

Total: **51 constraint property writes on 50 pre-existing nodes** (48 horizontal + 3 vertical) +
**7 new transparent boards** with their own constraints (`plot` `leftright`, 6 `xlabel-slot-*`
`scale`) + **31 reparents** (25 shapes into `plot`, 6 labels into their slots); no drawn node
resized and no master edited.

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at
1024**. Plot `x 64 … chart − 56`: **1032 / 872 / 616**, with the 56 px HR gutter (`hrtick` right
inset 0, 8 px gap to the plot).

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `title-block` / `title` box w | 1036 (at x 324) | **876** | **620** |
| `title` ink / hidden `subtitle` | 120.54 × 32.06 / box 1036 (hidden) | unchanged / hidden box 1036 | unchanged / hidden box 1036 |
| `back` + `chevron` (header-local) | `264, 10` 44 × 44 | unchanged | unchanged |
| `menu-slot` (header-local) | `1376, 12` 40 × 40 | **1216**, 12 | **960**, 12 |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `chart` | `264, 104` 1152 × 520 | **992** × 520 | **736** × 520 |
| `plot` (chart-local) | `64, 35` 1032 × 458 | **872** × 458 | **616** × 458 |
| `grid-0…400` (plot-local) | `0, y` 1032 × 1 | **872 × 1** | **616 × 1** |
| `block-fill-1` / `block-fill-7` w | 206 / 83 | **174.06 / 70.13** | **122.96 / 49.54** |
| `block-fill-7` x (plot-local) | 949 | **801.87** | **566.46** |
| `block-line-1` x / w (plot-local) | 206 / 1 | **174.06 / 0.84** | **122.96 / 0.6** |
| `plan-profile` (plot-local) | `0, 212.76` 1030.92 × 92.88 | **871.09** × 92.88 | **615.36** × 92.88 |
| `trace-power` / `trace-hr` | 1032 × 432 | **872 × 432** | **616 × 432** |
| `xlabel-slot-0` / `slot-5` (plot-local) | `-50` / `982`, 444, 100 × 14 | **`-42.25` / `829.75`** 84.5 × 14 | **`-29.84` / `586.15`** 59.69 × 14 |
| `xlabel-0…5` slot centre (frame x) | 328 · 534 · 741 · 947.2 · 1153.6 · 1360 | **328 · 502.06 · 676.97 · 851.2 · 1025.6 · 1200** | **328 · 450.96 · 574.52 · 697.6 · 820.8 · 944** |
| `xlabel-0…5` box | 48 × 14 | 48 × 14 | 48 × 14 |
| `xlabel-0…5` ink x starts | 318.44 · 521.71 · 728.71 · 934.91 · 1141.31 · 1347.71 | **318.44 · 489.77 · 664.68 · 838.91 · 1013.31 · 1187.71** | **318.44 · 438.67 · 562.23 · 685.31 · 808.51 · 931.71** |
| `tick-0…400` / `axis-power-unit` | `0, y` 56 × 14 / `64, 8` 120 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` (chart-local) | `1104, y` 48 × 14 / `1042, 8` 110 × 14 | **`944` / `882`** | **`688` / `626`** |
| `hrtick` + `axis-hr-unit` ink right edge | 1416 | **1256** | **1000** |
| `facts` | `264, 648` 1152 × 24 | **992** × 24 | **736** × 24 |
| `devices` | `264, 680` 1152 × 20 | **992** × 20 | **736** × 20 |
| `snapshot` #1 / #2 | `264, 704` / `264, 728` 1152 × 18 | **992 × 18** | **736 × 18** |
| `snapshot` #2 ink (widest) | 613.52 × 15.54 | one line | one line (**122.48** slack) |
| `action-export` | `1216, 812` 200 × 40 | **1056**, 812 | **800**, 812 |
| `action-export/label` ink x | 1297.38 | **1137.38** | **881.38** |

At every width: content right edge `frame − 24` (1416 / 1256 / 1000), plot right edge chart-local
`chart − 56`, HR ink flush with the content edge, x-label ink centres on the scaled time marks
(328 / 534 … → 328 / 1200 → 328 / 944), and the smallest x-label ink gap at 1024 is **98.50 px**
(above the 48 px chart-law floor).

**1440 read-back.** Baseline snapshot of all 107 nodes incl. frame (box + `textBounds` ink) taken
before the first write; diffed in later calls after the plot box, after the slots, after the clones
were created and again after they were deleted: **107 / 107 matched, 0 geometry diffs, 0 ink diffs**
(±0.02 px), the only diffs are the **51 constraint values on 50 nodes** listed above. Frame stays
`1440 × 900` at `438, 23880`, `flex = null`, 8 direct children. **7 new nodes**, all transparent
boards (`fills = []`, `strokes = []`, `clipContent = false`): `plot` at chart-local `64, 35`
1032 × 458; `xlabel-slot-0…5` at plot-local `-50 / 156 / 363 / 569.2 / 775.6 / 982, 444`,
100 × 14. **31 reparents** (no resize). No drawn node resized; no master edited; 0 interactions
added.

**Nodes that follow — 62 of the 113 descendants at both 1280 and 1024, the same set at both widths
(0 symmetric difference, path-compared at ±0.02 px against fresh resized clones)**: header 8
(`screen-header`, `bottom-rule`, `title-block`, `title`, `menu-slot` + its 3 `dot`); chart column 47
(`chart`, `plot`, 7 `block-fill-*`, 9 `grid-*`, 6 `block-line-*`, `plan-profile`, 6
`xlabel-slot-*`, 5 `xlabel-10:00…50:00`, `trace-power`, `trace-hr`, 8 `hrtick-*`, `axis-hr-unit`);
body 7 (`facts`, `devices`, 2 `snapshot`, `action-export` + `bg` + `label`). Of the 113
descendants, **51 keep their drawn box at both widths**: the fixed 240 rail subtree (37), hidden
header `subtitle` (1 — box unchanged at 1036, see findings), hidden `back` + `chevron` (2),
`tick-0…400` (9), `axis-power-unit` (1) and `xlabel-0:00` (1 — box x 304 at every width; its slot
centre is the fixed plot left edge 328). Visible text ink moves only where its anchor is centred or
right-aligned: `action-export/label`, the five x-labels `10:00…50:00`, 8 `hrtick-*` and
`axis-hr-unit`; left-aligned ink keeps its x, and **0 text ink sizes change at either width (no
wrap)**.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1100`, created after the
final write, measured in calls separate from creation and from the write, then deleted**
(`TMP-L11-1280` at `6000, 23880`, `TMP-L11-1024` at `7600, 23880`, `TMP-L11-1100H` at
`9000, 23880`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1100 |
|---|---|---|---|---|
| nodes measured | 114 | 114 | 114 | 114 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside frame (incl. hidden) | 0 | **1** | **1** | **0** |
| box outside parent (visible) | 3 | **3** | **3** | **3** |
| box outside parent (incl. hidden) | 3 | **4** | **4** | **3** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| text ink outside parent (visible) | 9 | **9** | **9** | **9** |
| text ink overlaps (pairwise, visible) | 0 | **0** | **0** | **0** |
| text ink sizes changed (wrap) | — | **0** | **0** | **0** |
| `cmp / screen-header` | `0, 0` 1440 × 64 | **1280 × 64** | **1024 × 64** | 1440 × 64 |
| `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** | 1036 / 1376 |
| `chart` / `plot` width | 1152 / 1032 | **992 / 872** | **736 / 616** | 1152 / 1032 |
| `block-fill-1` / `block-fill-7` w | 206 / 83 | **174.06 / 70.13** | **122.96 / 49.54** | 206 / 83 |
| `trace-power` / `trace-hr` | 1032 × 432 | **872 × 432** | **616 × 432** | 1032 × 432 |
| `xlabel-slot-0` / `slot-5` centre | 328 / 1360 | **328 / 1200** | **328 / 944** | 328 / 1360 |
| x-label ink gap (min) | 181.62 | **149.65** | **98.50** | 181.62 |
| `hrtick-60` x / ink right edge | 1368 / 1416 | **1208 / 1256** | **952 / 1000** | 1368 / 1416 |
| `facts` / `devices` width | 1152 | **992** | **736** | 1152 |
| `action-export` | `1216, 812` | **`1056`**, 812 | **`800`**, 812 | `1216`, **`1012`** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged | **240 × 1100 / 1 × 1100** |
| rail `spacer` h / `rail-foot` y | 468 / 724 | unchanged | unchanged | **668 / 924** (+12 children +200) |

The 3 visible box-out-of-parent nodes at every width are `xlabel-slot-0` and `xlabel-slot-5` —
transparent wrappers overhanging the plot horizontally by 50 / 42.25 / 29.84 px while staying inside
the chart (slot-0 left edge frame x 278 / 285.75 / 298.15 ≥ 264; slot-5 right edge 1410 / 1242.25 /
973.84 ≤ 1416 / 1256 / 1000) — and the pre-existing `action-export/label` (40-high box at y 0.8
inside the 40-high button, master-drawn). The fourth, hidden out-of-parent box at 1280 / 1024 is
the hidden `subtitle` (1036-wide box inside the 876 / 620 `title-block`; at 1280 it also leaves the
frame box). The 9 ink-out-of-parent nodes are identical at every width: the three `rail-device-1…3`
(ink 14.25 high in 14-high boxes) and the six `xlabel-*` (ink 14.24 high in the 14-high label box,
0.22 px glyph overshoot, clip-free slots).

**Height proof.** At `1440 × 1100` **19 descendants (20 incl. frame)** follow: the rail subtree 16
(`nav-rail` 240 × 1100, `nav-edge` 1 × 1100, `spacer` 468 → **668**, `rail-foot` y 724 → **924**
plus its 12 children y +200), `action-export` y 812 → **1012** + `bg` + `label` (ink y 824.32 →
1024.32). The bottom inset holds at **48** (`1100 − 1052`). The other 94 descendants keep their
drawn y; header, chart and body lines stay top-anchored, and there is no bottom bar or scrim.

**Findings (pre-existing or left open, not fixed here — 1440 boxes and copy are frozen):**

- **Hidden header `subtitle` cannot follow.** `cmp / screen-header/title-block/subtitle` is
  `visible = false` and its box stays 1036 wide when `title-block` shrinks to 876 / 620 (Penpot
  skips a hidden child in the flex column). At 1280 it also sticks out of the frame by 80 px; it
  renders nothing (visible/painted overflow 0) and was left as drawn. Same class as L04's note.
- **The six x-labels ride in scaled slots, not bare `scale`.** Bare `scale` on a label box would
  shrink the drawn 48 × 14 box to 40.5 at 1280 and 28.65 at 1024 (4.07 px over the widest 24.58
  ink) and drag its centre off the time mark. Each label sits centred in a 100 × 14 transparent
  slot whose constraint is `scale`, so the slot centre scales with the plot (328 / 502.06 … /
  1200 at 1280; 328 / 450.96 … / 944 at 1024) while the label box stays 48 wide and one line. The
  slot is 100 wide because it must still hold the 48-wide label at 1024 (59.69 scaled) and half its
  width (50) must fit the 56 px right gutter at 1440 so slot-5 ends inside the chart (1410 ≤
  1416); slot-0 overhangs the plot left by 50 px (chart-local x 14 at 1440), transparent and
  clip-free.
- **The `plot` box is 458 high, the data area 432.** The wrapper had to contain the bottom
  gridline `grid-0` at plot-local y 432 and the x-label row at y 444…458; grids, fills, plan and
  traces keep their drawn heights and y, only width follows the plot. Chart height (520) and the
  body lines below (y 648 … 728) stay fixed.
- **One plot, two axes kept.** The left power gutter (64 px, `tick-*` and `axis-power-unit` fixed
  `left`) and the right HR gutter (56 px, `hrtick-*` and `axis-hr-unit` `right`, inset 0) are both
  constant, so the 8 px plot → HR gap and the flush content-edge ink hold at every width; HR still
  shares the power plot rectangle, no second grid or lane was introduced.
- **`action-export` bottom inset is 48, not the phone 16.** The drawn button sits at y 812, height
  40 in a 900-high frame (`900 − 852 = 48`); it is the only bottom-anchored element and there is no
  bottom bar on this screen. It keeps 200 × 40 and shifts by `right` inset 24 (x 1216 / 1056 / 800).
- **The chart is still hand-built, not a `chart-frame` instance.** `chart` is a frame-local board
  with 50 hand-placed shapes (7 fills, 9 grids, 6 boundaries, plan, 2 traces, 29 axis/label
  texts), as §7 records for every chart on the page; `plot` and the slots are frame-local wrappers,
  not master adoption.
- **Masters untouched.** `screen-header/bottom-rule` still reads `left` and `nav-rail/nav-edge`
  still reads `top` on the masters and their other copies; the shell overrides are L11-only (as on
  L04 / L10), and `button-secondary` needs no interior change — its 200 × 40 box only shifts.
- **Pre-existing out-of-parent boxes are unchanged at every width**: `action-export/label` (+0.8 y
  compensation) and the three rail device texts (ink 14.25 in 14-high boxes); the six x-label ink
  boxes overshoot their 14-high box by 0.22 px (glyph overshoot, clip-free slots).
- **No rows, dialog, notice rail, segmented control or bottom bar on this frame** — the §7/§8
  masters present here are the shell (`screen-header`, `nav-rail`) and `button-secondary`; there is
  no dialog/bottom-bar/row instance to exercise.

**Cleanup.** Clones `TMP-L11-1280`, `TMP-L11-1024`, `TMP-L11-1100H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in
a later call: 114 nodes incl. frame (107 pre-existing + `plot` + 6 slots), 0 geometry / 0 ink diffs,
frame `1440 × 900` at `438, 23880`, `flex = null`, 8 direct children, 3 instance roots; L11 carries
its 8 interactions (7 navigate-to, 1 open-overlay); no export files written to
`docs/penpot/exports`.

### `L12 History` — frame-level constraints + scaled table columns and six `sync-cell` wrappers, 1280 and 1024 measured — 2026-12-15

Card `t_9a0ea81b`. File `V01.1`, page `Page 1`; root `L12 History` at `438, 26772`,
**1440 × 900**, `frame.flex` **still `null`** (all 5 direct children constraint-driven; the
focus-ring keeps its drawn `left/top`). 138 nodes incl. frame (132 before this pass + **6 new
transparent boards**; 71 text layers, 7 hidden), **6 component-instance roots** (`cmp / screen-header`,
`cmp / nav-rail`, 2 × `cmp / interval-chip`, `cmp / segmented`, `focus-ring · interval-chip`). Page
**170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**; the `L12` subtree carries 12 interactions (11 navigate-to, 1 open-overlay); no
export; no master edited.

**Mechanism.** The frame stays layout-less and **constraints** carry the shell, the filter bar, the
hand-built table and all six columns. The body is a hand-built absolute table (`history-table` at
`264, 144`, 1152 wide = rail 240 + 24 left, 24 right; `table-header`, 6 rows and 5 dividers are
absolute children of a layout-less board), so a frame flex column would stack and reflow the 5
drawn children — constraints leave every 1440 box untouched. The table columns use horizontal
**`scale`**: header and each row are the same 1152-wide container and resize by the same ratio
(992 / 1152 = 0.8611 at 1280, 736 / 1152 = 0.6389 at 1024), so every column edge — left- and
right-aligned — stays aligned between header and rows and all drawn gaps scale together. A bare
`scale` would also squash the 6 × 6 `sync-dot` horizontally (to 3.83 px at 1024), so each row's
sync pair is wrapped in a transparent **`sync-cell`** board at row-local `974, 0`, 150 × 56,
`scale` horizontal / `top` vertical: the wrapper scales, the dot inside stays 6 × 6 (`left`) and
`cell-sync` inside takes `leftright` (insets 14 / 0), so its box shrinks honestly and its one-line
ink (39.42 px) still fits 81.83 px.

- **direct frame children (4 writes, 5 nodes)** — `cmp / screen-header`, `filters` and
  `history-table` `leftright`; `cmp / nav-rail` `topbottom` (vertical only, 240 fixed, bottom inset
  0). `focus-ring · interval-chip` stays default `left/top` (`469, 85`, 146 × 46): the segmented
  control and chips in `filters` are left-anchored, so the ring keeps its 3 px offset over the first
  `interval-chip` at every width.
- **shell instances (2 writes)** — `cmp / screen-header/bottom-rule` `leftright`;
  `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs
  the resize: header `title-block` / `title` / visible `subtitle` 1080 → **920 → 664** (at x 280),
  `menu-slot` 1376 → **1216 → 960**; rail `spacer` 468 → **668** and `rail-foot` y 724 → **924** at
  height 1100.
- **filters (1 write on the child)** — `filters` `leftright` (insets 264 / 24; width 1152 →
  **992 → 736**); its four left controls (`cmp / segmented` at 280, both `cmp / interval-chip`,
  `tmpl-caret`) keep their drawn boxes (left-anchored, end at frame x 752); hidden `clear-filters`
  gets `right` (right inset 0) and **does follow** despite being hidden: box x 1296 → **1136 →
  880** (ends at frame − 24 = 1256 / 1000).
- **history-table (12 writes on its children)** — `table-header`, all 6 rows (`row-1 … row-6`) and
  all 5 dividers (`div-0 … div-4`) `leftright` (insets 0 / 0); table width 1152 → **992 → 736**,
  rows stay 56 high, dividers 1 high.
- **header and row columns (36 writes)** — each row's `cell-0`, `cell-1`, `cell-2`, `cell-3`,
  `cell-work` and `chevron`, and the header's `col-date`, `col-workout`, `col-dur`, `col-avgw`,
  `col-work`, `col-sync`, get horizontal `scale`. Column widths 160 / 360 / 160 / 140 / 124 / 150
  → **137.78 / 310 / 137.78 / 120.56 / 106.78 / 129.17 → 102.22 / 230 / 102.22 / 89.44 / 79.22 /
  95.83**. The chevron's 20 × 20 box scales to 17.22 / 12.78 wide (ink 4.34, one line); its drawn
  6 px right inset becomes 5.17 / 3.83 px as the row scales.
- **row sync wrappers (6 new boards, 6 reparents × 2 members, 6 writes)** — transparent
  `sync-cell` at each `row-N` local `974, 0`, 150 × 56 (`fills = []`, `strokes = []`,
  `clipContent = false`), constraint `scale` horizontal / `top`; each row's `cell-sync` moved to
  wrapper-local `14, 0` (136 × 56, constraint `leftright` / `top`), `sync-dot` moved to `0, 25`
  (6 × 6, constraint `left` / `top`). Wrapper width 150 → **129.17 → 95.83**; `cell-sync` box
  136 → **115.17 → 81.83**; dot stays **6 × 6** at wrapper left (frame x 1238 → **1102.72 →
  886.28**), aligned with header `col-sync`.

Total: **67 constraint property writes on 67 pre-existing nodes** (4 frame + 2 shell + 1
clear-filters + 12 table children + 6 header columns + 36 row cells + 6 reparented `cell-sync`
overrides; the 6 wrappers carry their own `scale` / `top` on creation) + **6 new transparent
boards** + **12 reparents** (`cell-sync` and `sync-dot` per row); no drawn node resized and no
master edited.

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at
1024**. Table columns are proportional to the 1152 table (× 1 / 0.8611 / 0.6389), header and rows
share the same boxes:

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `264, 63` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `title-block` / `title` / `subtitle` box w | 1080 (at x 280) | **920** | **664** |
| `title` / visible `subtitle` ink | 75.22 × 32.06 / 98.18 × 16.84 | unchanged | unchanged |
| hidden `back` + `chevron` | `264, 10` | unchanged | unchanged |
| `menu-slot` | `1376, 12` 40 × 40 | **1216**, 12 | **960**, 12 |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `filters` | `264, 88` 1152 × 40 | **992** × 40 | **736** × 40 |
| `segmented` / chips / `tmpl-caret` | `280 / 472 / 628 / 584` | unchanged | unchanged |
| hidden `clear-filters` | `1296, 100` 120 × 16 | **`1136`**, 100 | **`880`**, 100 |
| `focus-ring · interval-chip` / `ring` | `469, 85` 146 × 46 | unchanged | unchanged |
| `history-table` | `264, 144` 1152 × 376 | **992** × 376 | **736** × 376 |
| `table-header` | `264, 144` 1152 × 40 | **992** × 40 | **736** × 40 |
| `col-date` / row `cell-0` | `264` w 160 | `264` w **137.78** | `264` w **102.22** |
| `col-workout` / `cell-1` | `424` w 360 | `401.78` w **310** | `366.22` w **230** |
| `col-dur` / `cell-2` | `784` w 160 | `711.78` w **137.78** | `596.22` w **102.22** |
| `col-avgw` / `cell-3` | `944` w 140 | `849.56` w **120.56** | `698.44` w **89.44** |
| `col-work` / `cell-work` | `1084` w 124 | `970.11` w **106.78** | `787.89` w **79.22** |
| `col-sync` / row `sync-cell` | `1238` w 150 | `1102.72` w **129.17** | `886.28` w **95.83** |
| row `cell-sync` (wrapper-local 14) | `1252` w 136 | `1116.72` w **115.17** | `900.28` w **81.83** |
| row `sync-dot` | `1238, 209` 6 × 6 | `1102.72`, 209 **6 × 6** | `886.28`, 209 **6 × 6** |
| row `chevron` | `1390, 202` 20 × 20 | `1233.61`, w **17.22** | `983.39`, w **12.78** (ends **996.17**) |
| `row-1` / `row-6` | `264, 184` / `264, 464` 1152 × 56 | **992 × 56** | **736 × 56** |
| `div-0 … div-4` | 1152 × 1 | **992 × 1** | **736 × 1** |

At every width the table ends at `frame − 24` (1416 / 1256 / 1000), header and row column edges
coincide (`264 / 366.22 / 596.22 / 698.44 / 787.89 / 886.28` at 1024), the dot's left edge equals
`col-sync`'s left edge, and every text stays on one line: at 1024 the widest ink per column is
65.45 (date in 102.22), 114.90 (workout in 230), 55.38 (duration in 102.22), 32.20 (AVG W in 89.44),
34.66 (work in 79.22), 39.42 (sync in 81.83); header labels max 54.52 (DURATION in 102.22).

**1440 read-back.** Baseline snapshot of all 132 nodes incl. frame (box + `textBounds` ink) taken
before the first write; diffed in later calls after the constraints pass, after the wrappers were
built, after the clones were created and again after they were deleted: **132 / 132 matched,
0 geometry diffs, 0 ink diffs** (±0.02 px); the only diffs are the **67 constraint values on the 67
nodes** listed above. Frame stays `1440 × 900` at `438, 26772`, `flex = null`, 5 direct children.
**6 new nodes**, all transparent boards (`sync-cell`, 150 × 56, `fills = []`, `strokes = []`,
`clipContent = false`) at each row's `974, 0`; **12 reparents** (no resize). No drawn node resized;
no master edited; 0 interactions added.

**Nodes that follow — 84 of the 137 descendants, at both 1280 and 1024.** The followed set is:
header shell 9 (`screen-header`, `bottom-rule`, `title-block`, `title`, visible `subtitle`,
`menu-slot`, 3 `dot`); filters 2 (`filters`, hidden `clear-filters`); history table 73 (table 1,
`table-header` + 6 header columns 7, 6 rows 6, 5 dividers 5, per row 9: 5 scaled cells, `chevron`,
`sync-cell`, `cell-sync`, `sync-dot` → 54). The other **53 keep their drawn box at both widths**:
the fixed 240 rail subtree 37 (height unchanged at 900), the 12 left-anchored filter controls (2
`interval-chip` + `bg` + `label` each, `segmented` + 2 `opt-*` + their 2 `Text`, `tmpl-caret`),
hidden header `back` + `chevron` 2, and the focus ring board + `ring` 2. Visible text ink moves
only where its anchor is right-aligned or the column box moves; left-aligned ink keeps its x and
**0 text ink sizes change at either width (no wrap)**.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1100`, created after
the final write, measured in separate calls from creation and from the write, then deleted**
(`TMP-L12-1280` at `6000, 26772`, `TMP-L12-1024` at `7600, 26772`, `TMP-L12-1100H` at
`9000, 26772`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1100 |
|---|---|---|---|---|
| nodes measured | 138 | 138 | 138 | 138 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside frame (incl. hidden) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 0 | **0** | **0** | **0** |
| box outside parent (incl. hidden) | 0 | **0** | **0** | **0** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| text ink outside parent (visible) | 3 | **3** | **3** | **3** |
| text ink overlaps (pairwise, visible) | 0 | **0** | **0** | **0** |
| text ink sizes changed (wrap) | — | **0** | **0** | **0** |
| descendants that move | — | **84** | **84** | **16** |
| `cmp / screen-header` | `0, 0` 1440 × 64 | **1280 × 64** | **1024 × 64** | 1440 × 64 |
| `title-block` w / `menu-slot` x | 1080 / 1376 | **920 / 1216** | **664 / 960** | 1080 / 1376 |
| `filters` / hidden `clear-filters` x | 1152 / 1296 | **992 / 1136** | **736 / 880** | 1152 / 1296 |
| `history-table` w | 1152 | **992** | **736** | 1152 |
| columns w (6) | 160/360/160/140/124/150 | **137.78/310/137.78/120.56/106.78/129.17** | **102.22/230/102.22/89.44/79.22/95.83** | 160/360/160/140/124/150 |
| `sync-dot` | 6 × 6 | **6 × 6** | **6 × 6** | 6 × 6 |
| `chevron` w / right inset | 20 / 6 | **17.22 / 5.17** | **12.78 / 3.83** | 20 / 6 |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged | **240 × 1100 / 1 × 1100** |
| rail `spacer` h / `rail-foot` y | 468 / 724 | unchanged | unchanged | **668 / 924** (+12 children +200) |

The 3 ink-out-of-parent nodes at every width (including the 1440 × 1100 control) are the
pre-existing `rail-device-1…3` texts (ink 14.25 high in 14-high boxes). No box leaves its parent,
visible or hidden.

**Height proof.** At `1440 × 1100` **16 descendants (17 incl. frame)** follow: the rail subtree 16
(`nav-rail` 240 × 1100, `nav-edge` 1 × 1100, `spacer` 468 → **668**, `rail-foot` y 724 → **924**
plus its 12 children y +200). Header, filters, focus ring and the table stay top-anchored and keep
their drawn y / height; there is no bottom bar or scrim on this screen.

**Findings (pre-existing or left open, not fixed here — 1440 boxes and copy are frozen):**

- **Proportional scale, not a flex column.** The table is a hand-built absolute board; a flex row
  would have meant adding flex to 7 existing boards and capping six columns per row. Horizontal
  `scale` on the 6 columns of header and rows leaves every 1440 box untouched and keeps the header
  and row columns aligned at both widths because both containers are 1152 wide and scale by the
  same ratio. What scale does not do: it shrinks column boxes and drawn gaps proportionally
  (chevron right inset 6 → 5.17 / 3.83 px; column boxes at 1024 are 102.22 / 230 / 102.22 / 89.44 /
  79.22 / 95.83) rather than keeping fixed trailing cells — all ink fits with wide slack and stays
  one line. The smaller widths below 1024 were not measured; the 736 table is the tested floor.
- **The `sync-cell` wrapper is what keeps the dot round.** With `scale` directly on `sync-dot`
  the 6 × 6 ellipse would become 3.83 × 6 at 1024 (header and rows stay aligned but the status dot
  distorts). Wrapping `sync-dot` and `cell-sync` in the 150 × 56 transparent `sync-cell` board
  (scale) and left-anchoring the dot inside keeps it **6 × 6** at every width while `cell-sync`
  takes `leftright` inside the scaled wrapper (box 136 → 115.17 → 81.83, ink 39.42).
- **Hidden `back` and `chevron` stay at the drawn x 264.** They are an absolute flex child chain of
  the header and unchanged at all widths, same as on L01 / L06 / L07 / L08. Hidden
  `filters/clear-filters` is different: constraint `right` did move it to the right edge at 1280 /
  1024 (box ends at content edge 1256 / 1000) because constraints are evaluated on a hidden
  non-flex child.
- **Visible `subtitle` follows here.** Unlike the hidden subtitle on L08 / L11, `L12`'s
  `6 rides · all synced` subtitle is visible and its box follows the flex `title-block` width
  (1080 → 920 → 664); ink 98.18 × 16.84 unchanged, one line.
- **Focus ring is a sibling of `filters`, not a child.** `focus-ring · interval-chip` sits at
  frame `469, 85` (146 × 46) — 3 px outside the first `interval-chip` at frame `472, 88` — and
  stays there because the segmented control and chips are left-anchored; it keeps the offset at
  every width. No `layoutChild`/constraint change was needed; it is an instance of
  `focus-ring`.
- **No table/row masters, dialog, bottom bar or notice rail on this frame.** The §7/§8 masters
  present are `screen-header`, `nav-rail`, `interval-chip` (×2), `segmented` and `focus-ring`;
  `history-table`, its header, 6 rows and 5 dividers are hand-built absolute boards (not
  `device-table-row-wide` or any row master), and no dialog/bottom bar/stepper/notice row exists
  here to exercise.
- **Masters untouched.** `screen-header/bottom-rule` and `nav-rail/nav-edge` still read `left` /
  `top` on the masters and their other copies; the two shell overrides are L12-only. The
  `interval-chip`, `segmented` and `focus-ring` instances needed no interior change — their boxes
  stay left-anchored and do not resize; the focus ring keeps its drawn offset.

**Cleanup.** Clones `TMP-L12-1280`, `TMP-L12-1024`, `TMP-L12-1100H` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read
in a later call: 138 nodes incl. frame (132 pre-existing + 6 `sync-cell` wrappers), 0 geometry /
0 ink diffs, frame `1440 × 900` at `438, 26772`, `flex = null`, 5 direct children, 6 instance
roots; L12 carries its 12 interactions (11 navigate-to, 1 open-overlay); no export files written to
`docs/penpot/exports`.

### Defect fixes — L10 queue copy, L02 devices table, L05 instrument column — 2026-12-15

Card `t_8c76b6c4`. File `V01.1`, page `Page 1`; page **170 roots**, **0 `TMP-`**, **625
interactions**, **0 dangling**; no export; no master edited. Every write was read back in a later
call, and the off-width proofs were measured on fresh clones created after the writes and then
removed. 1440 read-back against pre-write snapshots matched by shape id: **L02** 129 → 135 nodes,
**0 geometry / 0 ink diffs**; **L05** 58 nodes, **0 geometry / 0 ink diffs**; **L10** 181 nodes,
**0 geometry diffs**, 8 text diffs and the 8 ink diffs they cause (four rows' label and meta).
Frames unmoved: `L02` at `438, 3876`, `L05` at `438, 20988`, `L10` at `438, 54268`.

**a · `L10 Sync` — the five queue rows get their own copy.** Before, every `queue-row` carried the
same label `Metadata (FTP, max HR)` and the same meta `FTP 285 vs 292 W · 1 field differs · open ›`;
only the chip labels differed (`Conflict`, `Queued`, `Uploading`, `Queued`, `Importing`). The copy
written is the wording already drawn on the phone `12 Sync` rows (`row-download-state`,
`row-library-state`, `row-upload-state`, `row-import-state`, re-read before the write) and recorded
in `dsn-07-sync.md` / `coverage-matrix.md`. Eight text overrides on the four rows' `text-block`
children (`label` and `meta`); no node, box or size changed, chips untouched, `row-metadata-q`
kept as drawn.

| row (frame y at 1440) | chip | label | meta | label ink | meta ink |
|---|---|---|---|---|---|
| `row-metadata-q` (672) | Conflict | `Metadata (FTP, max HR)` | `FTP 285 vs 292 W · 1 field differs · open ›` | 132.98 | 179.81 |
| `row-download-q` (728) | Queued | `Workout download` | `3 workouts · next attempt in 2 h` | 106.58 | 144.38 |
| `row-library-q` (784) | Uploading | `Workout library` | `12 of 84 · 45 s left` | 87.55 | 77.78 |
| `row-upload-q` (840) | Queued | `Strava upload` | `Later · next attempt 15:10` | 77.88 | 117.39 |
| `row-import-q` (896) | Importing | `Garmin Connect` | `importing 12 of 40 · cancel?` | 90.55 | 124.78 |

On a `TMP-L10-1024` clone the `text-block` is 484 wide and every label and meta stays one line
(label ink height 17.36, meta 14.24; widest meta ink **144.38** in 484, widest label **132.98**).
No meaning was changed: the chip labels were already the five states. Doc drift noticed but not
edited here: `dsn-07-sync.md`'s queue table still describes the older four-row set with
`Ride upload · Failed · HTTP 429 · next attempt 15:10`, while the live `12 Sync` and `L10 Sync`
carry the five rows above (`coverage-matrix.md` records the Strava / Garmin rows).

**b · `L02 Ready to ride` — `devices` is now fluid.** Before: `devices` was `right`-anchored at a
fixed **488 × 321** and moved as a whole (at 1280 it sat at frame x 768, at 1024 at 512), while
`setup-column` absorbed the whole delta (640 → 480 → 224). After: one new transparent
`setup-row` board (`264, 104`, **1152 × 452**, flex **row**, `columnGap 24`, `alignItems start`,
`leftright` on the frame, `fills = []`, `strokes = []`, `clipContent = false`) wraps
`setup-column` and `devices` as two `fill` children capped at their drawn widths (`maxWidth 640` /
`488`). Caps reproduce 640 / 488 at 1440; below 1440 the two columns split the content delta
**equally**. `devices` follows internally through `constraintsHorizontal = scale` on its 18 texts
and on five new transparent `16 × 56` `row-N-dot-slot` boards (`left`/`top` on the 8 × 8 dot
inside, so the dots stay round 8 × 8 as on L12's `sync-cell`), and `leftright` on its 6 dividers.

| measure | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `setup-row` | `264, 104` 1152 × 452 | `264, 104` **992** × 452 | `264, 104` **736** × 452 |
| `setup-column` | `264, 104` 640 × 452 | `264, 104` **484** × 452 | `264, 104` **356** × 452 |
| `devices` | `928, 104` 488 × 321 | `772, 104` **484** × 321 | `644, 104` **356** × 321 |
| gap `setup-column` → `devices` / `devices` right inset | 24 / 24 | **24 / 24** | **24 / 24** |
| devices columns cat / device / status (x, box w) | `0`, 170 · `176`, 176 · `372`, 116 | `0`, **168.61** · `174.56`, **174.56** · `368.95`, **115.05** | `0`, **124.02** · `128.39`, **128.39** · `271.38`, **84.62** |
| dividers (6) | 488 wide | **484** | **356** |
| dot slots / dots | `356`, 16 wide · 8 × 8 | `353.08`, **15.87** · **8 × 8** | `259.7`, **11.67** · **8 × 8** |
| widest ink vs box (cat / device / status) | 112.76 / 170 · 117.5 / 176 · 67.96 / 116 | 112.76 / 168.61 · 117.5 / 174.56 · 67.96 / 115.05 | 112.76 / 124.02 · 117.5 / 128.39 · 67.96 / 84.62 |
| 3 × `cmp / stepper` / `cmp / segmented` / `duration-derived` w | 640 | **484** | **356** |
| stepper `value-slot` x / `btn-plus` x | 277 / 596 | **199 / 440** | **135 / 312** |
| segmented options | 320 / 320 | **242 / 242** | **178 / 178** |

Header cell edges equal the row status edges at every width (`head-status` x 372 / 368.95 /
271.38 = `row-N-status` x) because both read `scale` on the same board. On both clones: **0 text
wraps** in `devices` (all ink heights 16.02 / 16.83), **0 text-ink overlaps** across the frame,
and box-out-of-parent count unchanged at the pre-existing 3 (`duration-derived` `value`/`unit`,
`action-go/label`). Floor: below 1440 the columns split equally, so `devices` = `(frame − 312) / 2`
and the `device` column ink 117.5 needs `devices` ≥ 325.8 → frame **~964** for single-line rows
(1024 leaves 30 px slack; `setup-column`'s control floor 174 → frame 660). No stack/1-up rule is
stored below that and nothing narrower than 1024 was measured. Writes: 34 property changes on 32
nodes (1 `setup-row` constraint + 4 `layoutChild` sizings + 18 text `scale` + 6 divider
`leftright` + 5 slot `scale`); 6 new nodes (`setup-row` + 5 dot slots), 7 reparents
(`setup-column`, `devices`, 5 dots), L02 direct frame children 7 → 6, nodes 129 → 135.

**c · `L05 Free ride` — the 592 instrument column now shrinks.** Before: the three blocks
`stat-elapsed` (592 × 152), `stat-grid` (592 × 220) and `sim-hint` (592 × 44) were `fix` children
of the flex `ride-column` (`column` / `rowGap 28` / `alignItems center`) and kept 592 at every
frame width. After: each block is `horizontalSizing = fill` + `maxWidth 592`, and `ride-column`
gets `horizontalPadding 24`. At 1440 / 1280 / 1024 the blocks still read 592 centred (x 424 / 344 /
216) and at 640 the inner width is exactly 592 with 24 px margins; below 640 the blocks shrink
together and hold the 24 px margins (24…W−24). Inside: `stat-elapsed/value` and `sub` `leftright`;
the four stat cells `scale` (position and width, so the 16 px gap scales with them), each cell's
`label` `leftright` and `avg` `right` (16 inset); `value`, `unit`, elapsed `label` keep their drawn
left offsets. 21 property writes on 18 nodes (1 `horizontalPadding` + 6 on the 3 blocks + 2 on
`stat-elapsed` children + 4 cells + 4 labels + 4 avgs); no new node, 58 nodes unchanged.

| measure | 1440 | 1280 | 1024 | 640 | 600 | 480 | 400 | 390 |
|---|---|---|---|---|---|---|---|---|
| blocks x, w | 424, 592 | 344, 592 | 216, 592 | 24, 592 | **24, 552** | **24, 432** | **24, 352** | **24, 342** |
| stat cell w / gap | 288 / 16 | 288 / 16 | 288 / 16 | 288 / 16 | **268.54 / 14.92** | **210.16 / 11.68** | **171.24 / 9.52** | **166.38 / 9.24** |
| `stat-elapsed/value` box w | 420 | 420 | 420 | 420 | **380** | **260** | **180** | **170** |
| `stat-elapsed/sub` box w | 592 | 592 | 592 | 592 | 552 | 432 | 352 | 342 |
| cell `label` box w (widest ink 57.22) | 180 | 180 | 180 | 180 | 160.54 | 102.16 | 63.24 | 58.38 |
| min value → `avg` ink gap across the 4 cells | 152.69 | 152.69 | 152.69 | 152.69 | **132.23** | **74.85** | **35.93** | **31.07** |

The instrument subtree has **0 ink overlaps** and **0 ink outside a parent box** at every tested
width, and every text keeps its drawn ink height (labels 14.25, values 42.74, units/avgs 16.83,
elapsed 88.1 / 19.43) — no wrap down to frame 390. Floor: the widest cell label `RESISTANCE` ink
57.22 meets the `label` box `288r − 108` at `r = 0.57368`, i.e. frame **387.6** (`592r + 48`);
at 390 the slack is 1.16 px, at 400 it is 6.02 px. Below that the label wraps; no 1-up stat rule is
stored. **Outside the column, narrow-frame limits are unchanged and open:** the topbar (only
sized ≥ 1024 in the responsive pass) wraps its `name` to 2 lines at 480 / 400 and the bottom-bar
device group, anchored `right`, runs into `pause/label` at 600 (`device-0`) and 480 / 400
(`device-1` / `device-2`) — pre-existing right-anchor behaviour, not created by this card; the
subtree proof at 600 / 480 / 400 / 390 is on the instrument column.

**Cleanup.** Clones `TMP-L02-1280`, `TMP-L02-1024`, `TMP-L05-1280`, `TMP-L05-1024`,
`TMP-L05-640`, `TMP-L05-600`, `TMP-L05-480`, `TMP-L05-400`, `TMP-L05-390`, `TMP-L10-1024`
removed; page back to **170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0
dangling**; source re-read in a later call: L02 135 nodes, L05 58 nodes, L10 181 nodes — 0
geometry diffs at 1440 against the pre-write snapshots; no export files written to
`docs/penpot/exports`.

### `L05 Free ride` below 640 — bottom-bar device group yields, topbar title stays one line — 2026-12-15

Card `t_e682b209`, follow-up to `t_8c76b6c4` (the 592 instrument column now shrinks below 640).
File `V01.1`, page `Page 1` (`Root Frame`); root `L05 Free ride` at `438, 20988`, **1440 × 900**,
`frame.flex` **still `null`**, 3 direct children. L05 **60 nodes** (58 before + 2 new transparent
boards: `ride-bar-right`, `device-chips`), 3 component-instance roots unchanged; page **170
roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; L05's one interaction
(`Pause` → `DSN-14 · Paused — laptop`) is still on `bottom-bar/pause`; no export; **no master
edited**. `cmp / ride-topbar` master still reads flex padding 24/240, `name-block` minWidth `null`
and `scale-stepper` `absolute = true`; the topbar write is an instance override on L05 only. The
bottom bar is hand-built; `cmp / segmented` is only reparented as a `fix` 176 × 40 flex child (no
internal or size edit).

**a · Topbar — the title's fill gets a single-line floor.** One write on the L05 topbar instance:
`name-block.layoutChild.minWidth = 204` (`fill` unchanged). The flex row hands it
`W − 324` (24 left + 44 exit + 16 leftMargin + 240 right reserve), so 1440 / 1280 / 1024 / 600 stay
1116 / 956 / 700 / 276 as drawn. At 480 the free width is 156 and at 400 it is 76; `minWidth` clamps
the block to **204** (`84 … 288`) instead of wrapping the copy. `Sweet Spot · 40 min` stays
**one line at every width** (ink 202.71 × 32.06; at 480 it was 133.25 × 61.06, at 400 69.46 ×
90.06). The box overflows the flex content into the 240 right reserve, still 192 px inside the frame
at 480 and 112 px at 400; on L05 that reserve holds only the hidden `scale-stepper` (`visible =
false`), so there is 0 visible overlap and 0 visible ink outside the frame. The hidden stepper keeps
its `right` constraint (x 1066 / 810 at 1280 / 1024, unchanged; 386 / 266 / 186 at 600 / 480 / 400,
its 190-wide box overlapping the expanded name box at 480 / 400 but hidden). Floor: the title box
needs `84 + 204 = 288`; below 288 it wraps (Penpot has no ellipsis/line-clamp). Copy unchanged.

**b · Bottom-bar — the right cluster is a flex row; the device group yields and clips.** Two new
transparent boards inside `bottom-bar`:

- `ride-bar-right` at bar-local **`200, 0`**, width **`W − 224`** (right inset 24), height 88,
  `leftright` / `top`; flex **row**, `justifyContent: end`, `alignItems: center`, gap 0, padding 0.
- `device-chips` beneath it, flex child `fill` / `fix` with **`maxWidth 320`**, `minWidth 0`,
  `clipContent: true`, bar-local y 28, 320 × 32 on the drawn frame. The six device items move
  inside it as `left` / `top` children at device-chips-local **`0, 13` / `12, 8` / `98, 13` /
  `110, 8` / `209, 13` / `221, 8`** (dots / labels, 304 px of content + 16 px transparent right
  slack inside the 320 cap). `cmp / segmented` moves into `ride-bar-right` as `fix` 176 × 40.
  `pause` stays direct child of `bottom-bar` (`left`, `32, 20` 168 × 48); `top-border` unchanged.

`ride-bar-right`'s `justifyContent: end` anchors `segmented` at the 24 px right inset and puts all
spare width before it. Above the cap (W ≥ 720) `device-chips` holds 320 and the six items read their
drawn x; below 720 it gets exactly **`W − 400`** (the gap between `pause`'s right edge at 200 and
`segmented`'s left edge at `W − 200`) and `clipContent` trims the device group from the right. Pause
never moves; neither box crosses `pause` or `segmented`.

| measure | 1440 (drawn) | 1280 × 900 | 1024 × 900 | 600 × 900 | 480 × 900 | 400 × 900 | 390 × 900 |
|---|---|---|---|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 | 600 × 900 | 480 × 900 | 400 × 900 | 390 × 900 |
| `name-block` / `name` box w | 1116 | **956** | **700** | **276** | **204** | **204** | **204** |
| `name` ink w × h | 202.71 × 32.06 | unchanged | unchanged | **202.71 × 32.06** | **202.71 × 32.06** | **202.71 × 32.06** | **202.71 × 32.06** |
| hidden `scale-stepper` x (topbar-local) | 1226 | **1066** | **810** | **386** | **266** | **186** | **176** |
| `stat-elapsed` / `stat-grid` x, w | 424, 592 | **344, 592** | **216, 592** | **24, 552** | **24, 432** | **24, 352** | **24, 342** |
| cell-hr x / cell w | 728, 288 | **648, 288** | **520, 288** | **307.46, 268.54** | **245.84, 210.16** | **204.76, 171.24** | **199.62, 166.38** |
| `bottom-bar` (frame x, y, w) | 0, 812, 1440 | 0, 812, **1280** | 0, 812, **1024** | 0, 812, **600** | 0, 812, **480** | 0, 812, **400** | 0, 812, **390** |
| `pause` (bar-local) | 32, 20 168 × 48 | unchanged | unchanged | unchanged | unchanged | unchanged | unchanged |
| `ride-bar-right` (bar-local) w | 200, 0 1216 × 88 | 200, 0 **1056** | 200, 0 **800** | 200, 0 **376** | 200, 0 **256** | 200, 0 **176** | 200, 0 **166** |
| `device-chips` (bar-local) x, y, w, h | 920, 28, 320, 32 | **760**, 28, 320, 32 | **504**, 28, 320, 32 | **200**, 28, **200**, 32 | **200**, 28, **80**, 32 | **199.99**, 28, **0.01**, 32 | **189.99**, 28, **0.01**, 32 |
| device items (all six) visible | all 3 chips | **all 3** | **all 3** | **2 full (`device-0`, `device-1`)** | **1 partial (`device-0`)** | **0** | **0** |
| device dot/label x (bar-local) | 920 / 932 / 1018 / 1030 / 1129 / 1141 | **760 / 772 / 858 / 870 / 969 / 981** | **504 / 516 / 602 / 614 / 713 / 725** | **212 / 310** (chip 2 clipped at 400) | **212** visible (68.00 of 68.77 ink; clipped at 280) | — | — |
| `cmp / segmented` (bar-local) | 1240, 24 176 × 40 | **1080**, 24 | **824**, 24 | **400**, 24 | **280**, 24 | **200**, 24 | **190**, 24 |

**600 / 480 measurements.** At **600**: `device-chips` 200 wide → chips 0 (82) + 16 gap + chip 1
(95) = 193 fit and show fully; chip 2 (`device-2` at x 421 / dot 409) lies past the 400 right edge
and is **fully clipped**; visible text ink overlaps **0**; box / ink outside the frame **0**.
At **480**: `device-chips` 80 wide → the first chip needs 82, so `device-0` is cut by 2 px on its
box and **0.77 px** on its ink (visible ink 68.00 of 68.77 at x 212, ending at 280); `device-1`
and `device-2` are fully clipped; visible ink overlaps **0**; frame/box overflow **0**. Full first
chip needs `W − 400 ≥ 82` → frame **482**; two full chips need 193 → frame **593**; all three need
304 → frame **704** (320 cap with the 16 px slack needs frame ≥ 720). At **400** `device-chips` is
0.01 (flex floor) — all three labels clipped away, `pause` ends 200 and `segmented` starts 200
(0 gap, 0 overlap). At **390** `segmented` starts 190 and overlaps the pause box by 10 px — the
pre-existing right-anchor floor below 400, not changed here. The clipped labels keep their raw
boxes inside `device-chips`' subtree (out of the wrapper; clipped by its `clipContent`); visible
ink and visible text-overlap counts exclude them.

**1280 / 1024 regression against the recorded values.** Every value recorded for L05 in the
2026-12-15 L05 section is unchanged: topbar 1280 / 1024 wide, `bottom-rule` 1280 / 1024, `name-block`
/ `name` 956 / 700, `name` ink `84–286.71`, `exit` `24, 10` 44 × 44, hidden `scale-stepper`
`1066 / 810, 4` 190 × 56; `ride-column` 1440/1280/1024, blocks at 424 / 344 / 216 with 592, cells
288 and cell-hr x 648 / 520; `bottom-bar` `0, 812` 1280 / 1024 × 88, `pause` `32, 20` 168 × 48,
device dots/labels 760 / 772 / 858 / 870 / 969 / 981 and 504 / 516 / 602 / 614 / 713 / 725,
`segmented` 1080 / 824 at y 24.

**1440 read-back.** Baseline snapshot of the 58 pre-existing nodes (frame + 57 descendants; box +
`textBounds`) taken before the first write, diffed in a later call by shape id: **0 geometry
diffs, 0 ink diffs** (the 58 ids all still exist; 0 missing). Two new transparent boards only:
`ride-bar-right` at bar-local `200, 0` 1216 × 88 (`fills = []`, `strokes = []`, `clipContent =
false`, flex row, `justifyContent: end`, `alignItems: center`, gap 0, padding 0) and `device-chips`
at bar-local `920, 28` 320 × 32 (`fills = []`, `strokes = []`, `clipContent: true`, layout child
`fill` / `fix`, `maxWidth 320`, `minWidth 0`); 7 reparents (6 device items into `device-chips`,
`cmp / segmented` into `ride-bar-right`); 0 resizes. Frame stays `1440 × 900` at `438, 20988`,
`flex = null`, 3 direct children; `top-border` and `pause` keep their boxes; device items keep
their exact x/y at 1440.

**Off-canvas clones** (`TMP-L05-1280`, `1024`, `600`, `480`, `400`, `390`, created after the writes
at x 6000 / 7600 / 9200 / 10800 / 12400 / 14000, y 20988, measured in later calls, then deleted):
60 nodes each; box outside frame (visible) **0** at every width; visible text-ink overlaps **0** at
every width; visible ink outside frame **0** at every width. 1440 source re-read after cleanup:
frame at `438, 20988`, 60 nodes, `flex = null`, 3 direct children; page **170 roots**, **0
`TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**. No export files written to
`docs/penpot/exports`.

### Dialog shell — one fluid shell for the ten `dialog / …` frames — 2026-12-15

Card `t_6f104ce6`. File `V01.1`, page `Page 1`. **Before:** ten root boards `dialog / …` (7 phone
390 × 844, 3 laptop 1440 × 900), `frame.flex = null`, each with exactly two absolute direct
children — `scrim` (rectangle, `left` / `top`, frame-sized, `#000000` shape opacity 0.6) and `card`
(`cmp / notice-dialog` 358 × 164 at `16, 340` on the phone; `cmp / dialog` / `dialog — warning` /
`dialog — danger` 406 × 190 at `517, 355` on the laptop). Resizing a frame moved neither layer. All
ten live in the phone column (`x 0`, y 58 356…63 564) and the laptop column (`x 438`, y 64 652…66 548).

**After:** one shell component, `cmp / dialog-shell`, at `COMPONENTS`-local `1800, 3240` (page
`4206, 3332`, 390 × 844 base), and **all ten roots are instances of it** (`isComponentInstance` true,
`component = dialog-shell`) with the same boxes and positions. Page **170 roots**, `COMPONENTS`
**72** children (71 + 1), library **64** components (63 → 64), **625 interactions** (506
navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**; no export.

**The shell master** — `dialog-shell` (path `cmp`, id `0f2eba59-225c-804c-8009-19f8dec4b689`), board
390 × 844, `fills = []`, `clipContent = true`, **flex column**, `alignItems center`,
`justifyContent center`, padding 16 on all four sides, gaps 0. 0 bounding-box overlaps with the 71
other `COMPONENTS` children.

| child | type | box at 390 × 844 | layout / constraints |
| --- | --- | --- | --- |
| `scrim` | rectangle | `0, 0` 390 × 844 | **absolute** layout child (`layoutChild.absolute = true`), `leftright` + `topbottom`, fill `#000000` op 1, shape opacity 0.6, no stroke |
| `card` | instance of `cmp / notice-dialog` | `16, 340` 358 × 164 | flex child, `horizontalSizing fill`, **`maxWidth 406`**, `verticalSizing fix` |

The master's nested card ships the phone configuration: `countdown-caption` and `countdown-track`
hidden, `notice-body` `fill`/`fill` so it takes the column's 40 px remainder — the master preview is
the drawn 358 × 164 phone card. The three laptop frames `swapComponent` the nested card to `dialog`
/ `dialog — warning` / `dialog — danger` on their own instance and resize it to 406 × 190; the other
nine keep the master's `notice-dialog`.

**Why flex and not constraints on the card.** `max 406` needs `maxWidth`; a constraint cannot cap a
width. Flex column + `alignItems center` + `justifyContent center` + padding 16 encodes the rule for
every instance: `cardW = min(frameW − 32, 406)`, `cardX = (frameW − cardW) / 2`,
`cardY = (frameH − cardH) / 2`. The scrim stays on constraints as an absolute layout child and
follows every resize (proven on all 20 clones below).

**Per-frame adoption, card master and carried overrides.**

| frame | root box | card master | card box | overrides on the card | links |
| --- | --- | --- | --- | --- | --- |
| `dialog / Keep remote — phone` | `0, 61828` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels, primary `#FF6B6B` | nav → `12 Sync`, cancel close-overlay |
| `dialog / Keep local — phone` | `0, 60960` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels, primary `#FF6B6B` | nav → `12 Sync`, cancel close-overlay |
| `dialog / Turn sync off — phone` | `0, 63564` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels, primary `#FF6B6B` | nav → `12 Sync`, cancel close-overlay |
| `dialog / Replace key — phone` | `0, 59224` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels, primary `#FF6B6B` | nav → `12 Sync`, cancel close-overlay |
| `dialog / Disconnect sync — phone` | `0, 62696` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels, primary `#FF6B6B` | nav → `12 Sync`, cancel close-overlay |
| `dialog / Detach — phone` | `0, 58356` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels, primary `#FF6B6B` | nav → `DSN-07 · Disconnect — queue — phone`, cancel close-overlay |
| `dialog / Repair — phone` | `0, 60092` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 | title, body, 2 labels (primary keeps the accent `#5B8CFF`) | nav → `12 Sync`, cancel close-overlay |
| `dialog / Merge ride — laptop` | `438, 65600` 1440 × 900 | `dialog` | `517, 355` 406 × 190 | title, line, btn-2 label | btn-1 close-overlay, btn-2 → `DSN-06 · Merged ride — laptop` |
| `dialog / Restore — laptop` | `438, 64652` 1440 × 900 | `dialog — warning` | `517, 355` 406 × 190 | title, line, btn-2 label | btn-1 close-overlay, btn-2 → `DSN-08 · Data & privacy — laptop` |
| `dialog / Forget device — laptop` | `438, 66548` 1440 × 900 | `dialog — danger` | `517, 355` 406 × 190 | title, line, btn-2 label | btn-1 close-overlay, btn-2 → `L08 Devices` |

All seven phone cards also hide `head/severity-icon` (master shows it) and hide the two countdown
children; the card's body takes the remaining height (40). 20 outgoing links (10 navigate-to + 10
close-overlay), each control exactly one.

**Drawn-size delta: 0 visible diffs on all ten.** A snapshot of all ten card subtrees (every node's
`parentX/parentY/w/h`, `textBounds`, `characters`, `fontSize/fontWeight`, fills, strokes, `visible`,
interactions) was taken immediately before the migration and diffed by path in later calls after
migration and after cleanup: **0 visible geometry diffs, 0 ink diffs, 0 text/fill/interaction diffs**.
The only difference anywhere is on the hidden `countdown-caption` / `countdown-track`
(`visible = false`): they keep the master's flex slot (`py 186 / 210`) instead of the pre-hide
position they held in the old copies (`160 / 184`); both are invisible, 0 painted pixels.

**16 incoming open-overlay links were dropped by removing the old dialog boards — restored.** The ten
dialog boards are the *destinations* of 16 `open-overlay` links on other frames. Deleting an old
dialog board made Penpot silently drop every interaction pointing at it (page went 625 → 609: −16
open-overlay, 0 dangling), which the first post-migration count exposed (`609 = 506 / 69 / 34`). The
16 source controls were re-read against `dialogs.md` / `button-audit.md` and re-wired to the new
shell instances (`click → open-overlay`, `position: center`, same convention as `btn-add-device`):

| source control | → dialog |
| --- | --- |
| `12 Sync/action-disconnect`; `DSN-07 · Conflict/background>action-disconnect`; `DSN-07 · Conflict/sheet>action-detach`; `DSN-07 · Upload failed…/background>action-disconnect`; `DSN-07 · Disconnect — queue…/background>action-disconnect`; `DSN-07 · Credential rejected…/background>action-disconnect` | `dialog / Detach — phone` (6) |
| `DSN-07 · Conflict/sheet>action-primary` (`Keep local`) | `dialog / Keep local — phone` |
| `DSN-07 · Conflict/sheet>action-secondary` (`Keep remote`) | `dialog / Keep remote — phone` |
| `DSN-07 · Credential rejected/sheet>action-primary` (`Replace key`) | `dialog / Replace key — phone` |
| `DSN-07 · Credential rejected/sheet>action-secondary` (`Turn sync off`) | `dialog / Turn sync off — phone` |
| `DSN-07 · Upload failed…/sheet>action-secondary` (`Repair`) | `dialog / Repair — phone` |
| `DSN-07 · Disconnect — queue…/sheet>action-secondary` (`Disconnect`) | `dialog / Disconnect sync — phone` |
| `DSN-08 · Backup & restore — laptop/cmp / button-secondary` (`Restore`) | `dialog / Restore — laptop` |
| `DSN-06 · Duplicate ride — laptop/cmp / dialog — form>actions>row-split>btn-2` (`Merge into one`) | `dialog / Merge ride — laptop` |
| `DSN-01 · Devices — roles and states` and `DSN-01 · Device fault — laptop` → `cmp / detail-panel>panel-footer>btn-forget` | `dialog / Forget device — laptop` (2) |

Read back: **625** interactions (506 / 85 / 34), 0 dangling, every one of the 16 controls carries
exactly one link whose destination id resolves to the new shell instance. Incoming per dialog:
Detach 6, Forget device 2, the other eight 1 each — matches the `dialogs.md` source table.
**Rule for any future board swap: replacing a board changes its shape id and silently drops every
incoming interaction — re-wire the sources before the old board is removed.**

**Off-canvas clones — phone: `320 × 844` and `480 × 844`; laptop: `1280 × 900` and `1024 × 900`.**
All 20 were cloned from the migrated frames (`f.clone()`), positioned at `x ≥ 9000, y ≥ 80000`,
resized, measured in separate calls, and deleted. All seven phone frames measure identically, all
three laptop frames identically; 0 ink outside the card and 0 ink outside the frame on all 20.

| measure (phone, 7 frames) | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
| --- | --- | --- | --- |
| frame / `scrim` | 390 × 844 | **320 × 844** | **480 × 844** |
| `card` | `16, 340` 358 × 164 | `16, 340` **288 × 164** | `37, 340` **406 × 164** |
| card inner box (`head` / `notice-body` / `actions`) | 326 | **256** | **374** |
| `action-primary` / `action-secondary` | 159 / 159 at 0 / 167 | **124 / 124 at 0 / 132** | **183 / 183 at 0 / 191** |
| widest title ink (in 256 / 374 box) | 109.94…193.30 | **193.30** (`Disconnect Intervals.icu?`) | unchanged |
| widest body ink (in 40-high box) | 197.79…281.94 | **245.93**, 2 lines (37.42 high) | unchanged |
| widest primary label ink (in 124 box) | 71.30…87.94 | **87.94** | unchanged |

At 320 the card hits the 16 px inset floor (`390 − 32 = 358 > 320 − 32 = 288`); at 480 it hits the
cap (`min(448, 406) = 406`, centred at `(480 − 406) / 2 = 37`). The body ink stays within its
40 px box at 320 (2 lines, 37.42 high) for all seven copies.

| measure (laptop, 3 frames) | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
| --- | --- | --- | --- |
| frame / `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `card` | `517, 355` 406 × 190 | `437, 355` **406 × 190** | `309, 355` **406 × 190** |
| `head` / `body` / `rule` / `actions` | 358 at x 24 | unchanged | unchanged |
| `btn-1` / `btn-2` | 171 / 171 at 0 / 187 | unchanged | unchanged |

The dialogs never grow past 406; at 1280/1024 they stay 406 wide and re-centre (`(W − 406) / 2`), y
355 unchanged (vertical centre of 900).

**Height proof** (two more clones, measured then deleted): `390 × 927` → scrim 390 × 927, card
`16, 381.5` 358 × 164 (centre 463.5 = 927 / 2); `1440 × 1200` → scrim 1440 × 1200, card `517, 505`
406 × 190 (centre 600 = 1200 / 2). The card stays vertically centred and the scrim fills the taller
frame.

**Cleanup.** 22 clones (`TMP-P0-320` … `TMP-P9-480`, 20 width clones + `TMP-P0-H`, `TMP-L1-H`)
removed; page back to **170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0
dangling**; the ten dialog roots re-read after cleanup as `dialog-shell` instances with their drawn
boxes; no export files written to `docs/penpot/exports`.

**Traps this pass measured (Penpot API).**

- **`resize()` on a flex child resets `layoutChild.horizontalSizing` to `fix`.** Set `fill` +
  `maxWidth 406` *after* the final `card.resize(...)`; doing it before leaves the card at 358 wide at
  a 320 frame (measured: `px −19`, centred overflow) and the `fill` read-back looks right until the
  resize.
- **`swapComponent()` renames the nested instance to the master's path name** (`cmp / dialog`,
  `cmp / notice-dialog`); set `name = 'card'` back, or any later `find(c => c.name === 'card')` fails.
- **A `fills` override on a nested card child needs the full `Fill` object** (`fillColor`,
  `fillOpacity`, `fillColorGradient`, `fillColorRefFile`, `fillColorRefId`, `fillImage`) — the short
  `{fillColor, fillOpacity}` object reports success and is discarded — **and a write issued in the
  same call that created the shell instance was dropped on save**: the five `#FF6B6B` phone cards
  needed the override re-applied in a later call, then read back.
- **Hidden children keep the master's flex slot** on instances (`countdown-caption` / `-track` at
  `py 186 / 210`); do not compare their box against the pre-hide drawing.
- The nested card's height is a per-instance override (`164` phone / `190` laptop) with
  `verticalSizing fix`; width is never overridden — it comes from the shell's flex rule.
- `dialog — form` and the other sheet frames using it are untouched; no existing master was edited
  (the shell only nests `notice-dialog` / `dialog` / `dialog — warning` / `dialog — danger`).

### Laptop shell — one fluid shell for the six DSN-10 laptop frames — 2026-12-15

Card `t_0a00a50d`. File `V01.1`, page `Page 1`. **Before:** six root boards, 1440 × 900,
`frame.flex = null`, each with exactly three absolute direct children — `cmp / nav-rail` (0,0
240 × 900, `left` / `top`), `cmp / screen-header` (0,0 1440 × 64, `left` / `top`) and `content`
(264,64 1152 × 826 — `failover` 1152 × 824 — `left` / `topbottom`). Resizing left the header 1440
wide, the rail 900 high and the content 1152 wide; the six were the only laptop frames that still
needed the shell-family card (`L01`…`L10`, `DSN-09` carry their two shell-instance writes already).

**After:** one component **`cmp / laptop-shell`** (path `cmp`, id `0f2eba59-225c-804c-8009-19fc21e78278`,
master **1440 × 900** at `COMPONENTS`-local `60, 5420` = page `2466, 5512`; `COMPONENTS` grown
5250 → 6500 high, 72 → **73** children, library 64 → **65** components), and **each of the six
frames carries one `cmp / laptop-shell` instance as its first child** plus its own `content` board
above it. Direct children are now `cmp / laptop-shell` + `content`. Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**;
no export; **no existing master was edited** (no change to `cmp / nav-rail`, `cmp / screen-header`
or their 40 + 48 other copies).

**The shell master — two nested instances, no flex on the root.** `fills = []`, `clipContent = true`,
no layout: the composition is layered (the header spans the full frame *over* the rail's top-left
corner — its `back` sits at 264 = 240 rail + 24, its `bottom-rule` crosses the rail), so the three
slices of the frame are constraints, not a flex row.

| child | nested component | box at 1440 × 900 | constraints | on resize |
| --- | --- | --- | --- | --- |
| `nav-rail` | `cmp / nav-rail` | `0, 0` 240 × 900 | `left` + `topbottom` — **fixed 240 wide**, height fills | 240 × 1200 at a 1200-high frame; its own flex column absorbs the height (`spacer` 468 → 768, `rail-foot` y 724 → 1024) |
| `screen-header` | `cmp / screen-header` | `0, 0` 1440 × 64 | **`leftright`** + `top` — width fills, height 64 | 1280 / 1024 wide; its flex row shrinks `title-block` (1036 → 876 → 620) and keeps `menu-slot` 24 from the right edge |

Inside the master's nested header and rail, four instance overrides make the chrome follow:
`nav-edge` vertical **`topbottom`** (the hairline spans 1200 at a 1200-high frame), `bottom-rule`
horizontal **`leftright`** (spans the resized header), `nav-item-5/active-bar` visible +
`nav-item-3/active-bar` hidden (these screens light **Settings**, the master ships History),
`title` = `Cluster`, `subtitle` hidden. The two hairline constraints are on the nested instance
*children*, so the fix reaches every shell instance without touching the two masters.

**`content` is the frame's own board, not a child of the master.** A component copy refuses
structural children — probed: `appendChild` on an instance **and** on an instance's child board both
throw `Cannot change the structure of a component copy` — so a per-frame body cannot live in the
shell master. The shell owns the chrome (the two nested instances); each frame's `content` stays its
own child at the shell's slot: **`264, 64`, `leftright` + `topbottom`** (right inset 24, bottom inset
10 — `failover` 12) → 1152 @ 1440, 992 @ 1280, 736 @ 1024, and it grows with the frame height. This
is the documented split (master = what every instance shares, per-frame part above the instance).

**Why the root is not the instance.** In the dialog shell the varying part (`card`) was itself a
library component that could be nested and `swapComponent`-ed, so the dialog roots became shell
instances. Here the varying part is a hand-built 96–127-node body; making six single-use content
components would break the library's sharing convention (every component currently has ≥ 2
instances). The frame root stays the frame board; the shell instance covers its chrome.

**Per-frame adoption — 6 of 6, roots keep their ids and links.** Each frame: `comp.instance()` →
`appendChild` → `setParentXY(0, 0)` → `insertChild(0)` (under `content`), `name = 'cmp / laptop-shell'`,
`leftright` / `topbottom`, `title = 'Cluster'`, `subtitle` from the drawn frame, old `cmp / nav-rail`
and `cmp / screen-header` instances removed, `content` `left` → `leftright` (vertical `topbottom`
already there), and the `content` blocks `fix` → **`fill`** on `read-only` and `take over` (4 each;
the other four already filled — that inconsistency is gone).

| frame | page | content | subtitle | menu-dot opacity |
| --- | --- | --- | --- | --- |
| `— read-only — laptop` | `438, 44880` | `264, 64` 1152 × 826 | `controlled by Pixel 8 · phone` | 0.35 |
| `— take over — laptop` | `438, 48672` | 1152 × 826 | hidden | 0.35 |
| `— failover — laptop` | `438, 38244` | 1152 × 824 | hidden | 1.0 |
| `— reconverged — laptop` | `438, 45828` | 1152 × 826 | `reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8` | 1.0 |
| `— proposal — laptop` | `438, 43932` | 1152 × 826 | `FTP edit proposed by this device · held for Pixel 8 · Main` | 0.35 |
| `— claim conflict — laptop` | `438, 36348` | 1152 × 826 | `Tab S6 claimed the trainer · refused 17:38:22 · Tab S6 reads now` | 1.0 |

`content` blocks are unchanged in height (220 / 62 / 224 / 290; `quorum` 90 and `replica` 200 on
`claim conflict`; `failover` adds the 56 notice band + 4 gap, 224 replica). **7 prototype links per
frame** live on the shell instance's nested children — `nav-item-1…5` → `L03 Ride` / `L01 Workouts` /
`L12 History` / `L08 Devices` / `L07 Settings`, `back` → `DSN-10 · Cluster — laptop`, `menu-slot` →
open-overlay `menu / Overflow — laptop` — and the master carries **0** links (see traps).

**Drawn-size delta: 0 on all six.** Snapshot of all six subtrees immediately before the migration
(991 nodes: 176 / 176 / 173 / 165 / 156 / 145), diffed by path after migration and again after
cleanup (old chrome paths mapped to the shell's nested paths): **0 geometry diffs** (px/py/w/h within
0.02), **0 ink diffs** (`textBounds`), **0 text / fill / visibility / interaction diffs**. Only
differences: the shell instance node itself (+1 node per frame: two instances replaced by one
instance containing the two) and `menu-slot/dot` opacity `null → 1` on `failover` / `reconverged` /
`claim conflict` (same painted value).

**Off-canvas clones — 12 (`1280 × 900` and `1024 × 900` per frame), measured in a separate call
then deleted.** All six read identically (`failover` content height 824):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
| --- | --- | --- | --- |
| frame / `cmp / laptop-shell` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `screen-header` | `0, 0` 1440 × 64 | **1280 × 64** | **1024 × 64** |
| `bottom-rule` | `0, 63` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `back` | `264, 10` 44 × 44 | unchanged | unchanged |
| `title-block` / `title` / `subtitle` box | `324, 6` 1036 × 52 | **876** | **620** |
| `menu-slot` | `1376, 12` 40 × 40 | **1216** | **960** |
| `content` | `264, 64` 1152 × 826 | `264, 64` **992 × 826** | `264, 64` **736 × 826** |
| `content` blocks (all `fill`) | 1152 | **992** | **736** |

The header keeps its 264 left inset and its 24 right inset, the rail keeps 240, the content keeps
its 24 right inset (`264 … frame − 24`) and its 10 / 12 bottom inset.

**Height proof** (`read-only` clone at `1440 × 1200`, measured, deleted): `nav-rail` **240 × 1200**,
`nav-edge` **1 × 1200**, `spacer` 468 → **768**, `rail-foot` y 724 → **1024** (bottom 1146, inset 54);
`screen-header` stays 64 high with `title-block` 1036; `content` `264, 64` **1152 × 1126** (bottom
inset 10), its `gap / section-top` 0 → **60** (max 60) and the blocks keep 220 / 62 / 224 / 290.

**Findings — left open, not created here.**

- **The shell is fluid; the frame bodies are not yet.** `content` and its `blk-*` blocks follow, but
  the blocks' children stay absolute at the drawn 1152 (rows `cluster-row-wide` instances, rules,
  `cap-*` captions, `failover`'s `notice-band` 1152). Visible nodes outside the frame at 1024 / 1280:
  read-only 63 / 40, take over 62 / 39, failover 63 / 42, reconverged 58 / 37, proposal 52 / 36,
  claim conflict 48 / 34. Those are the queued body cards (`t_34e2707d` cap block, the DSN-10
  responsive cards) — "shell fluid" is not "frame responsive".
- **Menu-dot opacity disagrees across the six.** `read-only` / `take over` / `proposal` draw the three
  `menu-slot/dot` rectangles at **0.35**, `failover` / `reconverged` / `claim conflict` at **1.0**;
  the `cmp / screen-header` master and its other 40 copies are 1.0. Delta 0 was kept (the 0.35 is a
  per-instance override on those three shell instances); the master shell ships 1.0. Operator
  decision: unify to the master default (1.0) or to 0.35.
- **Hidden `subtitle` on `take over` / `failover`** keeps its drawn 1036-wide box at 1280 / 1024 (the
  header flex row skips hidden children), i.e. it lands outside the resized header — renders
  nothing; the documented hidden-child trap, unchanged.

**Traps this pass measured (Penpot API).**

- **A component copy refuses structural children** — `appendChild` on an instance and on an
  instance's child board both throw `Value not valid: Cannot change the structure of a component
  copy`. That is why per-frame content cannot be a slice of the shell master.
- **Interactions on a master's nested children are copied into instances at instantiation, and
  survive their removal from the master.** The master was built with the 7 links (so each
  `comp.instance()` came with 5 nav + `back` + `menu-slot` wired), then the 7 were removed from the
  master: the six frames kept 7 each (42) and the page total returned to **625** (506 / 85 / 34),
  with the master at 0 so the `COMPONENTS` board carries no links.
- **A master opacity write reaches the instances one call later, and an instance write in the same
  call as a master write is dropped.** `menu-slot/dot` set to 0.35 on the master read back `null` on
  the existing instance in the same call, `0.35` in the next call; the per-frame 0.35 overrides had
  to be written in a separate call (the same-call write read back 1).
- **Constraint overrides live on the nested instance, not the master.** `nav-edge` `topbottom` and
  `bottom-rule` `leftright` are set on the shell master's nested instances; `cmp / nav-rail` and
  `cmp / screen-header` masters still carry `top` / `left` on those two shapes — the family fix for
  the other 48 copies stays open as recorded above.
- The shell master sits on `COMPONENTS` at local `60, 5420`; `COMPONENTS` was grown to 2600 × 6500
  (was 5250 high) and 0 bounding-box overlaps with the 72 other children and with page roots.

### Sheet shell — one fluid shell for the ten sheet frames — 2026-12-15

Card `t_86a1ed02`. File `V01.1`, page `Page 1`. **Before:** ten root boards whose anatomy is
*background content + `scrim` + `sheet`*, both layers absolute at `left` / `top` so a resize moved
neither. Six of them are the `sheet / …` frames: the phone two (`sheet / Export — phone`,
`sheet / Pair as control — phone`) carry a full-bleed bottom-flush `cmp / sheet` (phone variant,
`#161B22`, 390 wide, 272 / 380 high) and the laptop four (`sheet / Export — laptop`,
`sheet / Add device — laptop`, `sheet / Pair as control — laptop`, `sheet / Change role — laptop`)
carry the laptop variant (406 wide, radius 12, `#1F2630`, centred at `517`, 276 / 324 high); on all
six the section labels, `segmented` groups and captions had already been lifted out of the copy and
sit as frame children above it. The other four are the DSN-07 phone states (`DSN-07 · Conflict —
phone`, `DSN-07 · Upload failed — retry and repair — phone`, `DSN-07 · Disconnect — queue — phone`,
`DSN-07 · Credential rejected — phone`) with `background` + `scrim` + a hand-built `sheet` card
(358 wide at 16, radius 12, `#1F2630`, vertically centred: 286 high on Conflict, 316 on the other
three).

**After:** one component **`cmp / sheet-shell`** (path `cmp`, id
`0f2eba59-225c-804c-8009-1a00d5b91667`, master board `cmp / sheet-shell` id
`0f2eba59-225c-804c-8009-1a00d507aa20`) at `COMPONENTS`-local `1560, 5420` (page `3966, 5512`),
**390 × 844** base, `fills = []`, `clipContent = true`, **no layout**; `COMPONENTS` stays
**2600 × 6500** with **74** children (73 → 74), library **66** components (65 → 66), 0 bounding-box
overlaps with the 73 other children or with any page root. All ten frames carry one `sheet-shell`
instance filling the frame (`leftright` + `topbottom`). Page **170 roots**, **625 interactions**
(506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**; no export;
**no existing master edited** (only the two `cmp / sheet` variant instances are used, not changed).

**The shell master.**

| child | type | box at 390 × 844 | constraints | on resize |
| --- | --- | --- | --- | --- |
| `scrim` | rectangle | `0, 0` 390 × 844 | `leftright` + `topbottom` | fills the frame at every size |
| `sheet` | nested instance of `cmp / sheet` (variant `Breakpoint: phone`) | `0, 464` 390 × 380 | `leftright` + `bottom` | **width fills, bottom edge pinned**, height fixed |

`scrim` paints `#000000` fill op 1 at shape opacity 0.6, no stroke. The shell master carries **0
prototype links** (the links sit on each shell instance's nested sheet children).

**Per frame, the nested `sheet` is configured on the instance** — the same surface that was already
there, now inside the shell:

| frame | nested variant | nested box | nested constraints | shell instance |
| --- | --- | --- | --- | --- |
| `sheet / Export — phone` | phone | `0, 572` 390 × 272 | `leftright` + `bottom` | `0, 0` 390 × 844 |
| `sheet / Pair as control — phone` | phone | `0, 464` 390 × 380 | `leftright` + `bottom` | `0, 0` 390 × 844 |
| `sheet / Export — laptop` | laptop | `517, 312` 406 × 276 | `center` + `center` | `0, 0` 1440 × 900 |
| `sheet / Add device — laptop` | laptop | `517, 288` 406 × 324 | `center` + `center` | `0, 0` 1440 × 900 |
| `sheet / Pair as control — laptop` | laptop | `517, 312` 406 × 276 | `center` + `center` | `0, 0` 1440 × 900 |
| `sheet / Change role — laptop` | laptop | `517, 312` 406 × 276 | `center` + `center` | `0, 0` 1440 × 900 |

The laptop four switch the nested instance with `sheet.switchVariant(0, 'laptop')` (the component is
a variant group `Breakpoint`; the library list exposes only the main variant). Per-frame overrides
carried over from the old instance by name-path: `head/title`, `line`, `btn-action/label` (phone) /
`actions/btn-primary/label` (laptop); links: phone `head/cancel` + `head/close` close-overlay and
`btn-action` navigate-to (`DSN-11 · Exporting — phone`, `DSN-01 · Pair — scanning`); laptop
`head/close` + `actions/btn-cancel` close-overlay and `actions/btn-primary` navigate-to
(`DSN-11 · Exporting — laptop`, `L08 Devices` ×2, `DSN-01 · Devices — roles and states`). Removing
the old `cmp / sheet` instance dropped its links; they were re-added from the pre-migration snapshot
and the page total stayed **625** with per-frame counts unchanged (4 / 3 / 10 / 10 / 10 / 10).

**The lifted content follows the sheet.** The section labels, `segmented` groups and captions above
the instance got the constraint pair that matches the nested sheet: phone frames `leftright` +
`bottom` (16 px gutters, glued to the sheet's top because the sheet is bottom-pinned at a fixed
height), laptop frames `center` + `center` (a 358-wide block centred on the same axis as the
406-wide sheet, so it keeps its 24 px inset from the sheet's left edge at every width).

**The four DSN-07 frames — shell for the scrim, the frame's own card in a flex slot.** Their `sheet`
is a hand-built card in two distinct anatomies (Conflict: `cap-local` / `val-local` / `cap-remote` /
`val-remote` columns + rule + two actions + `action-detach`; the other three: `rule-top`, three
`row-label-n` / `row-value-n` rows, `rule-bottom`, two actions, `footnote`) and is not a library
component. A component copy refuses structural children, so the card cannot be nested in
`sheet-shell`; it stays the frame's own. Per DSN-07 frame: direct children `background`,
`sheet-shell` (`0, 0` 390 × 844, `leftright` + `topbottom`; its nested `sheet` is **hidden**
(`visible = false`, not removed — a copy refuses structural edits)), and **`sheet-slot`** — a
frame-level flex board (`0, 0` 390 × 844, `fills = []`, `clipContent = false`, flex column,
`alignItems center`, `justifyContent center`, padding 16, `leftright` + `topbottom`) that holds the
card as a flex child (`horizontalSizing fill`, `maxWidth 406`, `verticalSizing fix`). That is the
dialog-shell card rule exactly: `w = min(frameW − 32, 406)` centred on both axes. Drawn boxes are
unchanged: card `16, 279` 358 × 286 (Conflict) and `16, 264` 358 × 316 (the three others).

**Drawn-size delta.** A snapshot of all ten subtrees immediately before the migration (1,293 nodes:
82 / 162 / 247 / 125 / 247 / 89 on the six sheets, 84 / 85 / 86 / 86 on the four DSN-07 frames) was
path-diffed after migration (old `scrim` + `cmp / sheet` mapped onto `sheet-shell/scrim` and
`sheet-shell/sheet`, `sheet-slot` flattened to its card):

- six `sheet / …` frames: **0 geometry, ink, text, fill, stroke, visibility or interaction diffs**
  (one subpixel re-flow: `Export — laptop` `sheet/spacer` y 66 → 65.99 from the 276.0000093 sheet
  height);
- four `DSN-07` frames: **0 text / fill / stroke / visibility / interaction diffs**, card box y
  279 / 263.999 / 264 / 263.998 against drawn 279 / 264, text ink boxes within **0.031 px** (the
  flex slot centres against the frame's 843.999958 height).

**Off-canvas clones — 20 in total (phone 320/480, laptop 1280/1024), measured in a separate call
then deleted.**

| measure (phone `sheet / …`) | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
| --- | --- | --- | --- |
| frame / `sheet-shell` / `scrim` | 390 × 844 | **320 × 844** | **480 × 844** |
| nested `sheet` | `0, 464` / `0, 572`, 390 wide | `0, 464` / `0, 572`, **320 wide** | `0, 464` / `0, 572`, **480 wide** |
| sheet chrome (`head`, `line`, `spacer`, `rule`, `btn-action`) | 358 at 16 | **288** | **448** |
| `grabber` / `home-indicator` | 177 (centred) | **142 (centred)** | **222 (centred)** |
| lifted content | 16, 358 wide | **16, 288 wide** | **16, 448 wide** |

The bottom edge stays pinned (`y 464` / `572`, sheet bottom = 844), the 16 px insets hold at 320,
and the phone variant's grabber / home-indicator stay centred through the sheet's own flex column
(`alignItems center` — no master edit needed).

| measure (laptop `sheet / …`) | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
| --- | --- | --- | --- |
| frame / `sheet-shell` / `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| nested `sheet` | `517, 312` / `288`, 406 wide | **`437, 312` / `288`, 406** | **`309, 312` / `288`, 406** |
| sheet inner (`head` … `actions`) | 358 at 24 | unchanged | unchanged |
| lifted content | `541, 396` 358 wide | **`461, 396` 358** | **`333, 396` 358** |

`center` + `center` re-centres the 406-wide sheet on both axes at any width (`(W − 406) / 2`), the
sheet keeps 406 (the dialog cap) and the lifted block stays exactly 24 px inside its left edge
(461 = 437 + 24; 333 = 309 + 24). Vertically centred sheets keep y 312 / 288.

| measure (DSN-07 cards) | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
| --- | --- | --- | --- |
| frame / `sheet-slot` / `scrim` | 390 × 844 | **320 × 844** | **480 × 844** |
| `sheet` card | `16, 279` 358 × 286 · `16, 264` 358 × 316 | **`16, 279` 288 × 286 · `16, 264` 288 × 316** | **`37, 279` 406 × 286 · `37, 264` 406 × 316** |
| nested shell `sheet` | hidden | hidden | hidden |

At 320 the card shrinks to the 16 px gutters (288); at 480 it caps at 406 and re-centres
(`(480 − 406) / 2 = 37`). Heights and vertical centring unchanged.

**Findings — left open, not created here.**

- **The shell is fluid; the frames' backgrounds are not.** Visible nodes outside the frame on the
  clones: laptop at 1280 / 1024 — Export 23 / 26, Add device 6 / 10, Pair as control 5 / 26, Change
  role 21 / 25 (their `cmp / screen-header` / `cmp / nav-rail` / `nav` instances still at drawn
  1440 / 240, `readiness-strip` / `table` 808, `detail-panel` 320 at 1096, `table-backdrop` 1152,
  body rows 1152); phone at 320 — Export 27, Pair as control 27 (`cmp / screen-header-phone` and
  the pref / perm / tile blocks 358 wide at 16, `cmp / bottom-bar-2` 390 wide); DSN-07 at 320 —
  37 / 37 / 38 / 38 (`background` board is 390 wide). 0 outside at 480 on both phones. "Shell
  fluid" is not "frame responsive".
- **DSN-07 card bodies stay absolute.** Card children (`title`, `body`, rows, labels) keep their
  drawn 326-wide boxes at x 16: at 320 the card is 288 wide and that content is 38 px wider than
  its card; at 480 the card is 406 wide with the content still 326. Same class as the `sheet /`
  lifted content (`segmented` cells keep their 119/119/120 at 448). Both belong to the card/body
  work, not to the shell.
- **DSN-07 cards are hand-built and not nested.** Two anatomies, no library component, a component
  copy refuses structural children, and the variant-group API (`addVariantProperty`) is absent —
  so they stay frame-level inside `sheet-slot` and the shell instance's nested `sheet` is hidden on
  those four. Promoting them to a master (or merging the two anatomies) is an operator decision.
- **No export files written** to `docs/penpot/exports`.

**Traps this pass measured (Penpot API).**

- **`switchVariant(pos: number, value: string)` is positional** — `sheet.switchVariant(0, 'laptop')`
  with the property's index and the value string. `switchVariant({Breakpoint: 'laptop'})` throws
  `Value not valid: [object Object]. Code: :pos`; `switchVariant('Breakpoint', 'laptop')` throws
  `Value not valid: Breakpoint. Code: :pos`. It keeps the instance name (`sheet`). The library's
  `components` list exposes only the main variant (`variantProps {Breakpoint: 'phone'}`); the
  laptop variant's component id (`…16de2aabe00b`) is only reachable via the instance.
- **A constraint write on a shell instance in the same call that created it is dropped** — the
  newly created instance read back `left` / `top` after `leftright` / `topbottom` was assigned; the
  same write in the next call stuck. Constraint writes on the nested `sheet` and on plain frame
  children did stick in the same call.
- **`Array.from(parent.children).indexOf(shape)` is −1**: `insertChild(indexOf(oldSheet), slot)`
  lands the slot at index 0 (the DSN-07 z-order came out `sheet-slot, background, sheet-shell` and
  had to be re-ordered with `insertChild(0/1/2, …)`). Keep an `Array.from` snapshot taken *before*
  the siblings are removed and always re-read the order.
- **Insert the shell instance at the old `scrim` index, then remove the old `scrim` and the old
  `cmp / sheet` instance** — the shell must sit under the lifted content and above the background.
- **The nested sheet inherits the shell resize through its master constraints** (`leftright` +
  `bottom`): after the shell instance was resized to 1440 × 900 the phone-variant sheet had
  stretched to 1440 wide at y 520. Order that works: `switchVariant(0, 'laptop')`, `resize(406, h)`,
  `setParentXY(517, y)`, then the constraint override `center` + `center`.
- **Bulk frame-level writes that throw leave the earlier frames applied** — the first laptop batch
  died in `switchVariant` with the shell instance already inserted and the old `scrim` / `cmp / sheet`
  still present; re-read the frame before resuming instead of re-running the loop.

## Cluster block: `cmp / cluster-block` for the five DSN-10 cluster frames (2026-12-15)

Five DSN-10 laptop frames (`DSN-10 · Cluster — pairing request / peripheral lost / controller
change / link step / share blocked — laptop`, root boxes `438, 42036` / `42984` / `37296` / `40140`
/ `47724`, 1440 × 900) carried the same hand-built 36-child body (`sec-members`, `rule-sec-members`,
`cap-members-0..5`, `member-0..2`, `sec-quorum`, `rule-sec-quorum`, `cmp / chip-status`,
`store-line`, `sec-leases`, `rule-sec-leases`, `cap-leases-0..5`, `lease-0..2`, `sec-replica`,
`rule-sec-replica`, `cap-replica-0..3,5`, `replica-0..2`). Built once as `cmp / cluster-block` on
`COMPONENTS` (local `60, 6420`, page `2466, 6512`, 1152 × 774; board grown 2600 × 6500 → 2600 ×
7400, children 74 → 75, library 66 → 67, 0 overlaps) and instantiated on all five at `264, 124`
1152 × 774, `leftright` + `top` (right inset 24); the 36 old children removed on each frame.

**Block structure.** Flex column, gap 0, `fills = []`, `clipContent = false`. 19 flow children:
section labels `sec-members` / `sec-quorum` / `sec-replica` (`fix`), `store-line` and `sec-leases`
(`fill`), four 1 px rules and the nine row boards (`fill`), the nested `cmp / chip-status` instance
(`fix`); the gap to each child is its `topMargin` (4 / 10 / 13 / 27 / 31 — the zero where the
previous child is a row). The **9 rows** are clean `cmp / cluster-row-wide` instances (nested
master untouched) with the row text overwritten from the drawn frame, and 5 dot fill overrides
(`member-1`, `replica-1` `#a7b1c0`; `member-2`, `replica-2` `#f5a524`; `lease-2` `#ff6b6b`; the
other four keep the master's `#3dd68c`). 17 **captions** are absolute on the drawn grid (y 36 / 360 /
588, x 24 / 336 / 448 / 676 / 908 / 1024): columns 0–3 `left`, the trailing `cap-members-4/-5`,
`cap-leases-4/-5`, `cap-replica-5` `right` — box insets 44 / −72 so that at width W the caption ink
sits at `W − 244` / `W − 128`, the `fence` / `state` cell x.

**Per-frame overrides — the block is identical on the five except these 8 text values**
(from the pre-edit snapshot, re-applied after the master rows were rebuilt):
`controller change` — `member-0/controls` `—`, `member-1/controls` `controls Trainer`,
`lease-0/controls` `Pixel 8 · control`; `link step` — `lease-0/name` `Trainer · Tacx NEO 2T · ●●○ ·
−71 dBm`; `share blocked` — `sec-replica`, the same `lease-0/name`, `replica-1/state` `blocked`,
`replica-2/controls` `snapshot stops 1.2/1.8 MB`, `replica-2/state` `blocked`. `pairing request`
and `peripheral lost` carry none.

**Drawn-size delta.** Pre-edit snapshot of the five subtrees (167 nodes each, stored in the plugin
`storage`) path-diffed after adoption: **0 geometry, ink, text, fill, visibility or interaction
diffs** on all five — max box / ink delta **0.002 px**, 164 unique paths plus the three
`screen-header/menu-slot/dot` compared by index. Page **170 roots**, **625 interactions**
(506 / 85 / 34), **0 dangling**, **0 `TMP-`**, no export. The final text overrides and the 5 dot
fills were re-read in a later call (a write read back in the same call is not a proof).

**Off-canvas clones — 10 (5 frames × 1280 / 1024), measured in a later call, then deleted.**

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
| --- | --- | --- | --- |
| frame / `cluster-block` | 1440, block `264, 124` 1152 × 774 | **1280, block `264, 124` 992 × 774** | **1024, block `264, 124` 736 × 774** |
| rows `member-0..replica-2` / 4 rules | 1152 × 56 / 1152 × 1 | **992 × 56 / 992 × 1** | **736 × 56 / 736 × 1** |
| `name` / `role` / `owns` cell (frame x) | 288 / 600 / 712 (w 300 / 104 / 216) | same | same |
| `controls` cell | x 940, w 216 | x 940, **w 56** | **x 740, w 200** (clamped) |
| `fence` / `state` cell | x 1172 / 1288, w 104 / 124 | **1012 / 1128** | **756 / 872** |
| caption ink `cap-members-0/3/4/5` | 288 / 940 / 1172 / 1288 | 288 / 940 / **1012 / 1128** | 288 / 940 / **756 / 872** |

The block is fluid from 1152 to **992**: the rows and rules fill, the trailing `fence` / `state`
cells slide in on their `right` constraints, and the captions stay glued to them (caption ink =
cell x at both widths). The whole shrink is absorbed by `controls`, the row master's only
`leftright` cell (drawn 216, right inset 260): 216 → **56** at 992.

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` holds 1152 → 992 only by wrapping, and breaks at 736.** At 992 four
  `controls` cells wrap — `member-0`, `lease-0`, `lease-1` to 2 lines (ink height 32.84), `replica-2`
  to 3 lines on the four other frames (48.84, ink 5.22 px above its row top) and to 4 lines on
  `share blocked` (64.84, ink **13.22 px above the row top**, crossing the separator rule above; no
  ink-ink collision). At 736 the row master collapses: `fence` (right, inset 140) lands at frame x
  756 on top of `owns` (x 712–928) — ink collisions `owns × fence` 2.9–25.96 px on 5 rows — and
  `controls` is clamped to a 200-wide box at x 740–940 with its text right-aligned inside, so
  `controls × state` ink collides 10.4–43.1 px on **all 9 rows**. A row that must go below 1152
  needs a column-span/drop rule (dropping two columns or wrapping to a second line); that is a
  design decision, not
  a constraint tweak, and is not built here.
- **Trailing caption boxes overhang the frame (box, not ink).** At 992 three text boxes are 48 px
  past the frame edge (`cap-members-5`, `cap-leases-5`, `cap-replica-5`: x 1128, w 200 → 1328); at
  736 six are past it (`cap-members-3`, `cap-leases-3`, `cap-replica-3` by 116 px, the `-5` three by
  48 px). The captions are left-aligned, so all ink stays 19.86–134.47 px inside the frame; only
  the invisible box runs past. Same class as the earlier row/header boxes and belongs to the row
  width work.
- **`sec-replica` keeps a 760-wide box.** At 736 its box is 24 px wider than the block; its ink
  (347.59 drawn, 361.28 on `share blocked`) stays inside.
- **The frames' chrome is still not responsive at 1280 / 1024** — pre-existing: `cmp / screen-header`
  (8 nodes, 1440 box incl. `bottom-rule` and `menu-slot`) and `notice-band` (6 nodes) sit outside
  the frame on every clone. Belongs to the shell/body cards, not to this block.

**Traps this pass measured (Penpot API).**

- **Never resize a master board to preview breakpoints.** A pre-flight `1152 → 992 → 736 → 1152`
  resize of `cmp / cluster-block` left the 9 nested row copies with their `controls` text flipped
  (`flipX`/`flipY` toggled, width 216.0012) and ink right-aligned (`textBounds.x` 1508.5 instead of
  1378); clearing the flags did not restore it. Repair: rebuild each nested row from the pristine
  `cmp / cluster-row-wide` (`rcomp.instance()`, append, `layoutChild` fill/fix + `topMargin`, set
  cell text, `insertChild`, remove old). It took one row per call under the 120 s budget for 8
  rows; the batch timed out and still landed completely — re-read before redoing.
- **Replacing rows inside the master drops the per-frame text overrides on those rows.**
  Re-apply them from the pre-edit snapshot by relative path (`member-0/controls`, …); do not retype
  the strings (the `−`, `●○` glyphs are easy to mistype).
- **A `fills` override on a rebuilt nested cell needs the full Fill object in a later call** — the
  same call that creates the instance discards it; the remaining 4 rows read back as the master
  green (`#3dd68c`) until re-applied.
- **`shape.component` / `component.mainInstance` are proxy objects on this file** — `.name` reads
  back the literal `bound ` for every component and `.id` is `undefined`; identify masters from
  `penpot.library.local.components` (`name`, `path`, `id`) and their children by name/geometry.

### DSN-10 · Cluster — claim conflict / controller change / failover — frame-level constraints, 1280 and 1024 measured — 2026-12-15

Card `t_495ba4d2`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`claim conflict — laptop` (`438, 36348`, 1440 × 900, 146 nodes), `controller change — laptop`
(`438, 37296`, 1440 × 900, 168), `controller change — phone` (`0, 39920`, 390 × 844, 73),
`failover — laptop` (`438, 38244`, 1440 × 900, 174). Instance roots 11 / 14 / 11 / 14; painted
shapes / text layers 32/76, 41/95, 22/33, 41/94. Page **170 roots**, **625 interactions** (506
navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**; no export; no master
edited.

**Mechanism.** 61 constraint property writes (17 / 7 / 16 / 21) — property writes only: no
`resize`, no layout mode, no `layoutChild` change, no master edit. `claim conflict` and `failover`
already carry `cmp / laptop-shell` (chrome fluid) plus a flex-column `content` whose `blk-*` blocks
were `fill`; the blocks themselves were hand-built boards (no flex) with absolute children, so the
writes are the rules, the row boxes, the trailing captions and the statement wrapper inside each
block. `controller change — laptop` is one of the five cluster frames that still carry the old
`cmp / nav-rail` + `cmp / screen-header` chrome (the laptop-shell card migrated the other six):
7 writes make that chrome + band fluid, and its `cluster-block` board (named `cluster-block` here,
the `cmp / cluster-block` instance at 264, 124, already `leftright`/`top`) needs no internal write —
its flex column fills and its absolute captions already carry the master's `left`/`right`.
`controller change — phone` is all 14 direct children + the band rule/row; the header and the
`cluster-row-phone` instances are flex/constrained already.

**Per-child constraints written:**

| block | children and constraints |
|---|---|
| claim conflict `blk-members` | `rule-sec-members` `leftright`; `cap-members-4`, `-5` `right`; `member-0..2` `leftright`/`top` |
| claim conflict `blk-quorum` | `rule-sec-quorum`, `store-line` `leftright`/`top` |
| claim conflict `blk-leases` | `sec-leases`, `rule-sec-leases` `leftright`; `cap-leases-4`, `-5` `right`; `lease-0..2` `leftright`/`top` |
| claim conflict `blk-replica` | `cap-replica-5` `right`; `cmp / statement-block` `leftright`/`top` |
| controller change laptop | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `notice-band` `leftright`/`top`; its `band-rule` `leftright`/`top`; its `cmp / notice-row` `leftright`/`top` |
| controller change phone | `cmp / screen-header-phone`, `notice-band`, `sec-members`, `sec-leases`, `sec-replica`, 8 × `cmp / cluster-row-phone`, `store-line` all `leftright`/`top`; inside `notice-band`: `band-rule`, `cmp / notice-row` `leftright`/`top` |
| failover `blk-notice` | `notice-band` `leftright`/`top`; its `band-rule`, `cmp / notice-row` `leftright`/`top` |
| failover `blk-members` | `rule-sec-members` `leftright`; `cap-members-4`, `-5` `right`; `member-0..2` `leftright`/`top` |
| failover `blk-quorum` | `rule-sec-quorum` `leftright`/`top` |
| failover `blk-leases` | `rule-sec-leases` `leftright`; `cap-leases-4`, `-5` `right`; `lease-0..2` `leftright`/`top` |
| failover `blk-replica` | `rule-sec-replica` `leftright`; `cap-replica-5` `right`; `replica-0..2` `leftright`/`top` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the write (146 / 168 / 73 /
174 nodes), diffed in later calls after the write and again after the clones were deleted:
**0 geometry diffs, 0 ink diffs** (every `x/y/w/h` and `textBounds` identical), **0 text / fill /
visibility diffs**; only the 61 constraint values differ. Frames stay at their drawn boxes and
`flex = null`.

**Off-canvas clones — 8 (laptop 3 × 1280/1024, phone 320/480), measured in calls separate from the
write and from clone creation, then deleted** (`TMP-CCL-*`, `TMP-CNL-*`, `TMP-FOL-*` at 6000 / 7600,
`TMP-CNP-*` at 6000 / 6600):

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| claim conflict `content` | `264, 64` 1152 × 826 | `264, 64` **992 × 826** | `264, 64` **736 × 826** |
| claim conflict `blk-*` (4 blocks) | `x 264` 1152 | **992** | **736** |
| claim conflict `member-*` / `lease-*` rows + rules | 1152 × 56 / 1152 × 1 | **992 × 56 / 992 × 1** | **736 × 56 / 736 × 1** |
| claim conflict `store-line` / `sec-leases` box | 1152 × 20 | **992 × 20** | **736 × 20** |
| claim conflict `statement-block` / its rule / `line-0` | 1152 / 1152 / 1128 | **992 / 992 / 968** | **736 / 736 / 712** |
| claim conflict `fence` / `state` cell x | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| claim conflict cap-4 / cap-5 ink x | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| controller change shell / `nav-rail` / `nav-edge` | 1440 × 900 / 240 × 900 / 1 × 900 | **1280** × 900 / unchanged | **1024** × 900 / unchanged |
| controller change `screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| controller change `title-block` / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| controller change `cluster-block` | `264, 124` 1152 × 774 | **992 × 774** | **736 × 774** |
| controller change `notice-band` / `band-rule` / `notice-row` | 1152 × 56 / 1152 × 1 / 1152 × 44 | **992** | **736** |
| controller change band `text-block` (x 288) | 1128 | **968** | **712** |
| failover `content` | `264, 64` 1152 × 824 | **992 × 824** | **736 × 824** |
| failover `blk-notice` / `notice-band` / `notice-row` | 1152 × 56 / 1152 × 56 / 1152 × 44 | **992** | **736** |
| failover `blk-*` (m 220 / q 62 / l 224 / r 224) | `x 264` 1152 | **992** | **736** |
| failover `member-*` / `lease-*` / `replica-*` rows + rules | 1152 × 56 / 1152 × 1 | **992 × 56 / 992 × 1** | **736 × 56 / 736 × 1** |

Rows and rules fill in every block, the trailing 104 / 124 cells slide in on their `right`
constraints (`fence` 1172 → 1012 → 756, `state` 1288 → 1128 → 872, frame-relative), the captions stay
glued to them (cap-4 / cap-5 ink x = cell x at both widths), and `controls` is the only `leftright`
cell of `cluster-row-wide` (216 drawn, right inset 260): **216 → 56 at 992** and **200 at 736**
(clamped, text right-aligned inside, ink 854.54…940) exactly as recorded for `cmp / cluster-block`.
All 3 laptop frames at 1280 show **0 ink-ink collisions** (same painted-shape overlap pairs as the
drawn base); 0 visible box or ink outside the frame in any clone. Text-ink-outside-frame: **0** at
all 8 clones.

**Controller change — phone (390 drawn / 320 / 480):**

| measure | 390 × 844 | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288 × 48** | `16, 16` **448 × 48** |
| header `title-block` (x 76) / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `notice-band` / `band-rule` / `notice-row` | `16, 64` 358 × 56 / 358 × 1 / 358 × 44 | **288** | **448** |
| band `text-block` (x 40) | 334 | **264** | **424** |
| `sec-members` / `sec-leases` / `sec-replica` | `16, y` 358 × 16 | **288 × 16** | **448 × 16** |
| 8 × `cmp / cluster-row-phone` / its `rule` | `16, y` 358 × 64 / 358 × 1 | **288 × 64 / 288 × 1** | **448 × 64 / 448 × 1** |
| row `name` / `meta` box (x 32) | 246 | **176** | **336** |
| row `state` box x / ink right | 262 / 374 | **192 / 304** | **352 / 464** |
| `cmp / chip-status` | `16, 776` 120 × 24 | unchanged | unchanged |
| `store-line` box / ink right | 358 / 282.88 | **288** / 282.88 | **448** / 282.88 |

0 visible box or ink outside the frame at 320 / 480. `cmp / cluster-row-phone` interns (`rule`
`leftright`, `name`/`meta` `leftright`, `state` `right`) already handled the row resize; no write
inside the rows.

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` collapses at 736 on all three laptop frames** (the defect recorded for
  the 5 cluster-block frames): `owns` × `fence` ink collisions and `controls` × `state` ink
  collisions — **8 ink pairs on claim conflict** (6 rows: 4 owns×fence, 4 controls×state), **14 on
  controller change and 14 on failover** (9 rows each: 3 members, 3 leases, 3 replicas); `fence`
  lands at frame x
  756 over `owns` (x 712–928) and `controls` is clamped to a 200-wide box at x 740–940. Below 1152
  the row needs a column-span/drop rule, a design decision not a constraint tweak.
- **`store-line` wraps at 736 in claim conflict and controller change.** The 20-high `fill` text
  renders 2 lines at 707.85 × 32.84 ink — ink top **6.22 px above its box** (claim conflict box y 412,
  ink 405.78; controller change box y 416, ink 409.78). On controller change it overlaps its
  `cmp / chip-status` label above by **2.03 px** (`label/store-line` 147.19 px²); claim conflict
  keeps a 5.97 px gap. At 992 it stays one line (838.8 ink in a 992 box). Same class as the row wrap
  defect — the block/master needs either a wider `store-line` cap or a wrap rule.
- **Trailing caption boxes overhang the frame (box, not ink).** `cap-*-5` boxes (x 1128, w 200) are
  48 px past the frame at both 1280 and 1024 (2 in claim conflict, 3 in controller change, 3 in
  failover); at 1024 `cap-*-3` boxes (x 940, w 200) are 116 px past it (4 more: claim conflict 4
  boxes total, controller change 6, failover 6). Ink stays inside in every case (ink-outside-frame
  0; cap-3 ink ends 991.84 at 1024 against a 1024 frame).
- **`sec-members` keeps its 760-wide box on failover** — 24 px wider than the 736 block at 1024
  (box ends at the 1024 frame edge; ink 282.59 inside); same class as the `sec-replica` box on the
  cluster-block master.
- **Phone `cluster-row-phone` text boxes wrap inside the 64-high row.** Two name×meta ink pairs
  overlap at 390 already (rows 3 and 4, 199.55 and 184.50 px², name ink height 25.48 in an 18 box,
  meta 20.38 in a 16 box); at 320 the same two pairs grow to **2642.65 and 2511.58 px²** (name
  40.76 high, meta 31.96 high — both 2 lines; ink stays inside the row and 1.43 px above its rule).
  At 480 the numbers equal 390. The row master's fixed 18/16 text boxes and 64 row height cannot
  hold the wrapped strings at 320; a wrap/row-height rule is the fix, not a constraint.
- **Controller change laptop still carries the pre-shell chrome** (`cmp / nav-rail` +
  `cmp / screen-header`, not `cmp / laptop-shell`); the 7 direct/instance writes reproduce the
  shell-driven numbers exactly at 1280 / 1024 (header 1280/1024, `title-block` 876/620, `menu-slot`
  1216/960, rail `nav-edge` 900 high). The other four cluster frames (`pairing request`,
  `peripheral lost`, `link step`, `share blocked`) still carry the same old chrome and are untouched
  by this card.

**Cleanup.** Clones `TMP-CCL-1280`, `TMP-CCL-1024`, `TMP-CNL-1280`, `TMP-CNL-1024`, `TMP-FOL-1280`,
`TMP-FOL-1024`, `TMP-CNP-320`, `TMP-CNP-480` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; no export files written to `docs/penpot/exports`.

### DSN-10 · Cluster — cluster / link step laptop + phone / no quorum — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_327c49f9`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`DSN-10 · Cluster — laptop` (`438, 39192`, 1440 × 900, 158 nodes, 37 direct children), `link step
— laptop` (`438, 40140`, 1440 × 900, 168, 4), `link step — phone` (`0, 40788`, 390 × 844, 73, 15),
`no quorum — laptop` (`438, 41088`, 1440 × 900, 141, 29). Page **170 roots**, **625 interactions**
(506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**; no export;
no master edited.

**Mechanism.** 67 constraint property writes (23 / 7 / 16 / 21) — property writes only: no resize,
no layout mode, no `layoutChild` change, no master edit. All four frames are hand-built absolute
boards (`flex = null`); the rows they hold are `cmp / cluster-row-wide` / `cluster-row-phone`
instances whose internals (`rule` / `controls` `leftright`, `fence` / `state` `right`, phone
`name` / `meta` `leftright`, `state` `right`) were already set by the masters. `link step —
laptop` already carried the `cluster-block` instance (`264, 124`, `leftright` / `top`) and needs
only its chrome and notice band; `Cluster — laptop` and `no quorum — laptop` still carry the
pre-shell `cmp / nav-rail` + `cmp / screen-header` chrome (like controller change and the three
other cluster frames), which 4 writes make fluid per frame. On `link step — phone` every direct
child except the 120-wide `cmp / chip-status` takes `leftright` / `top`.

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `Cluster — laptop` (23) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `rule-sec-members`, `rule-sec-quorum`, `rule-sec-leases`, `rule-sec-replica` `leftright`/`top`; `sec-leases` `leftright`/`top`; `cap-members-4`, `-5`, `cap-leases-4`, `-5`, `cap-replica-5` `right`/`top`; 9 rows `member-0..2`, `lease-0..2`, `replica-0..2` `leftright`/`top` |
| `link step — laptop` (7) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `notice-band` `leftright`/`top`; its `band-rule`, `cmp / notice-row` `leftright`/`top`; `cluster-block` stays `leftright`/`top` |
| `link step — phone` (16) | `cmp / screen-header-phone`, `notice-band`, `sec-members`, `sec-leases`, `sec-replica`, 8 × `cmp / cluster-row-phone`, `store-line` `leftright`/`top`; inside `notice-band`: `band-rule`, `cmp / notice-row` `leftright`/`top`; `cmp / chip-status` kept `left`/`top` (120 × 24) |
| `no quorum — laptop` (21) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `notice-band` `leftright`/`top`; its `band-rule`, `cmp / notice-row` `leftright`/`top`; `rule-sec-members`, `rule-sec-quorum`, `rule-sec-leases` `leftright`/`top`; `cap-members-4`, `-5`, `cap-leases-4`, `-5` `right`/`top`; 6 rows `member-0..2`, `lease-0..2` `leftright`/`top`; `cmp / statement-block` `leftright`/`top` (its `rule` and `line-0..5` already `leftright`; `label` stays `left`); `sec-leases` kept `left`/`top` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the write (158 / 168 / 73 /
141 nodes, stored in the plugin `storage`), path-diffed in later calls after the write and again
after the clones were deleted: **0 geometry, 0 ink, 0 text / fill / visibility / layoutChild diffs**;
only the 67 constraint values differ (23 / 7 / 16 / 21). Frames stay at their drawn boxes and
`flex = null`.

**Off-canvas clones — 10 created / 10 deleted** (8 first pass: A/B/D at 1280 & 1024, C at 320 & 480;
then 2 fresh `no quorum` clones after the `sec-leases` revert, see trap), measured in calls separate
from the write and from clone creation, then deleted.

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| A `rule-sec-*` / 9 rows | x 264, 1152 | **264, 992** | **264, 736** |
| A trailing caps `-4` / `-5` box x (and ink x) | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| A `sec-leases` box / ink right | 1152 / — | **992** / 866.94 | **736** / 866.94 |
| A/B/D `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| A/B/D `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| A/B/D header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| B `cluster-block` | `264, 124` 1152 × 774 | **992 × 774** | **736 × 774** |
| B `notice-band` / `band-rule` / `notice-row` | 1152 × 56 / 1152 × 1 / 1152 × 44 | **992** | **736** |
| D `notice-band` / `band-rule` / `notice-row` | 1152 × 56 / 1152 × 1 / 1152 × 44 | **992** | **736** |
| D `rule-sec-*` / 6 rows | x 264, 1152 | **264, 992** | **264, 736** |
| D trailing caps `-4` / `-5` box x (ink x) | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| D `sec-leases` box / x | 400 at 264 | **400 at 264** (unchanged) | **400 at 264** (unchanged) |
| D `cmp / statement-block` / `rule` / `line-0` | 1152 / 1152 / 1128 | **992 / 992 / 968** | **736 / 736 / 712** |
| A/B chip `cmp / chip-status` | 120 × 24 | unchanged | unchanged |
| D chip `cmp / chip-status` | 168 × 24 | unchanged | unchanged |

**`link step — phone` (390 drawn / 320 / 480):**

| measure | 390 × 844 | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288 × 48** | `16, 16` **448 × 48** |
| header `title-block` w / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `notice-band` / `band-rule` / `notice-row` | `16, 64` 358 × 56 / 358 × 1 / 358 × 44 | **288** | **448** |
| notice `text-block` (x 40) | 334 | **264** | **424** |
| `sec-members` / `sec-leases` / `sec-replica` | `16, y` 358 × 16 | **288 × 16** | **448 × 16** |
| 8 × `cmp / cluster-row-phone` / its `rule` | `16, y` 358 × 64 / 358 × 1 | **288 × 64 / 288 × 1** | **448 × 64 / 448 × 1** |
| row `name` / `meta` box (x 32) | 246 | **176** | **336** |
| row `state` box x / ink right | 262 / 374 | **192 / 304** | **352 / 464** |
| `cmp / chip-status` | `16, 776` 120 × 24 | unchanged | unchanged |
| `store-line` box / ink right | 358 / 282.88 | **288** / 282.88 | **448** / 282.88 |

0 visible box or ink outside the frame in any clone; text ink outside frame **0** at all 8 (plus the
2 re-run) clones. A/B/D show **0 ink-ink collisions at 1280**. Rows fill in every block, the
trailing 104 / 124 cells slide in on their `right` constraints, captions stay glued to them
(cap-4/5 ink x = cell x at both widths).

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` collapses at 736 on the two hand-built laptop frames**: **13 ink pairs
  on `Cluster — laptop`** at 1024 (`owns × fence` and `controls × state`, 9 rows, same master
  collapse recorded for `cluster-block`) and **7 ink pairs on `no quorum — laptop`** (`owns × fence`
  403.39 / 150.26 / 150.26 / 149.17 px², `controls × state` 912.96 / 690.44 / 690.44 px², 6 rows).
  Both are 0 at 1280. Below 1152 the row needs a column-span/drop rule — a design decision.
- **`store-line` wraps at 736 on `link step — laptop`** — same as controller change: 2 lines, and it
  overlaps its `cmp / chip-status` label by **2.03 px** (`label×store-line` 147.19 px²); the clone
  reports 14 ink pairs at 1024 (rows + that pair) and 0 at 1280.
- **Trailing caption boxes overhang the frame (box, not ink).** `Cluster — laptop` at 1280: 3
  `-5` boxes (x 1128, w 200) 48 px past the right edge; at 1024: 6 boxes (3 × `-3` at x 940, 116 px
  past; 3 × `-5` at x 872, 48 px past). `no quorum — laptop`: 2 `-5` boxes at 1280; 4 boxes at 1024
  (2 × `-3`, 2 × `-5`). Ink stays inside in every case (max ink right 1004.14 at 1024 on both).
- **`sec-replica` keeps its 760-wide box on `Cluster — laptop`** — 24 px wider than the 736 block at
  1024 (box ends at the frame edge; ink 347.59 inside), same class as the block master.
- **Phone `cluster-row-phone` name × meta wraps inside the 64-high row** on `link step — phone`:
  2 ink pairs = **2642.65 / 2511.58 px² at 320** and **199.55 / 184.50 px² at 480** (identical to
  controller change — the row master's fixed 18/16 boxes), ink stays inside the row.
- **All three laptop frames here still carry the pre-shell chrome** (`cmp / nav-rail` +
  `cmp / screen-header`, not `cmp / laptop-shell`): the 7 chrome/band writes reproduce the shell
  numbers at 1280 / 1024 (header 1280/1024, `title-block` 876/620, `menu-slot` 1216/960, rail
  240 × 900, `nav-edge` 900 high). `link step`, `no quorum` and `Cluster` join the old-chrome
  group (`pairing request`, `peripheral lost`, `share blocked`) that the shell card did not migrate.

**Trap this pass measured.** **`leftright` on a 400-wide text box shrinks the box, not the column.**
Written on `sec-leases` of `no quorum — laptop` (400 box at x 264, ink 148.49 wide) the clone read
**240 wide at 1280** and **16 wide at x 248 at 1024** (ink right 412.49 → 264) — the text box
collapses instead of filling. Reverted to `left`/`top` and re-measured on fresh clones: box
**400 at 264 at both widths**, single line (ink height **16.02**), ink right 412.49. `leftright` is
only correct for the 1152-wide `sec-leases` (frame A: 1152 → **992 → 736**, ink 866.94 inside);
failover left its `sec-leases` alone for the same reason.

**Cleanup.** Clones `TMP-CA-1280`, `TMP-CA-1024`, `TMP-CB-1280`, `TMP-CB-1024`, `TMP-CC-320`,
`TMP-CC-480`, `TMP-CD-1280` (×2), `TMP-CD-1024` (×2) removed; page back to **170 roots**,
**0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; no export files written to
`docs/penpot/exports`.

### DSN-10 · Cluster — pairing request (laptop + phone) / peer catching up (laptop ride) / peripheral lost (laptop) — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_8069756e`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`DSN-10 · Cluster — pairing request — laptop` (`438, 42036`, 1440 × 900, 168 nodes, 4 direct
children), `DSN-10 · Cluster — pairing request — phone` (`0, 41656`, 390 × 844, 73, 15),
`DSN-10 · Cluster — peer catching up — laptop ride` (`438, 13404`, 1440 × 900, 174 = 167 + 7 new,
10), `DSN-10 · Cluster — peripheral lost — laptop` (`438, 42984`, 1440 × 900, 168, 4). Page
**170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**, **0 `TMP-`**; no export; no master edited.

**Mechanism.** 121 constraint property writes on 121 nodes (7 / 16 / 7 / 91) — property writes
only: no `resize`, no layout mode, no `layoutChild` change, no master edit. `pairing request` and
`peripheral lost` are the two remaining cluster frames on the pre-shell `cmp / nav-rail` +
`cmp / screen-header` chrome (the shell card migrated six of ten; `share blocked` is the last one
open): 7 writes make that chrome + notice band fluid per frame, and their `cluster-block`
(`cmp / cluster-block` instance at `264, 124`) is already `leftright`/`top` and needs no
internal write — its flex column fills and its absolute captions carry the master's
`left`/`right`. `pairing request — phone` is all 14 direct children + band rule/row, identical to
controller change / link step phone. `peer catching up — laptop ride` is the full-screen ride
shell (no nav rail): same anatomy as `L03 Ride` and it takes the same L03 recipe — direct
children + topbar/bottom-bar overrides, `overview` and `session` cells `scale`, and the `graph`
plot rebuilt as a transparent **`plot`** board (832 × 379 at graph-local `64, 78`, `leftright`
right inset 88) holding the 9 grid lines (`leftright`), 17 data shapes (`scale`) and six
`xlabel-slot-*` boards (`scale`, 166 × 14, each holding its `xlabel`
`center`/`top` at a fixed 32 box) — 7 new boards, 32 reparents, drawn delta 0.

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `pairing request — laptop` (7) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `notice-band` `leftright`/`top`; its `band-rule`, `cmp / notice-row` `leftright`/`top`; `cluster-block` stays `leftright`/`top` |
| `pairing request — phone` (16) | `cmp / screen-header-phone`, `notice-band`, `sec-members`, `sec-leases`, `sec-replica`, 8 × `cmp / cluster-row-phone`, `store-line` `leftright`/`top`; inside `notice-band`: `band-rule`, `cmp / notice-row` `leftright`/`top`; `cmp / chip-status` kept `left`/`top` (120 × 24) |
| `peripheral lost — laptop` (7) | same seven writes as `pairing request — laptop` (rail, `nav-edge`, header, `bottom-rule`, `notice-band`, `band-rule`, `notice-row`); `cluster-block` stays `leftright`/`top` |
| `peer catching up — laptop ride` (91) | direct: `cmp / ride-topbar`, `graph`, `cmp / overview`, `session` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; `session-role` `right`/`top` (right inset 24); `cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue` stay `left`/`top` (fixed 360 column). Inside `cmp / ride-topbar`: `bottom-rule` `leftright`, `name-block/name` `leftright`, `cmp / scale-stepper` `right` (inset 24). Inside `bottom-bar`: `top-border` `leftright`, `device-chips` `right` (inset 216), `cmp / segmented` `right` (inset 24); `pause`, `next-block` stay `left`. Inside `graph`: `rail`, `rail/rail-rule` `leftright`; `hrtick-60…200` + `axis-hr-unit` `right` (inset 8); `tick-0…400`, `axis-power-unit` stay `left`; `rail/window-switch` already `right` (inset 16). New `plot` `leftright`/`top`; its 9 `grid-*` `leftright`/`top`; 17 data shapes `scale`/`top` (`block-fill-1…7`, `block-line-1…6`, `plan-profile`, `cursor`, `trace-power`, `trace-hr`); 6 `xlabel-slot-*` `scale`/`top` at plot-local x `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y 365, each `xlabel-*` `center`/`top` at `67, 0` 32 × 14. Inside `cmp / overview` (instance): 15 children `scale`/`top`. Inside `session`: 14 children `scale`/`top` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (576
nodes: 168 / 73 / 167 / 168, stored in the plugin `storage` under `t_8069756e_base`), keyed by
id and re-read in later calls after the writes and again after the clones were deleted: **0
geometry diffs, 0 ink diffs** (every `x/y/w/h` and `textBounds` identical), **0 text / fill /
stroke / visibility diffs**; only the constraint values differ; **7 added nodes** (plot + six
slots) in the ride frame. Frames stay at their drawn boxes and `flex = null`. The plot's own
constraint needed a second call (see trap) and the plot subtree was re-measured on fresh clones.

**Off-canvas clones — 8 + 2 re-created / 10 deleted** (pairing laptop & peripheral lost & ride at
1280 & 1024, phone at 320 & 480; the two ride clones were discarded and re-created after the plot
constraint was rewritten), measured in calls separate from the write and from clone creation,
then deleted.

`pairing request — laptop` and `peripheral lost — laptop` read identically at every width:

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `rule-sec-*` / 9 rows (`member-*`, `lease-*`, `replica-*`) | x 264, 1152 | **264, 992** | **264, 736** |
| trailing caps `-4` / `-5` box x (cap-4 / cap-5 ink x) | 1172 / 1288 | **1012 / 1128** (ink 1012 / 1128) | **756 / 872** (ink 756 / 872) |
| `fence` / `state` cell x | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| `controls` cell w | 216 | **56** | **200** (clamped) |
| `sec-leases` box w / ink | 1152 / 602.94 | **992** / 602.94 | **736** / 602.94 |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cluster-block` | `264, 124` 1152 × 774 | **992 × 774** | **736 × 774** |
| `notice-band` / `band-rule` / `notice-row` | 1152 × 56 / 1152 × 1 / 1152 × 44 | **992** | **736** |

0 ink pairs at 1280; 14 ink pairs at 1024 on both frames (from the cluster-row-wide collapse + the
`store-line` wrap, values listed under findings). 0 text ink outside the frame at every clone; 3
caption boxes overhang at 1280 and 6 at 1024 (box, not ink).

**`pairing request — phone` (390 drawn / 320 / 480):**

| measure | 390 × 844 | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288 × 48** | `16, 16` **448 × 48** |
| header `title-block` w / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `notice-band` / `band-rule` / `notice-row` | `16, 64` 358 × 56 / 358 × 1 / 358 × 44 | **288** | **448** |
| notice `text-block` (x 40) | 334 | **264** | **424** |
| `sec-members` / `sec-leases` / `sec-replica` | `16, y` 358 × 16 | **288 × 16** | **448 × 16** |
| 8 × `cmp / cluster-row-phone` / its `rule` | `16, y` 358 × 64 / 358 × 1 | **288 × 64 / 288 × 1** | **448 × 64 / 448 × 1** |
| row `name` / `meta` box (x 32) | 246 | **176** | **336** |
| row `state` box x / ink right | 262 / 374 | **192 / 304** | **352 / 464** |
| `cmp / chip-status` | `16, 776` 120 × 24 | unchanged | unchanged |
| `store-line` box / ink right | 358 / 282.88 | **288** / 282.88 | **448** / 282.88 |

0 visible box or ink outside the frame at 320 / 480.

**`peer catching up — laptop ride` (1440 drawn / 1280 / 1024):**

| measure | 1440 × 900 | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `name-block` / `name` box w | 1116 | **956** | **700** |
| `cmp / scale-stepper` x / `session-role` x (inset 24) | 1226 / 1216 | **1066 / 1056** | **810 / 800** |
| `cmp / stat-*` + `interval-queue` | `32, 88/232/316/436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local 64, 78) | 832 × 379 | **672 × 379** | **416 × 379** |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `-3` / `-7` w | 166 / 50 / 67 | **134.08 / 40.38 / 54.12** | **83 / 25 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` / `trace-power` / `trace-hr` | 832 / 832 / 832 | **672** | **416** |
| `plan-profile` height (y preserved) | 90.9 at plot y 173.85 | **90.9** | **90.9** |
| `xlabel-slot-0…5` w (plot-local x) | 166 (`-83 · 83 · 250 · 416.2 · 582.6 · 749`) | **134.08** | **83** |
| `xlabel-0…5` ink x (frame) | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · **609.79 · 744.67 · 878.91 · 1013.31 · 1147.71** | 478.44 · **558.71 · 642.21 · 725.31 · 808.51 · 891.71** |
| `hrtick-60…200` / `axis-hr-unit` x (frame) | 904 | **1168** | **912** |
| `tick-0…400` / `axis-power-unit` | `0, y` / `64, 58` | unchanged | unchanged |
| `rail` / `rail-rule` / `window-switch` | 984 / 984 / `752` 216 | **824 / 824 / 1016** | **568 / 568 / 760** |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` (overview-local) | 196.8 / 59.04 wide | **164.8 / 49.44** | **113.6 / 34.08** |
| `ov-label-6` / `position` x (frame) | 1329.28 / 1161 | **1182.08 / 1041.16** | **946.56 / 849.42** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `cell-0…4-label` / `-value` box w | 196 | **164.13** | **113.14** |
| `cell-4-unit` x (session-local) | 849 | **710.95** | **490.07** |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 | **1024** × 88 |
| `pause` / `next-block` | `32, 20` / `400, 20` | unchanged | unchanged |
| `device-chips` / `cmp / segmented` x | 920 / 1240 | **760 / 1080** | **504 / 824** |

0 visible box or ink outside the frame at 1280 and 1024 (layout 174 nodes); `xlabel` ink height
stays **14.24** (one line) at both widths; graph right inset 32, `hrtick` right inset 8,
`scale-stepper` / `segmented` right inset 24, `device-chips` right inset 216 — identical to
`L03 Ride`'s recorded table. `session-role` and the stepper move together (constant 10 px offset).

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` collapses at 736 on both laptop frames**: **14 ink pairs at 1024**
  (6 `owns × fence`, 7 `controls × state`, plus `label × store-line` 147.38 px²), **0 at 1280** —
  the recorded master collapse (`fence` lands at 756 over `owns`, `controls` clamps to 200 at
  x 740), needs a column-span/drop rule.
- **`store-line` wraps at 736 on `pairing request — laptop`** (same as controller change; ink
  overlaps its `cmp / chip-status` label by 2.03 px, 147.38 px² pair above).
- **Trailing caption boxes overhang the frame (box, not ink).** `pairing request — laptop` and
  `peripheral lost — laptop`: 3 `-5` boxes at 1280 (x 1128, w 200, 48 px past); 6 boxes at 1024
  (3 × `-3` at x 940, 116 px past; 3 × `-5` at x 872, 48 px past). Ink inside in every case.
- **`sec-replica` keeps its 760-wide box** on both frames — 24 px wider than the 736 block at
  1024 (ink 347.59 inside), same class as the block master.
- **Phone `cluster-row-phone` name × meta wraps** on `pairing request — phone`: 2 ink pairs =
  **2642.81 / 2511.73 px² at 320** and **199.74 / 184.68 px² at 480** (row master's fixed 18/16
  boxes), ink stays inside the row.
- **Both laptop frames still carry the pre-shell chrome** (`cmp / nav-rail` + `cmp / screen-header`,
  not `cmp / laptop-shell`); the 7 writes reproduce the shell numbers at 1280 / 1024.
- **Ride frame, pre-existing at 1440 and unchanged at both widths:** 6 ink pairs — the visible
  `cmp / scale-stepper` under the `session-role` status line (5 pairs: `label` 13.76,
  `glyph-minus` 62.12, `value` 426.31, `unit` 41.13, `glyph-plus` 68.60 px²) and
  `hrtick-200 × axis-hr-unit` 20.32 px². Both slots stay visible; the overlap is drawn, not
  introduced by the pass.
- **Ride frame, new under `scale` on the session cells: 4 ink pairs `cell-N-unit × cell-N-value`**
  — 118.31 / 25.75 / 45.95 / 59.91 px² at 1280 and **354.61 / 152.82 / 171.83 / 213.24 px² at
  1024**. The unit label scales with its cell while the value ink stays fixed-size (value ink
  starts at cell x and is 58.11 wide; the unit drifts left from its 849 offset). Not present at
  1440. `L03 Ride` carries the identical 14 `scale` cells (same coordinates read on the live
  frame), so the same pairs follow there; a fix is a value/unit regroup inside the cell (a layout
  change, not a constraint), and is not built here.
- **Ride frame box-only collisions at 1024, ink clears:** `next-block` 400…544 vs `device-chips`
  504…808 (40 px box overlap) and `window-span` 64…384 vs `window-switch` 336…552 (48 px) — the
  same two recorded on `L03 Ride`; no nav rail on this screen, the bottom bar carries `bottom`
  only.

**Trap this pass measured.** **A constraint written on the new `plot` board before
`graph.insertChild(0, plot)` did not survive the reorder** — the clone still read `plot` at
`left`/`top`, 832 wide at 1024, and every child inside (grid, fills, trace) scaled against 832
instead of the graph's 568. Re-written in a later call (`plot.constraintsHorizontal =
'leftright'`) and re-verified on fresh clones: plot **832 → 672 → 416**, `block-fill-1` 166 →
134.08 → 83, `xlabel-0` ink x 478.44 → 558.71 at 1024. The six `xlabel-slot-*` boards were
created, appended to `plot` and constrained in the same call and **did** keep `scale`.

**Cleanup.** Clones `TMP-PRL-1280`, `TMP-PRL-1024`, `TMP-PRP-320`, `TMP-PRP-480`,
`TMP-PCU-1280`, `TMP-PCU-1024` (×2), `TMP-PEL-1280`, `TMP-PEL-1024` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; no export files
written to `docs/penpot/exports`.

### DSN-10 · Cluster — peripheral lost phone / proposal laptop / read-only ride laptop ride / read-only laptop — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_dda9220d`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`DSN-10 · Cluster — peripheral lost — phone` (`0, 42524`, 390 × 844, 73 nodes, 15 direct
children), `DSN-10 · Cluster — proposal — laptop` (`438, 43932`, 1440 × 900, 157 nodes),
`DSN-10 · Cluster — read-only ride — laptop ride` (`438, 14352`, 1440 × 900, 169 → **176** nodes
after the plot wrapper), `DSN-10 · Cluster — read-only — laptop` (`438, 44880`, 1440 × 900, 177
nodes). Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**, **0 `TMP-`**; no export; no master edited.

**Mechanism.** 151 constraint property writes (16 / 17 / 98 / 20) on 149 nodes — property writes
only: no `resize`, no layout mode, no `layoutChild` change, no master edit. `peripheral lost —
phone` is the same 16-write phone recipe as controller change / link step phone (14 direct
children + band rule/row; `cmp / chip-status` stays fixed). `proposal` and `read-only` already
carry `cmp / laptop-shell` (chrome fluid) plus a flex-column `content` with `fill` blocks; the
writes are the block internals — rules, row boxes, trailing `cap-*-4/-5` `right`, `sec-leases`
`leftright`, `cmp / statement-block` `leftright` on `proposal` and `rule-sec-replica` on
`read-only`. `read-only ride` is the full-screen ride shell (no nav rail) with the L03 recipe:
direct children + topbar/bottom-bar overrides, `overview` and `session` cells `scale`, and the
`graph` plot rebuilt as a transparent **`plot`** board (832 × 379 at graph-local `64, 78`,
`leftright` right inset 88) holding the 9 grid lines (`leftright`), 17 data shapes (`scale`) and
six `xlabel-slot-*` boards (`scale`, 166 × 14, each holding its `xlabel` `center`/`top` at a fixed
32 box) — 7 new boards, 32 reparents, drawn delta 0.

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `peripheral lost — phone` (16) | `cmp / screen-header-phone`, `notice-band`, `sec-members`, `sec-leases`, `sec-replica`, 8 × `cmp / cluster-row-phone`, `store-line` `leftright`/`top`; inside `notice-band`: `band-rule`, `cmp / notice-row` `leftright`/`top`; `cmp / chip-status` kept `left`/`top` (120 × 24) |
| `proposal — laptop` (17) | `blk-members`: `rule-sec-members` `leftright`; `cap-members-4`, `-5` `right`; `member-0..2` `leftright`/`top`. `blk-quorum`: `rule-sec-quorum` `leftright`. `blk-leases`: `sec-leases`, `rule-sec-leases` `leftright`; `cap-leases-4`, `-5` `right`; `lease-0..2` `leftright`/`top`. `blk-replica`: `cap-replica-5` `right` (all five `cap-replica-0..3,5` are hidden on this frame — the statement block replaces them); `cmp / cluster-row-wide` `leftright`; `cmp / statement-block` `leftright`/`top` (its `rule` and `line-0..5` already `leftright`, `label` stays `left`) |
| `read-only — laptop` (20) | `blk-members`, `blk-quorum`, `blk-leases`: same 14 writes as `proposal`. `blk-replica`: `rule-sec-replica` `leftright`; `cap-replica-5` `right`; `replica-0..2` `leftright`/`top`; `cmp / cluster-row-wide` `leftright`. The 400-wide `sec-members` / `sec-quorum` / `sec-replica` text boxes stay `left`/`top` |
| `read-only ride — laptop ride` (98) | direct: `cmp / ride-topbar`, `graph`, `cmp / overview`, `session` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; `session-role` `right`/`top` (right inset 24); `parity-line` `leftright`/`bottom` (bottom inset 94 — keeps its 6 px gap above the bar); `cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue` stay `left`/`top` (fixed 360 column). Inside `cmp / ride-topbar`: `bottom-rule` `leftright`, `name-block/name` `leftright`, `cmp / scale-stepper` `right` (inset 24). Inside `bottom-bar`: `top-border` `leftright`, `device-chips` `right` (inset 216), `cmp / segmented` `right` (inset 24); `pause`, `next-block` stay `left`. Inside `graph`: `rail`, `rail/rail-rule`, `rail/notice-row · warning` `leftright` (left 12, right inset 232); inside the row `label` and `cause` `leftright` (24 / 16); `rail/queue-count` `right` (inset 90); `hrtick-60…200` + `axis-hr-unit` `right` (inset 8); `tick-0…400`, `axis-power-unit` stay `left`. New `plot` `leftright`/`top`; its 9 `grid-*` `leftright`/`top`; 17 data shapes `scale`/`top` (`block-fill-1…7`, `block-line-1…6`, `plan-profile`, `cursor`, `trace-power`, `trace-hr`); 6 `xlabel-slot-*` `scale`/`top` at plot-local x `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y 365, each `xlabel-*` `center`/`top` at `67, 0` 32 × 14. Inside `cmp / overview` (instance): 15 children `scale`/`top`. Inside `session`: 14 children `scale`/`top` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (576
nodes incl. the 4 roots: 73 / 157 / 169 / 177, stored in the plugin `storage` under
`t_dda9220d_base`), diffed by id in later calls after the writes and again after the clones were
deleted: **0 geometry diffs** (every `x/y/w/h` identical), **0 text / fill / stroke / visibility
diffs**, **0 missing**; only the constraint values differ; **7 added nodes** (`plot` + six
`xlabel-slot-*`) in the ride frame; **1 ink diff**: ride `graph/rail/notice-row · warning/cause`
re-measured by the text layout when its constraint was written — ink `[898, 14465.97, 330.63,
22.55]` → `[898, 14469.49, 330.76, 16.41]`, box 700 × 14 unchanged, single line (ink 330.76).
Frames stay at their drawn boxes and `flex = null`.

**Off-canvas clones — 8 created / 8 deleted** (proposal, read-only, read-only ride at 1280 and
1024; peripheral lost phone at 320 and 480), measured in calls separate from the write and from
clone creation, then deleted.

**`peripheral lost — phone` (390 drawn / 320 / 480):**

| measure | 390 × 844 | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288 × 48** | `16, 16` **448 × 48** |
| header `title-block` w / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `notice-band` / `band-rule` / `notice-row` | `16, 64` 358 × 56 / 358 × 1 / 358 × 44 | **288** | **448** |
| notice `text-block` (x 40) | 334 | **264** | **424** |
| `sec-members` / `sec-leases` / `sec-replica` | `16, y` 358 × 16 | **288 × 16** | **448 × 16** |
| 8 × `cmp / cluster-row-phone` / its `rule` | `16, y` 358 × 64 / 358 × 1 | **288 × 64 / 288 × 1** | **448 × 64 / 448 × 1** |
| row `name` / `meta` box (x 32) | 246 | **176** | **336** |
| row `state` box x / ink right | 262 / 374 | **192 / 304** | **352 / 464** |
| `cmp / chip-status` | `16, 776` 120 × 24 | unchanged | unchanged |
| `store-line` box / ink right | 358 / 282.88 | **288** / 282.88 | **448** / 282.88 |

0 visible box or ink outside the frame at 320 / 480; 2 ink pairs `name × meta` = **2642.65 /
2511.58 px² at 320** and **199.55 / 184.50 px² at 480** (the row master wrap recorded for the
sibling phone frames).

**`proposal — laptop` and `read-only — laptop`** (both 1440 × 900; content/blocks/rows read
identically):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `content` | `264, 64` 1152 × 826 | `264, 64` **992 × 826** | `264, 64` **736 × 826** |
| `blk-*` (m 220 / q 62 / l 224 / r 290) | `x 264` 1152 | **992** | **736** |
| `rule-sec-*` / rows (`member-*`, `lease-*`, `replica-*`, `cluster-row-wide`) | `x 264`, 1152 / 1152 × 56 | **264, 992 / 992 × 56** | **264, 736 / 736 × 56** |
| trailing caps `-4` / `-5` box x (ink x) | 1172 / 1288 (1172 / 1288) | **1012 / 1128** (1012 / 1128) | **756 / 872** (756 / 872) |
| `fence` / `state` cell x | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| `controls` cell w | 216 | **56** | **200** (clamped) |
| `sec-leases` box w / ink | 1152 / 521.10 | **992** / 521.10 | **736** / 521.10 |
| `proposal` `cmp / statement-block` / `rule` / `line-0` | 1152 / 1152 / 1128 | **992 / 992 / 968** | **736 / 736 / 712** |
| `read-only` `sec-replica` box w / ink | 400 / 69.15 | 400 / 69.15 (left, unchanged) | 400 / 69.15 (unchanged) |
| `read-only` `rule-sec-replica` w | 1152 | **992** | **736** |

**0 ink pairs at 1280** on both frames; **9 ink pairs at 1024 on `proposal`** (7 rows: 4
`owns × fence` + 5 `controls × state`, `fence` lands at 756 over `owns` x 712–928, `controls`
clamped to a 200 box at 740–940) and **15 ink pairs at 1024 on `read-only`** (10 rows: 6
`owns × fence` + 9 `controls × state`) — the recorded `cmp / cluster-row-wide` collapse at 736.
0 text ink outside the frame in any clone; box overhang: `proposal` 2 at 1280 (`cap-members-5`,
`cap-leases-5`, x 1128, 48 px past) and 4 at 1024 (`-3` at x 940, 116 px past; `-5` at x 872,
48 px past); `read-only` 3 at 1280 (3 × `-5`) and 6 at 1024 (3 × `-3` + 3 × `-5`). The five
`cap-replica-*` boxes on `proposal` are hidden, so they do not overhang.

**`read-only ride — laptop ride` (1440 drawn / 1280 / 1024):**

| measure | 1440 × 900 | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `name-block` / `name` box w | 1116 | **956** | **700** |
| `cmp / scale-stepper` x / `session-role` x (inset 24) | 1226 / 1216 | **1066 / 1056** | **810 / 800** |
| `cmp / stat-*` + `interval-queue` | `32, 88/232/316/436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local 64, 78) | 832 × 379 | **672 × 379** | **416 × 379** |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `-3` / `-7` w | 166 / 50 / 67 | **134.08 / 40.38 / 54.12** | **83 / 25 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` | 832 × 90.9 (py 173.85) | **672 × 90.9** | **416 × 90.9** |
| `xlabel-slot-0` / `-5` (plot-local x) | `-83` / `749` 166 × 14 | **`-67.04` / `604.96`** 134.08 × 14 | **`-41.5` / `374.5`** 83 × 14 |
| `xlabel-0…5` ink x (frame) | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · **609.79 · 744.67 · 878.91 · 1013.31 · 1147.71** | 478.44 · **558.71 · 642.21 · 725.31 · 808.51 · 891.71** |
| `tick-0…400` / `axis-power-unit` x (frame) | 424 / 488 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` x (frame) | 1328 | **1168** | **912** |
| `rail` / `rail-rule` | 984 / 984 | **824 / 824** | **568 / 568** |
| `notice-row · warning` (rail-local 12, 6) | 740 × 44 | **580 × 44** | **324 × 44** |
| `label` / `cause` box (row-local 24) | 700 / 700 | **540 / 540** | **284 / 284** |
| `queue-count` x (frame) | 1198 | **1038** | **782** |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` (overview-local) | 196.8 / 59.04 | **164.8 / 49.44** | **113.6 / 34.08** |
| `ov-label-6` / `position` x (frame) | 1329.28 / 1161 | **1182.08 / 1041.16** | **946.56 / 849.42** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `cell-0…4-label` / `-value` box w | 196 | **164.13** | **113.14** |
| `cell-4-unit` x (session-local) | 849 | **710.95** | **490.07** |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / 1280 × 1 | **1024** × 88 / 1024 × 1 |
| `pause` / `next-block` x | 32 / 400 | unchanged | unchanged |
| `device-chips` / `cmp / segmented` x | 920 / 1240 | **760 / 1080** | **504 / 824** |
| `parity-line` box / ink (frame) | `424, 792` 984 × 14 / 598.33 × 14.24 | **824** × 14 / 598.33 × 14.24 | **568** × 14 / **554.78 × 27.24** (2 lines) |

0 visible box or ink outside the frame at 1280 / 1024 (layout 175 nodes excl. frame; nodes 176
incl. frame). `xlabel` ink height stays **14.24** (one line) at both widths; graph right inset
32, `hrtick` right inset 8, `scale-stepper` / `segmented` right inset 24, `device-chips` right
inset 216 — identical to the recorded `L03 Ride` table.

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` collapses at 736 on both laptop frames**: **9 ink pairs on
  `proposal`** and **15 on `read-only`** at 1024, 0 at 1280 — the recorded master collapse
  (`fence` lands at 756 over `owns`, `controls` clamps to 200 at x 740), needs a column-span/drop
  rule.
- **Trailing caption boxes overhang the frame (box, not ink).** `proposal`: 2 `-5` boxes at 1280
  (x 1128, 48 px past) and 4 at 1024 (2 × `-3` at x 940, 116 px past; 2 × `-5` at x 872, 48 px
  past). `read-only`: 3 `-5` at 1280 and 6 at 1024 (3 × `-3`, 3 × `-5`). Ink inside in every case.
- **Phone `cluster-row-phone` name × meta wraps** on `peripheral lost — phone`: 2 ink pairs =
  **2642.65 / 2511.58 px² at 320** and **199.55 / 184.50 px² at 480** (row master's fixed 18/16
  boxes), ink stays inside the row.
- **400-wide text boxes stay `left`** (`sec-members`, `sec-quorum`, `sec-replica` on both laptop
  frames): a `leftright` on a 400-wide box collapses its width at smaller frames (recorded
  `no quorum` trap); ink inside at all widths.
- **Ride `notice-row · warning` cause wraps at 1024.** Row 740 → **580 → 324**, label/cause boxes
  700 → **540 → 284**. At 1024 the cause ink is **280.66 × 28.53** (2 lines) centred on its
  14-high box and **collides with its `label` ink 147.12 × 3.82 = 561.90 px²**, ending 1.52 px
  below the 44-high row; at 1280 it is one line (330.76 × 16.41). Needs a wrap rule / shorter
  copy — design decision, not a constraint.
- **Ride `parity-line` wraps at 1024.** Box 984 → **824 → 568**; ink 598.33 × 14.24 → unchanged
  at 1280 → **554.78 × 27.24 (2 lines)** at 1024, ink bottom 818.52 = **6.52 px past the
  bottom-bar top edge (812)**; no ink-ink collision (bar contents start y 832).
- **Ride frame, pre-existing at 1440 and unchanged at both widths:** 4 ink pairs — visible
  `cmp / scale-stepper` under `session-role` (3 pairs: `value` 426.30, `unit` 41.12,
  `glyph-plus` 68.60 px²) and `hrtick-200 × axis-hr-unit` 20.31 px².
- **Ride frame, new under `scale` on the session cells: 4 ink pairs `cell-N-unit ×
  cell-N-value`** — 118.30 / 25.84 / 45.81 / 59.91 px² at 1280 and **354.62 / 152.82 / 171.83 /
  213.24 px² at 1024** (the unit scales with its cell while the value ink stays fixed-size; same
  as `L03 Ride` and `peer catching up — laptop ride`). Needs a value/unit regroup inside the
  cell — design decision, not built here.
- **Ride bottom bar box-only collision at 1024:** `next-block` 400…544 vs `device-chips`
  504…808 (40 px box overlap; ink clears) — same as `L03 Ride`. No nav rail on this screen; the
  bar carries `bottom` only.

**Traps this pass used / measured.** The `plot` board's constraint was written **after**
`graph.insertChild(0, plot)` (recorded trap: a write before the reorder is lost) and read back as
`leftright`/`top` before cloning, so the clones read plot **832 → 672 → 416**, `block-fill-1`
166 → 134.08 → 83 and `xlabel-0` ink x 478.44 → 558.71 at 1024. `plot.appendChild(shape)` kept
the page position of all 32 moved shapes and all six `xlabel-*` exactly (parent coordinates read
back after the move: grids `0, y`, fills `0 / 166 / 333 …`, slots at `-83 / 83 / 250 / 416.2 /
582.6 / 749`, y 365). Every new board was created with `fills = []`, `strokes = []`,
`clipContent = false` (`penpot.createBoard()` starts with a white fill). A `constraintsHorizontal`
write on a text (`cause`) triggered a text-layout re-measure at the drawn size — the only ink
delta in the pass.

**Cleanup.** Clones `TMP-PL-320`, `TMP-PL-480`, `TMP-PR-1280`, `TMP-PR-1024`, `TMP-RO-1280`,
`TMP-RO-1024`, `TMP-RR-1280`, `TMP-RR-1024` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; no export files written to
`docs/penpot/exports`.

### DSN-10 · Cluster — reconverged / restored / share blocked / take over — frame-level constraints, 1280/1024 measured — 2026-12-15

Card `t_3eb047d2`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`DSN-10 · Cluster — reconverged — laptop` (`438, 45828`, 1440 × 900, 166 nodes, 2 direct children),
`DSN-10 · Cluster — restored — laptop` (`438, 46776`, 1440 × 900, 141, 29),
`DSN-10 · Cluster — share blocked — laptop` (`438, 47724`, 1440 × 900, 168, 4),
`DSN-10 · Cluster — take over — laptop` (`438, 48672`, 1440 × 900, 177, 2). Page **170 roots**,
**625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0
`TMP-`**, no export; no master edited.

**Mechanism.** 66 constraint property writes (19 / 21 / 7 / 19) — property writes only: no
`resize`, no layout mode, no `layoutChild` change, no master edit. `reconverged` and `take over`
already carried `cmp / laptop-shell` (chrome fluid) plus a `content` board at `264, 64` 1152 × 826
with `leftright`/`topbottom`, and that content is a flex column whose `gap / section-top` and four
`blk-*` blocks are `fill`/`fix` (the earlier shell/gap cards) — their **block internals** were still
`left`/`top` and 1152 wide, so they were not skipped: the 19 writes per frame are the rules, the
trailing captions, the row instances, `conv-1` on `reconverged` and the extra `cmp / cluster-row-wide`
row on `take over`. `restored` still carries the pre-shell `cmp / nav-rail` + `cmp / screen-header`
chrome and its blocks are hand-built direct children of the frame (no `content`, no `cluster-block`
instance): 7 chrome/band writes plus the 14 block writes. `share blocked` carries the old chrome and a
`cluster-block` instance (`264, 124` 1152 × 774, already `leftright`/`top`, no internal write): the same
7 writes as `pairing request` / `peripheral lost`.

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `reconverged — laptop` (19) | `blk-members`: `rule-sec-members` `leftright`/`top`; `cap-members-4`, `-5` `right`/`top`; `member-0..2` `leftright`/`top`. `blk-quorum`: `rule-sec-quorum` `leftright`/`top`. `blk-leases`: `rule-sec-leases` `leftright`/`top`; `cap-leases-4`, `-5` `right`/`top`; `lease-0..2` `leftright`/`top`. `blk-replica`: `rule-sec-replica` `leftright`/`top`; `cap-replica-5` `right`/`top`; `replica-0..2`, `conv-1` `leftright`/`top` |
| `restored — laptop` (21) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `notice-band`, `band-rule`, `cmp / notice-row` `leftright`/`top`; `rule-sec-members`, `rule-sec-quorum`, `rule-sec-leases` `leftright`/`top`; `cap-members-4`, `-5`, `cap-leases-4`, `-5` `right`/`top`; `member-0..2`, `lease-0..2` `leftright`/`top`; `cmp / statement-block` `leftright`/`top` (its `rule`, `line-0..5` already `leftright`; `label` stays `left`). The 400-wide `sec-members` / `sec-quorum` / `sec-leases` keep `left`/`top` |
| `share blocked — laptop` (7) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `notice-band`, `band-rule`, `cmp / notice-row` `leftright`/`top`; `cluster-block` stays `leftright`/`top` |
| `take over — laptop` (19) | same `blk-members` / `blk-quorum` / `blk-leases` 13 writes as `reconverged`; `blk-replica`: `rule-sec-replica` `leftright`/`top`; `cap-replica-5` `right`/`top`; `replica-0..2` and the extra `cmp / cluster-row-wide` row `leftright`/`top` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (166 / 141 /
168 / 177 nodes, stored in the plugin `storage` under `t_3eb047d2_base`), diffed in later calls after
the writes and again after the clones were deleted: **0 geometry diffs** (every `x/y/w/h` identical),
**0 ink diffs** (every `textBounds` identical), **0 text / fill / stroke / visibility diffs**, **0
missing**, **0 added**; only the 66 constraint values differ (19 / 21 / 7 / 19). Frames stay at their
drawn boxes and `flex = null`.

**Off-canvas clones — 8 created / 8 deleted** (`TMP-RC/RS/SB/TO-1280/1024` at page x 6000 / 7600),
measured in calls separate from the write and from clone creation, then deleted.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `reconverged` shell / header / `bottom-rule` | 1440 × 900 / 1440 × 64 / 1440 × 1 | **1280** × 900 / **1280 × 64 / 1280 × 1** | **1024** × 900 / **1024 × 64 / 1024 × 1** |
| `reconverged` header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `reconverged` shell `nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `reconverged` `content` | `264, 64` 1152 × 826 | `264, 64` **992 × 826** | `264, 64` **736 × 826** |
| `reconverged` `blk-*` (y 80 / 318 / 424 / 666) | `x 264` 1152 | **992** | **736** |
| `reconverged` rules / rows (`member/lease/replica-*`) | 1152 × 1 / 1152 × 56 | **992 × 1 / 992 × 56** | **736 × 1 / 736 × 56** |
| `reconverged` caps `-4` / `-5` box x (ink x) | 1172 / 1288 (1172 / 1288) | **1012 / 1128** (1012 / 1128) | **756 / 872** (756 / 872) |
| `reconverged` `fence` / `state` cell x | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| `reconverged` `controls` cell x / w | 940 / 216 | 940 / **56** | **740 / 200** (clamped) |
| `reconverged` `conv-1` box / ink | x 288, 1128 × 16 / 509.69 × 16.84 | **968 × 16** / 509.69 × 16.84 | **712 × 16** / 509.69 × 16.84 |
| `take over` shell / header / `bottom-rule` | 1440 × 900 / 1440 × 64 / 1440 × 1 | **1280** × 900 / **1280 / 1280** | **1024** × 900 / **1024 / 1024** |
| `take over` header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `take over` `content` | `264, 64` 1152 × 826 | `264, 64` **992 × 826** | `264, 64` **736 × 826** |
| `take over` `blk-*` (y 64.01 / 294.01 / 366.01 / 600.01) | `x 264` 1152 | **992** | **736** |
| `take over` rules / rows (incl. extra `cluster-row-wide`) | 1152 × 1 / 1152 × 56 | **992 / 992 × 56** | **736 / 736 × 56** |
| `take over` caps `-4` / `-5`, `fence` / `state` x | 1172 / 1288, 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| `take over` `controls` cell x / w | 940 / 216 | 940 / **56** | **740 / 200** (clamped) |
| `restored` header / `bottom-rule` / notice band | 1440 × 64 / 1440 × 1 / 1152 × 56 | **1280 / 1280 / 992** | **1024 / 1024 / 736** |
| `restored` header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `restored` `nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `restored` `rule-sec-members/quorum/leases` | x 264, 1152 × 1 | **264, 992 × 1** | **264, 736 × 1** |
| `restored` caps `-4` / `-5` box x (ink x) | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| `restored` rows `member/lease-*` + cells | x 264 1152 × 56; cells 940/216, 1172/1288 | **992 × 56**; 940/56, **1012 / 1128** | **736 × 56**; 740/200, **756 / 872** |
| `restored` `cmp / statement-block` / `rule` / `line-0` | 1152 / 1152 / 1128 | **992 / 992 / 968** | **736 / 736 / 712** |
| `restored` `sec-members` / `sec-quorum` / `sec-leases` box | 400 at 264 | unchanged | unchanged |
| `share blocked` header / `bottom-rule` / `nav-rail` | 1440 × 64 / 1440 × 1 / 240 × 900 | **1280 / 1280** / unchanged | **1024 / 1024** / unchanged |
| `share blocked` header `title-block` / `menu-slot` | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `share blocked` `notice-band` / `band-rule` / `notice-row` | 1152 × 56 / 1152 × 1 / 1152 × 44 | **992** | **736** |
| `share blocked` `cluster-block` | `264, 124` 1152 × 774 | **992 × 774** | **736 × 774** |
| `share blocked` rules / rows (`member/lease/replica-*`) | 1152 × 1 / 1152 × 56 | **992 / 992 × 56** | **736 / 736 × 56** |
| `share blocked` caps / cells (`fence` / `state` / `controls`) | 1172 / 1288; 940 / 216 | **1012 / 1128**; 940 / **56** | **756 / 872**; **740 / 200** |
| `share blocked` `store-line` box / ink | 1152 × 20 / 838.8 × 16.84 | **992 × 20** / 838.8 × 16.84 | **736 × 20** / **707.85 × 32.84** (2 lines) |
| `share blocked` `sec-replica` box | 760 at 264 | 760 at 264 | 760 at 264 (24 px wider than block) |

0 visible box or ink outside the frame at 1280 / 1024 on all four; **0 ink-ink collisions at 1280**
on all four (0 at 1440 as well). Text ink outside frame: **0** at all 8 clones. The `conv-1` and
statement lines stay one line at 712 (ink heights 16.84 / 16.84).

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` collapses at 736 on all four frames** (the recorded master defect):
  **13 ink pairs on `reconverged`** (9 rows), **12 on `take over`** (10 rows), **7 on `restored`**
  (6 rows), **13 on `share blocked`** (9 rows) — `owns × fence` (fence lands at frame x 756 over
  `owns` 712–928) and `controls × state` (`controls` clamped to a 200-wide box at 740–940); 0 at
  1280. A row below 1152 needs a column-span/drop rule, a design decision not a constraint tweak.
- **`share blocked` `store-line` wraps at 1024** alongside the row collapse: box 736, ink
  707.85 × 32.84 (2 lines), ink top **409.78 = 6.22 px above its box (416)**, overlaps its
  `cmp / chip-status` `label` above by **2.03 px** (`label × store-line` 147.19 px²) — same as
  controller change / link step. 0 at 1280.
- **Trailing caption boxes overhang the frame (box, not ink).** At both widths the `cap-*-5` boxes
  (x 1128, w 200) are 48 px past the frame; at 1024 the `cap-*-3` boxes (x 940, w 200) are 116 px
  past: `reconverged` 3 at 1280 / 6 at 1024, `take over` 3 / 6, `restored` 2 / 4, `share blocked`
  3 / 6. Ink stays inside in every case (ink-outside-frame 0).
- **`sec-replica` keeps its 760-wide box on `share blocked`** — 24 px wider than the 736 block at
  1024 (ink 361.28 inside); same class as the `cluster-block` master.
- **400-wide section labels stay `left`** (`sec-members` / `sec-quorum` / `sec-leases` on
  `restored`, and on the hand-built blocks of `reconverged` / `take over`): `leftright` on a 400
  box collapses it (recorded `no quorum` trap); ink stays inside at all widths.
- **`reconverged` / `take over` chrome and content shell were already fluid** (`cmp / laptop-shell`
  + `leftright`/`topbottom` content, flex column with `fill` blocks) — the open work was the block
  internals, not the shell. `restored` and `share blocked` still carry the pre-shell `cmp / nav-rail`
  + `cmp / screen-header` chrome (the 7 writes reproduce the shell numbers at 1280 / 1024:
  header 1280/1024, `title-block` 876/620, `menu-slot` 1216/960, rail 240 × 900, `nav-edge` 900 high).

**Traps this pass measured.** A naive path split on `/` breaks names that contain ` / `
(`cmp / nav-rail`, `cmp / screen-header`, `cmp / notice-row`, `cmp / cluster-row-wide`): the lookup
returned null and **6 / 5 / 1 writes were silently skipped** until the miss list caught them — the
first call reported `ok` counts only; always report the miss list and re-apply by name arrays. The
`close-overlay` actions carry **no destination** by design, so a dangling check must only flag a
missing destination on `navigate-to` / `open-overlay` (the naive check read 34 "dangling" while the
page was healthy; all 625 actions resolve: 506 + 85 destinations present, 34 close-overlay).

**Cleanup.** Clones `TMP-RC-1280`, `TMP-RC-1024`, `TMP-RS-1280`, `TMP-RS-1024`, `TMP-SB-1280`,
`TMP-SB-1024`, `TMP-TO-1280`, `TMP-TO-1024` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; no export files written to
`docs/penpot/exports`.

### DSN-10 · No eligible Main / Record only (laptop ride) · Parity / Take over — confirm (laptop) — frame-level constraints, 1280/1024 measured — 2026-12-15

Card `t_25fcf926`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`DSN-10 · No eligible Main — laptop ride` (`438, 15300`, 1440 × 900, 167 → **174** nodes after the
plot wrapper, 10 direct children), `DSN-10 · Record only — laptop ride` (`438, 16248`, 1440 × 900,
165 → **172**, 10), `DSN-10 · Parity — laptop` (`438, 49620`, 1440 × 760, 77, 6), `DSN-10 · Take
over — confirm — laptop` (`438, 50428`, 1440 × 900, 188, 41). Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**,
no export; no master edited.

**Mechanism.** 442 constraint property writes on 221 nodes (188 / 188 / 16 / 50) — property writes
only: no `resize`, no layout mode, no `layoutChild` change, no master edit — plus the L03 plot
wrapper on the two ride frames: **7 new boards** each (`plot` + six `xlabel-slot-*`), **32
reparents** each, drawn delta 0. Both ride frames are the full-screen ride shell (no nav rail) and
take the recorded L03 recipe: direct children + topbar/bottom-bar overrides, `overview` and
`session` cells `scale`, and the `graph` plot rebuilt as a transparent **`plot`** board (832 × 379
at graph-local `64, 78`, `leftright` right inset 88) holding the 9 grid lines (`leftright`), 17 data
shapes (`scale`) and six `xlabel-slot-*` boards (`scale`, 166 × 14, each holding its `xlabel`
`center`/`top` at a fixed 32 box). Both carry the **visible `notice-row · warning`** row inside the
graph `rail`, so row, `label` and `cause` take `leftright` (12 / 232 on the row, 24 / 16 inside).
`Parity` is the pre-shell `cmp / nav-rail` (hidden) + `cmp / screen-header` chrome and three
`cmp / statement-block` instances whose `rule` / `line-0…5` were already `leftright`: 8 nodes /
16 property writes. `Take over — confirm` is the pre-shell chrome + a hand-built cluster body
(4 rules, 5 trailing caps, 10 `cluster-row-wide` rows) with the `scrim` + a 480-wide
`cmp / notice-dialog` overlay on top: 25 nodes / 50 property writes.

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `No eligible Main — laptop ride` (94 nodes / 188 writes) | direct: `cmp / ride-topbar`, `graph`, `cmp / overview`, `session` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; `session-role` `right`/`top` (right inset 24); `cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue` stay `left`/`top` (fixed 360 column). Inside `cmp / ride-topbar`: `bottom-rule` `leftright`, `name-block/name` `leftright`, `cmp / scale-stepper` `right` (inset 24). Inside `bottom-bar`: `top-border` `leftright`, `device-chips` `right` (inset 216), `cmp / segmented` `right` (inset 24); `pause`, `next-block` stay `left`. Inside `graph`: `rail`, `rail/rail-rule`, `rail/notice-row · warning` `leftright` (row left 12, right inset 232); inside the row `label` and `cause` `leftright` (24 / 16); `hrtick-60…200` + `axis-hr-unit` `right` (inset 8); `tick-0…400`, `axis-power-unit` stay `left`. New `plot` `leftright`/`top`; its 9 `grid-*` `leftright`/`top`; 17 data shapes `scale`/`top` (`block-fill-1…7`, `block-line-1…6`, `plan-profile`, `cursor`, `trace-power`, `trace-hr`); 6 `xlabel-slot-*` `scale`/`top` at plot-local x `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y 365, each `xlabel-*` `center`/`top` at `67, 0` 32 × 14. Inside `cmp / overview` (instance): 15 children `scale`/`top`. Inside `session`: 14 children `scale`/`top` |
| `Record only — laptop ride` (94 / 188) | identical 94 nodes as `No eligible Main` (same geometry; copies differ only in the notice copy, the `session-role` copy and the 2-device `device-chips`) |
| `Parity — laptop` (8 / 16) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `parity · what must agree`, `parity · where it is checked`, `parity · when a member disagrees` `leftright`/`top` (their `rule` / `line-0…5` already `leftright`; `label` stays `left`); `parity-caption` `leftright`/`top`. `cmp / nav-rail` is hidden (`visible = false`) on this frame and stays hidden |
| `Take over — confirm — laptop` (25 / 50) | `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `rule-sec-members`, `-quorum`, `-leases`, `-replica` `leftright`/`top`; `cap-members-4`, `-5`, `cap-leases-4`, `-5`, `cap-replica-5` `right`/`top`; `member-0..2`, `lease-0..2`, `replica-0..2` and the extra `cmp / cluster-row-wide` row (at `264, 834`) `leftright`/`top`; `scrim` `leftright`/`topbottom`; `cmp / notice-dialog` `center`/`center` (480 × 214). The 400-wide `sec-members` / `sec-quorum` / `sec-leases` / `sec-replica` texts, the 12 `cap-*-0..3` boxes and the two `cmp / chip-status` stay `left`/`top` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (597 nodes
incl. the 4 roots: 167 / 165 / 77 / 188, stored in the plugin `storage` under `t_25fcf926_base`),
diffed by id in a later call: **0 geometry diffs** (absolute page `x/y` and `w/h` identical for every
baseline node), **0 ink diffs** (every `textBounds` identical — no text re-measured in this pass),
**0 text / fill / stroke / visibility diffs**, **0 missing**; only the constraint values differ; **7
added nodes** per ride frame (`plot` + six `xlabel-slot-*`). Frames stay at their drawn boxes and
`flex = null`. Re-read in a fresh call after the clones were deleted: boxes, `flex = null`, node
counts (174 / 172 / 77 / 188) and constraint state unchanged.

**Off-canvas clones — 8 created / 8 deleted** (`TMP-NE/RO/PA/TO-1280/1024` at page x 6000 / 7600),
measured in calls separate from the write and from clone creation, then deleted.

**`No eligible Main` and `Record only` — laptop ride (1440 drawn / 1280 / 1024):** both read
identically in geometry; copies differ in the notice copy, the `session-role` copy and the
`device-chips` content (3 devices / 2 read-only devices, same 304 × 32 box at 920).

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `name-block` / `name` box w | 1116 | **956** | **700** |
| `cmp / scale-stepper` x / `session-role` x (inset 24) | 1226 / 1216 | **1066 / 1056** | **810 / 800** |
| `session-role` ink x / w (frame) | NE 1176.61 / 79.39; RO 1191.69 / 64.31 | NE 1176.61 / 79.39; RO 1191.69 / 64.31 | NE **920.61** / 79.39; RO **935.69** / 64.31 |
| `cmp / stat-*` + `interval-queue` | `32, 88/232/316/436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local 64, 78) | 832 × 379 | **672 × 379** | **416 × 379** |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `-3` / `-7` w | 166 / 50 / 67 | **134.08 / 40.38 / 54.12** | **83 / 25 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` | 832 × 90.9 (py 173.85) | **672 × 90.9** | **416 × 90.9** |
| `trace-power` / `trace-hr` | 832 | **672** | **416** |
| `xlabel-slot-0` / `-5` (plot-local x) | `-83` / `749` 166 × 14 | **`-67.04` / `604.96`** 134.08 × 14 | **`-41.5` / `374.5`** 83 × 14 |
| `xlabel-0…5` ink x (frame) | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · **609.79 · 744.67 · 878.91 · 1013.31 · 1147.71** | 478.44 · **558.71 · 642.21 · 725.31 · 808.51 · 891.71** |
| `tick-0…400` / `axis-power-unit` x (frame) | 424 / 488 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` x (frame) | 1328 | **1168** | **912** |
| `rail` / `rail-rule` | 984 / 984 | **824 / 824** | **568 / 568** |
| `notice-row · warning` (rail-local 12, 6) | 740 × 44 | **580 × 44** | **324 × 44** |
| `label` / `cause` box (row-local 24) | 700 / 700 | **540 / 540** | **284 / 284** |
| `cause` ink (frame) | NE 322.97 × 14.24; RO 403.33 × 14.24 | NE 322.97 × 14.24; RO 403.33 × 14.24 | NE **268.06 × 27.24** (2 lines); RO **272.69 × 27.24** (2 lines) |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` (overview-local) | 196.8 / 59.04 | **164.8 / 49.44** | **113.6 / 34.08** |
| `ov-label-6` / `position` x (frame) | 1329.28 / 1161 | **1182.08 / 1041.16** | **946.56 / 849.42** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `cell-0…4-label` / `-value` box w | 196 | **164.13** | **113.14** |
| `cell-4-unit` x (session-local) | 849 | **710.95** | **490.07** |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / 1280 × 1 | **1024** × 88 / 1024 × 1 |
| `pause` / `next-block` x | 32 / 400 | unchanged | unchanged |
| `device-chips` / `cmp / segmented` x | 920 / 1240 | **760 / 1080** | **504 / 824** |

0 visible box or ink outside the frame at 1280 and 1024 (174 / 172 nodes); `xlabel` ink height stays
**14.24** (one line) at both widths; graph right inset 32, `hrtick` right inset 8,
`scale-stepper` / `segmented` right inset 24, `device-chips` right inset 216 — identical to the
recorded `L03 Ride` table and to `peer catching up` / `read-only ride`.

**`Parity — laptop` (1440 × 760 drawn / 1280 × 760 / 1024 × 760):**

| measure | 1440 × 760 (drawn) | 1280 × 760 | 1024 × 760 |
|---|---|---|---|
| `cmp / nav-rail` / `nav-edge` (hidden) | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| header `title` / `subtitle` ink | 61.59 × 32.06 / 401.46 × 16.84 at x 324 | unchanged | unchanged |
| 3 × `cmp / statement-block` box | `264, 88 / 300 / 512`, 1152 × 180 / 180 / 154 | `264, …` **992** × same | `264, …` **736** × same |
| block `rule` / `line-0…5` box w | 1152 / 1128 | **992 / 968** | **736 / 712** |
| block `label` box | 400 at 264 | 400 (left, unchanged) | 400 (unchanged) |
| every visible `line-*` ink height | 16.84 (1 line) | **16.84** | **16.84** (widest ink 706.2 in 712) |
| `parity-caption` box / ink | 1152 × 20 / 800.38 × 16.84 | **992 × 20** / 800.38 × 16.84 | **736 × 20** / **691.41 × 32.84** (2 lines) |

0 ink pairs, 0 ink outside the frame, 0 box overhang at 1280 and 1024.

**`Take over — confirm — laptop` (1440 × 900 drawn / 1280 / 1024):**

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `rule-sec-members/quorum/leases/replica` | x 264, 1152 × 1 | **264, 992 × 1** | **264, 736 × 1** |
| caps `-4` / `-5` box x | 1172 / 1288 | **1012 / 1128** | **756 / 872** |
| caps `-3` box x | 940 | 940 (unchanged) | 940 (unchanged, 116 px past frame) |
| 10 rows (`member/lease/replica-0..2` + `cmp / cluster-row-wide`) | x 264, 1152 × 56 | **264, 992 × 56** | **264, 736 × 56** |
| row cells `fence` / `state` box x; `controls` box x / w | 1172 / 1288; 940 / 216 | **1012 / 1128**; 940 / **56** | **756 / 872**; **740 / 200** (clamped) |
| `sec-members` / `sec-quorum` / `sec-leases` / `sec-replica` box | 400 at 264 | unchanged | unchanged |
| 2 × `cmp / chip-status` | `264, 332` 120 × 24 / `392, 332` 112 × 24 | unchanged | unchanged |
| `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `cmp / notice-dialog` (480 × 214, flex column) | `480, 344` | **`400, 344`** | **`272, 344`** |
| dialog `head` / `notice-body` / `actions` / `countdown-caption` w | 448 / 448 / 448 / 448 | unchanged | unchanged |

0 text ink outside the frame at 1280 and 1024.

**Findings — left open, not created here.**

- **`cmp / cluster-row-wide` collapses at 736 on `take over — confirm`**: **12 ink pairs at 1024**
  (4 `owns × fence` — member-1 388.03, lease-2 149.18, replica-0 45.07, `cluster-row-wide` 149.18;
  8 `controls × state` — member-1 818.14, member-2 166.61, lease-0 163.08, lease-1 163.08,
  replica-0 431.10, replica-1 176.54, replica-2 398.10, `cluster-row-wide` 440.39 px²), **0 at
  1280** — the recorded master collapse (`fence` lands at 756 over `owns` x 712–928, `controls`
  clamps to a 200 box at 740–940); needs a column-span/drop rule.
- **Dialog-over-scrim ink pairs (modal over dimmed content, not layout defects).** The
  `notice-dialog` is 480 wide and fixed, centred over a still-populated body: **3 pairs at 1440**
  (`cap-leases-1` × `notice-body` 373.31, `cap-leases-2` × `notice-body` 526.72, `lease-1/role` ×
  `action-primary/label` 427.89), **4 at 1280** (`cap-leases-1` 373.31, `cap-leases-2` 526.72,
  `lease-0/name` × `notice-body` 415.36, `lease-1/owns` × `action-secondary/label` 246.54), **9 at
  1024** (`sec-leases` × severity `mark` 45.44 and × `notice-title` 1609.85, `cap-leases-0/1/2` ×
  `notice-body` 880.07 / 373.31 / 272.02, `lease-0/name` 1170.56, `lease-1/name` ×
  `action-primary/label` 1239.27, `lease-1/role` × `action-secondary/label` 364.78, `lease-2/name`
  × `countdown-caption` 223.09). All behind the 0.6 scrim; the count moves because the centred
  dialog sits at a different place over the body. Nothing inside the dialog collides.
- **Trailing caption boxes overhang the frame (box, not ink), pre-existing at drawn size.**
  `cap-members-5`, `cap-leases-5`, `cap-replica-5` (x 1288, w 200) are **48 px past the 1440
  frame**; same 3 at 1280; at 1024 the three `-3` boxes (x 940, 200) are 116 px past plus the
  three `-5` (x 872) 48 px past = 6. Ink stays inside (text ink outside frame 0) at all widths.
- **`parity-caption` wraps at 1024**: box 1152 → 992 → 736; ink 800.38 × 16.84 → unchanged at 1280
  → **691.41 × 32.84 (2 lines)** at 1024; ink bottom 718.62 stays inside the 760 frame, 0 ink
  collision. The three statement blocks stay one line per line (ink height 16.84; widest ink 706.2
  in a 712 box, 5.8 px spare).
- **Ride `notice-row · warning` cause wraps at 1024 on both ride frames** (same as `read-only
  ride`): row 740 → 580 → 324, `label`/`cause` boxes 700 → 540 → 284. At 1024 NE cause ink
  268.06 × 27.24 (2 lines) and RO 272.69 × 27.24, colliding with the `label` ink by **208.42 px²**
  (NE) / **300.11 px²** (RO) and ending **1.52 px** below the 44-high row; one line at 1280
  (322.97 / 403.33 × 14.24). Needs a wrap rule / shorter copy — design decision, not a constraint.
- **Ride frames, new under `scale` on the session cells: 4 ink pairs `cell-N-unit × cell-N-value`**
  — 118.31 / 25.75 / 45.78 / 59.91 px² at 1280 and **354.61 / 152.82 / 171.83 / 213.24 px² at
  1024** (the unit scales with its cell while the value ink stays fixed-size) — same as `L03 Ride`,
  `peer catching up` and `read-only ride`; a fix is a value/unit regroup inside the cell, not a
  constraint.
- **Ride frames, pre-existing at 1440 and unchanged at both widths:** `No eligible Main` **3 ink
  pairs at 1440** — visible `cmp / scale-stepper` under `session-role` (`value-slot/unit` 38.78,
  `glyph-plus` 68.60 px²) and `hrtick-200 × axis-hr-unit` 20.32 px²; `Record only` **2** (same
  `glyph-plus` 68.60 and `hrtick-200` 20.32 — its shorter `session-role` copy "Record only" clears
  the `unit` ink at 1440 / 1280 / 1024). Both slots stay visible; the overlaps are drawn, not
  introduced.
- **Ride bottom bar box-only collision at 1024 (ink clears):** `next-block` 400…544 vs
  `device-chips` 504…808 (40 × 32) — same as `L03 Ride` / `read-only ride`; 0 at 1280. No nav rail
  on the ride screens (`bottom-bar` carries `bottom` only).
- **`Parity`, `Take over — confirm` and both ride topbars still carry pre-shell chrome**
  (`cmp / nav-rail` + `cmp / screen-header`, not `cmp / laptop-shell`); `Parity` keeps its
  `nav-rail` hidden (`visible = false`). The 16 writes reproduce the shell numbers at 1280 / 1024
  (header 1280 / 1024, `title-block` 876 / 620, `menu-slot` 1216 / 960, rail 240 × 900, `nav-edge`
  900 high).
- **400-wide text boxes stay `left`** (`sec-*` on `take over — confirm`, `label` in the parity
  statement blocks): a `leftright` on a 400-wide box collapses its width at smaller frames (recorded
  `no quorum` trap); ink stays inside at all widths.

**Traps this pass used / measured.** The `plot` board's constraint was written **after**
`graph.insertChild(0, plot)` (recorded trap: a write before the reorder is lost) and read back as
`leftright`/`top`; clones read plot **832 → 672 → 416**, `block-fill-1` 166 → 134.08 → 83 and
`xlabel-0` ink x 478.44 → 558.71 at 1024. `plot.appendChild(shape)` kept the page position of all 26
moved shapes and the six `xlabel-*` (plot-local grids `0, y`, fills `0 / 166 / 333 …`, slots at
`-83 / 83 / 250 / 416.2 / 582.6 / 749`, y 365; every new board `fills = []`, `strokes = []`,
`clipContent = false`). `center`/`center` on the 480-wide `cmp / notice-dialog` snaps x to the frame
centre (`(W − 480) / 2` → 400 at 1280, 272 at 1024) and leaves y at **344** at both widths — the
drawn +1 px centre offset is preserved (`(900 − 214) / 2 = 343` would have nudged it 1 px). Unlike
the `read-only ride` pass, the constraint writes on the texts did **not** trigger a re-measure: the
597-node baseline diff read 0 ink diffs.

**Cleanup.** Clones `TMP-NE-1280`, `TMP-NE-1024`, `TMP-RO-1280`, `TMP-RO-1024`, `TMP-PA-1280`,
`TMP-PA-1024`, `TMP-TO-1280`, `TMP-TO-1024` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; no export files written to
`docs/penpot/exports`.

### DSN-08 · Backup & restore (laptop + phone) · Data & privacy (laptop + phone) — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_f78a351c`. File `V01.1`, page `Page 1`. Four root boards, `frame.flex` **still `null`**:
`DSN-08 · Backup & restore — laptop` (`438, 27768`, 1440 × 900, 72 nodes incl. frame, 21 direct
children), `DSN-08 · Backup & restore — phone` (`0, 30244`, 390 × 844, 32, 20), `DSN-08 · Data &
privacy — laptop` (`438, 28716`, 1440 × 900, 139 → **142** nodes after the column wrapper, 18 → **4**
direct children), `DSN-08 · Data & privacy — phone` (`0, 31112`, 390 × 844, 41, 14). Page **170
roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**,
**0 `TMP-`**; no export; no master edited.

**Mechanism.** 106 constraint property writes on 106 nodes (23 / 22 / 47 / 14 — 105 pre-existing
plus the new wrapper) and **20 `layoutChild` sizing writes** on `Data & privacy — laptop` only (2
columns `fill`/`fix`, 9 × `label-block` `fill` + `maxWidth 320`, 9 × `value-block` `fill` +
`maxWidth 240`); **3 new boards** (`privacy-columns`, `col-device`, `col-out`), **15 reparents**; no
`resize`, no layout mode on any frame, no master edit. Three bodies stay hand-built absolute and
take constraints alone — chrome, `leftright` on every full-width line/text (the drawn box shrinks
with the frame by the same delta, and every laptop text stays one line), `right` with the drawn
24 px (laptop) / 16 px (phone) inset on trailing controls, `nav-rail` + `nav-edge` `topbottom`,
and `bottom` on the phone `cmp / button-primary` (60 px inset, proven on a 390 × 1200 clone).
`Data & privacy — laptop` is a 560 + 32 + 560 two-column body like L07: the pair sits in one
transparent flex row (`privacy-columns`, `264, 96`, 1152 × 394, `fills = []`, `strokes = []`,
`clipContent = false`, `columnGap 32`, padding 0, `alignItems start`) whose columns are
`horizontalSizing fill` / `verticalSizing fix`; the columns stay layout-less and their children
follow by `leftright`; each of the nine `pref-row-wide` instances gets the capped-fill pair so the
two text columns shrink together instead of the value column collapsing (see trap).

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `Backup & restore — laptop` (23) | `cmp / screen-header` `leftright`/`top`; its `bottom-rule` `leftright`/`top`; `cmp / nav-rail` `left`/`topbottom`; its `nav-edge` `left`/`topbottom`; 16 `leftright`/`top`: `sec-restore`, `file-1`, `file-1-meta`, `div-1`, `file-2`, `file-2-meta`, `file-2-why`, `div-2`, `sec-how`, `how-1`, `how-2`, `how-3`, `replica-note`, `auto-note`, `sec-contains`, `contains-1`; 3 `right`/`top`: `cmp / button-secondary`, `file-2-flag`, `cmp / button-primary` |
| `Backup & restore — phone` (22) | `cmp / screen-header-phone` `leftright`/`top`; 17 `leftright`/`top`: `sec-restore`, `file-1`, `file-1-meta`, `div-1`, `file-2`, `file-2-meta`, `file-2-why`, `div-2`, `sec-how`, `how-1`, `how-2`, `how-3`, `replica-note`, `div-3`, `sec-contains`, `contains-1`, `cmp / button-primary` (also `bottom`); 2 `right`/`top`: `restore-hit`, `file-2-flag`; inside `cmp / button-primary`: `bg`, `label` `leftright`/`top` |
| `Data & privacy — laptop` (47) | chrome 4: `cmp / screen-header` `leftright`/`top`, its `bottom-rule` `leftright`/`top`, `cmp / nav-rail` `left`/`topbottom`, its `nav-edge` `left`/`topbottom`; `about` `leftright`/`top`; new `privacy-columns` `leftright`/`top`; `col-device` 6: `sec-device`, 5 rows `leftright`/`top` (`cmp / button-secondary` stays `left`/`top`, 200 × 40); `col-out` 8: `sec-out`, 4 rows, `out-note`, `export-label`, `export-guarantee` `leftright`/`top`; inside each of the 9 rows: `label` `leftright`/`top`, `value` `leftright`/`top`, `divider` `leftright`/`top` (27) |
| `Data & privacy — phone` (14) | all 14 direct children `leftright`/`top`: `cmp / screen-header-phone`, `sec-device`, 6 × `cmp / pref-row-phone`, `sec-out`, `out-note`, `sec-wk`, `wk-note`, `about`, `export-guarantee` |

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (284
nodes, stored in the plugin `storage` under `t_f78a351c_base`), keyed by id and diffed in later
calls after the writes, after the reparent fix and again after the clones were deleted: **0
geometry diffs** (every `x/y/w/h` identical), **0 ink diffs** (every `textBounds` identical), **0
text / fill / stroke / visibility / opacity diffs**, **0 missing**, **3 added** (`privacy-columns`
1152 × 394 at `264, 96`, `col-device` 560 × 360, `col-out` 560 × 394). 105 pre-existing nodes
carry the new constraint values and 20 nodes the new `layoutChild` sizings; frames stay at their
drawn boxes, `flex = null`. Drawn-size audit (baseline): `Backup & restore — laptop` 65 visible
nodes — 1 box outside frame (`cmp / button-secondary/label`, pre-existing), 0 ink outside, 0 ink
pairs; the other three frames 0 / 0 / 0.

**Off-canvas clones — 9 created / 9 deleted** (BRL & DPL at 1280 / 1024, BRP & DPP at 320 / 480,
plus one taller `TMP-BRP-390H`), measured in calls separate from the write and from clone
creation, then deleted (`TMP-DPL-1280/1024` were re-made after the row fix, see trap).

`Backup & restore — laptop` (1440 × 900 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `sec-restore` / `sec-how` / `sec-contains` box | 800 × 16 | **640 × 16** | **384 × 16** |
| `file-1` / `file-2` box (ink 131.34 × 20.04) | 700 × 20 | **540** | **284** |
| `file-1-meta` box (ink 270.87) / `file-2-meta` (187.51) | 760 × 18 | **600** | **344** |
| `file-2-why` box (ink 144.56) | 900 × 18 | **740** | **484** |
| `cmp / button-secondary` x | 1284 (right inset 24) | **1124** | **868** |
| `div-1` / `div-2` | 264, 1152 × 1 | **264, 992 × 1** | **264, 736 × 1** |
| `file-2-flag` box x / ink right edge | 1180 / 1416 | **1020 / 1256** | **764 / 1000** |
| `how-1…3`, `replica-note`, `auto-note`, `contains-1` box | 1100 × 20 | **940** | **684** |
| their ink (w × h) | 378.25 / 489.36 / 412.71 / 373.18 / 390.36 / 589.27 × 16.84 / 14.24 | unchanged | unchanged (1 line) |
| `cmp / button-primary` x | 1216 (right inset 24) | **1056** | **800** |

0 ink pairs, 0 ink outside frame, 0 visible box outside frame beyond the pre-existing 200-wide
`button-secondary/label`. Every content text stays one line at both widths (widest ink 589.27 in
684 px at 1024).

`Backup & restore — phone` (390 drawn / 320 / 480):

| measure | 390 × 844 | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288 × 48** | `16, 16` **448 × 48** |
| header `title-block` w / `action-slot` x (frame) | 246 / 330 | **176 / 260** | **336 / 420** |
| `sec-restore` / `div-1…3` / `sec-how` / `sec-contains` | `16, y` 358 | **288** | **448** |
| `file-1` / `file-1-meta` / `file-2` / `file-2-meta` box | 280 | **210** | **370** |
| `restore-hit` x (88 × 44, right inset 16) | 286 | **216** | **376** |
| `file-2-flag` box x / ink right edge | 296 / 374 | **226 / 304** | **386 / 464** |
| `file-2-why` / `how-1…3` / `replica-note` / `contains-1` box | 358 | **288** | **448** |
| `how-1` ink | 258.28 × 16.84 | 258.28 × 16.84 | 258.28 × 16.84 |
| `how-2` ink | 290.77 × 16.84 | **242.33 × 32.84** (2 lines) | 290.77 × 16.84 |
| `how-3` ink | 297.4 × 16.84 | **267.95 × 32.84** (2 lines) | 297.4 × 16.84 |
| `contains-1` ink | 333.08 × 32.84 | 255.88 × 32.84 | **379.1 × 16.84** (1 line) |
| `cmp / button-primary` box | `16, 736` 358 × 48 | **288 × 48** | **448 × 48** |

0 ink pairs and 0 ink outside frame at 480; at 320 two ink pairs from the wrapped `how-2` /
`how-3` (see findings). **Height proof** (`TMP-BRP-390H`, 390 × 1200): `cmp / button-primary`
moves 736 → **1092** (358 × 48, bottom inset **60** kept); `bg` / `label` follow; everything
above (`sec-restore` 84, `how-1` 292, `div-3` 404, `contains-1` 444) keeps its y.

`Data & privacy — laptop` (1440 × 900 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `privacy-columns` (new) | `264, 96` 1152 × 394 | **992 × 394** | **736 × 394** |
| `col-device` / `col-out` (x frame) | 264 / 856, 560 × 360 / 560 × 394 | **480 × 360 / 480 × 394 (776)** | **352 × 360 / 352 × 394 (648)** |
| 9 rows + `sec-device` / `sec-out` | 560 × 56 / 560 × 18 | **480 × 56 / 480 × 18** | **352 × 56 / 352 × 18** |
| row `label-block` / `label` box | 320 | **240** | **176** |
| row `value-block` / `value` box | 240 at 320 | **240 at 240** | **176 at 176** |
| row `value` ink right edge (left / right col) | 824 / 1416 | **744 / 1256** | **616 / 1000** |
| row `divider` | 560 × 1 | **480 × 1** | **352 × 1** |
| `cmp / button-secondary` | `264, 416` 200 × 40 | unchanged | unchanged |
| `out-note` box / ink | 560 × 48 / 527.87 × 27.24 | **480 × 48** / 480.92 × 27.24 | **352 × 48** / 328.37 × 27.24 |
| `export-label` x / box | 848 / 560 × 16 | **768** / 480 × 16 | **640** / 352 × 16 |
| `export-guarantee` box / ink | 560 × 34 / 539.19 × 27.24 | **480 × 34** / 447.52 × 27.24 | **352 × 34** / **339.51 × 40.24** (3 lines) |
| `about` box / ink | 264, 500 900 × 16 / 141.63 × 14.24 | **740 × 16** | **484 × 16** |

0 ink pairs, 0 ink outside frame, 0 visible box outside frame at 1280 and 1024; labels stay one
line (max ink 117.58 in 176 px at 1024); all nine values stay one line at both widths. `col-out`
keeps the 32 px gap (`264 + 480 + 32 = 776`, `264 + 352 + 32 = 648`) and the right column ends at
`frame − 24` (1256 / 1000).

`Data & privacy — phone` (390 drawn / 320 / 480):

| measure | 390 × 844 | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` w / `action-slot` x (frame) | 246 / 330 | **176 / 260** | **336 / 420** |
| `sec-device` / `sec-out` / `sec-wk`, `out-note`, `wk-note`, `about`, `export-guarantee` | `16, y` 358 | **288** | **448** |
| 6 × `cmp / pref-row-phone` | `16, y` 358 × 48 | **288 × 48** | **448 × 48** |
| row `label` box | 206 | 206 (unchanged) | 206 (unchanged) |
| row `value` box x / w | 206 / 124 | **206 / 54** | **206 / 214** |
| row `chevron` box x (frame) | 352 | **282** | **442** |
| `out-note` ink | 355.04 × 27.24 | 278.97 × 27.24 | 442.32 × 27.24 |
| `export-guarantee` ink | 343.59 × 27.24 | 257.91 × 27.24 | **368.75 × 14.24** (1 line) |

0 ink pairs, 0 ink outside frame, 0 visible box outside frame at 320 and 480. Row values wrap at 320
(see findings).

**Nodes that follow** (visible, box-compared at both widths): `Backup & restore — laptop` 31 of
65 (the 8 header nodes, the 3 `button-secondary` and 3 `button-primary` nodes, and all 17 content
nodes; the 34 unchanged are the fixed 240-wide rail subtree, `back` / `chevron` and hidden
`subtitle`); `Backup & restore — phone` 26 of 29 (the 3 unchanged are `back-block` / `back` /
`back-glyph`); `Data & privacy — laptop` 80 of 117 (8 header nodes, wrapper 1 + columns 2 +
`about` 1 + `sec-device` / `sec-out` / `out-note` / `export-label` / `export-guarantee` 5 + 63
row-internal nodes; the 37 unchanged are the 32-node nav-rail subtree, header `back` / `chevron`
and `cmp / button-secondary` with `bg` / `label`); `Data & privacy — phone` 29 of 38 (the 9
unchanged are `back-block` / `back` / `back-glyph` and the 6 fixed 206-wide row labels).

**Findings — left open, not created here.**

- **`Backup & restore — phone` `how-2` / `how-3` wrap at 320:** 2 ink pairs at 320 (`how-1 ×
  how-2` 203.52 px², `how-2 × how-3` 2142.16 px²), 0 at 390 / 480. `how-2` ink 242.33 × 32.84 (2
  lines, top 309.78 = 6.22 px above its 316 box, bottom 342.62); `how-3` ink 267.95 × 32.84 (top
  333.78, bottom 366.62). One line needs ink 297.4 → box 297.4 → **frame 345.4**; 320 is the copy
  floor. Shorter copy or a wrap rule is a design decision.
- **`Data & privacy — laptop` `export-guarantee` wraps to 3 lines at 1024:** ink 339.51 × 40.24
  in its 34-high box (ink 455.28 … 495.52 — 5.52 px below the box, 4.48 px above `about` at 500),
  2 lines at 1440 / 1280 (ink height 27.24), 0 ink collision at any width.
- **`Data & privacy — phone` `pref-row-phone` values wrap at 320:** 4 of 6 — `Rides stored`
  40.15 × 32.84, `Retention` 52.94 × 32.84, `Value` 38.51 × 32.84 (2 lines), `Templates` 51.99 ×
  48.84 (3 lines) — in the 54-wide `value` box; `Last backup` (34.42) and `Ride upload` (16.22)
  stay one line. Ink right overshoot **2.62 px** past the 54 box (the recorded L07 note); 0 ink
  pairs (chevron ink starts 299.66 vs deepest value ink right 278.62); `Templates` ink bottom
  556.62 = 0.62 px past its 48-high row, next `wk-note` at 564. 0 at 480 (all six one line).
- **`Backup & restore — laptop` `cmp / button-secondary` label: off-centre and 44 px past the
  frame, pre-existing at drawn size.** The instance is 132 × 40 at `1284, 138` but its `label`
  still carries the master's 200-wide box (`1284 … 1484`, 44 px past the 1440 frame; same 44 px at
  1280 / 1024): ink `1362.58 … 1405.42` is centred 34 px right of the button centre (`1350`),
  10.58 px from the button's right edge and 78.58 from its left. Box and ink stay as drawn; ink
  stays inside the frame at all widths.
- **`Data & privacy — laptop` `export-label` / `export-guarantee` sit 8 px left of the column
  grid** (drawn x 848 vs column 856; 768 vs 776 at 1280, 640 vs 648 at 1024) — the `leftright`
  constraint keeps the drawn offset.
- **Pre-existing glyph overshoots, identical at 1440:** header-phone `title` ink 32.06 high in
  its 30-high `title-block` (1.13 px, both phone frames); rail icons ink 26.86–30.58 in 24-high
  boxes (rail fixed, unchanged).
- **All four frames still carry the pre-shell chrome** (`cmp / nav-rail` + `cmp / screen-header`
  on both laptop frames, not `cmp / laptop-shell`): the 4 chrome writes reproduce the shell
  numbers at 1280 / 1024 (header 1280 / 1024, `title-block` 876 / 620, `menu-slot` 1216 / 960,
  rail 240 × 900, `nav-edge` 900 high). `about` on `Data & privacy — laptop` stays a frame-level
  line (900 → 740 → 484) below both columns.
- **Masters untouched.** `cmp / screen-header`, `cmp / nav-rail`, `cmp / screen-header-phone`,
  `cmp / pref-row-wide`, `cmp / pref-row-phone`, `cmp / button-primary`, `cmp / button-secondary`
  carry no edit; the shell overrides (`bottom-rule`, `nav-edge`) are per-frame instance writes,
  as recorded for L06 / the DSN-10 cards.

**Traps this pass measured.**

- **`setParentXY` is parent-relative, `.x` is page-absolute.** Reparenting the 15 column children
  and then passing the frame-relative offset (`oldX − 264, oldY − 96` to a shape whose `.x` read
  `702, 28812`) threw every child to page `1140, 57528` (438 / 28 716 off). Corrected in the next
  call from the id-keyed baseline (`setParentXY(c, base.x − col.x, base.y − col.y)`), then delta 0.
  Compute the offset from the new parent's `.x` / `.y` or from the snapshot — never from the
  frame's own numbers.
- **`divider` and `value` are absolute children of flex parents — `layoutChild.horizontalSizing =
  'fill'` on `divider` reads back `fill` and does nothing.** The divider stayed 560 wide (80 px
  past the 480-wide row at 1280, 208 px past at 1024, 4 boxes outside the frame in the right
  column); the fix is the constraint `leftright`. `value` inside `value-block` behaves the same
  way (constraint `leftright` worked; its `layoutChild` read `hs=fix`, `abs=true`).
- **One capped fill is not enough in a 320 / 240 row.** With only `value-block` `fill` + `maxWidth
  240`, a 1024 column (352) leaves the fixed 320 `label-block` and a **32-wide** value cell: five
  values wrapped 3–4 lines (ink heights 48.84 / 64.84, ink 4.62 px past the 56-high row, 1 ink pair
  `row-rides-stored × row-retention` 17.96 px²). Giving `label-block` the same capped fill (`fill`
  + `maxWidth 320`) restores the drawn 320 / 240 at the base size and splits **240 / 240 at 1280,
  176 / 176 at 1024** — all nine values one line. One constraint was also written on the `label`
  text (`leftright`) so its 320 box follows the shrinking block instead of overhanging it.
- **Re-clone after a layout change.** The first `TMP-DPL-1280/1024` pair was made before the row
  fix; an existing clone keeps the pre-edit layout, so both were deleted and re-created after the
  change and measured again in a later call.

**Cleanup.** Clones `TMP-BRL-1280`, `TMP-BRL-1024`, `TMP-BRP-320`, `TMP-BRP-480`,
`TMP-BRP-390H`, `TMP-DPL-1280`, `TMP-DPL-1024`, `TMP-DPP-320`, `TMP-DPP-480` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read
in a later call: 287 nodes (284 + 3 boards), 0 geometry / 0 ink diffs; no export files written to
`docs/penpot/exports`.

### DSN-08 · Delete old rides (laptop + phone) · Heart-rate zones (laptop + phone) — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_fd1c098b`. File `V01.1`, page `Page 1`; roots `DSN-08 · Delete old rides — laptop`
(`438, 29664`, 1440 × 900, 91 nodes, 24 direct, 5 instance roots), `DSN-08 · Delete old rides —
phone` (`0, 31980`, 390 × 844, 55 nodes, 24 direct, 3 instance roots), `DSN-08 · Heart-rate zones
— laptop` (`438, 30612`, 1440 × 900, 107 nodes = 105 + 2 new boards, 24 direct, 4 instance
roots), `DSN-08 · Heart-rate zones — phone` (`0, 32848`, 390 × 844, 62 nodes, 22 direct, 10
instance roots); all four `frame.flex = null`. Page **170 roots**, **625 interactions** (506
navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited.

**Mechanism — Delete old rides — laptop (20 constraint writes on 20 nodes).** Frame stays
layout-less. Direct children: `cmp / screen-header` `leftright`/`top` (+ `bottom-rule`
`leftright`/`top`), `cmp / nav-rail` `left`/`topbottom` (+ `nav-edge` `left`/`topbottom`),
`opt-cap-0..2` `leftright`/`top` (box 800 → **640 → 384**, drawn right inset 344 kept; max ink
308.85 fits 384), `div-0..2`, `consequence` (+ its 4 children `consequence-head/-count/-rule/-kept`
`leftright`), `never-list`, `never-note` `leftright`/`top`; `cmp / button-primary` `right`/`top`
(`1216 → 1056 → 800`, ends at `frame − 24`); `scrim` `leftright`/`topbottom`; `card`
(`cmp / dialog` instance, 406 × 190) **`center`/`center`** (`517 → 437 → 309` at y 355, the
dialog-shell rule `(W − 406) / 2`). Fixed `left`/`top` and unchanged: `cmp / section-label`
(464 box, ink 84.4), radios + `radio-dot`, `opt-label-0..2` (700 box ends 996 < 1024),
`schedule` (700 box ends 964), `never-label`, button internals (200 wide). No `layoutChild`
write, no new board.

`Delete old rides — laptop` (1440 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `opt-cap-0..2` box w (ink max 308.85) | 800 at x 296 | **640** | **384** |
| `div-0..2` | 264, y 1152 × 1 | **992 × 1** | **736 × 1** |
| `consequence` | 264, 320 1152 × 128 | **992 × 128** | **736 × 128** |
| its head/count / rule/kept box w | 1000 / 1100 | **840 / 940** | **584 / 684** |
| `cmp / button-primary` | `1216, 812` 200 × 40 | **`1056`** | **`800`** |
| `never-list` / `never-note` box w | 1100 | **940** | **684** |
| `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `card` | `517, 355` 406 × 190 | **`437`, 355** 406 × 190 | **`309`, 355** 406 × 190 |

`Delete old rides — phone` (390 drawn / 320 / 480): **27 constraint writes + 1 `layoutChild`
fill** = 28 changed nodes. Direct 20: `cmp / screen-header-phone`, `sec-keep`, `opt-label-0..2`,
`opt-cap-0..2`, `div-0..2`, `consequence`, `schedule`, `cmp / button-primary`,
`rule-never`, `never-label`, `never-list`, `never-note`, `cmp / notice-dialog` `leftright`/`top`;
`scrim` `leftright`/`topbottom`. Nested: the 4 `consequence` children `leftright`/`top`;
`cmp / button-primary/bg` + `label` `leftright`/`top`; `cmp / notice-dialog/notice-body`
`layoutChild.horizontalSizing` **`fix` → `fill`** (instance local override was `fix/fix`; vertical
stays `fix`, 40 high); hidden `countdown-track/fill` `leftright`/`top`. Radios + `radio-dot` keep
drawn `left`/`top`. The dialog instance stays `leftright`/`top` (11 Notice dialog rule), inner
256 / 416 at the 16 px inset.

`Delete old rides — phone` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| `opt-label-*` / `opt-cap-*` box w | 320 at x 44 | **250** | **410** |
| `div-*` / `sec-keep` / `schedule` / `never-*` | `16, y` 358 | **288** | **448** |
| `consequence` | `16, 308` 358 × 104 | **288 × 104** | **448 × 104** |
| its 4 children box w (ink max 235.4) | 326 at x 16 | **256** | **416** |
| `cmp / button-primary` + `bg` / `label` w | `16, 468` 358 × 48 | **288 × 48** | **448 × 48** |
| `scrim` | 390 × 844 | **320 × 844** | **480 × 844** |
| `cmp / notice-dialog` | `16, 340` 358 × 164 | **288 × 164** | **448 × 164** |
| dialog `head` / `actions` w / `notice-title` w | 326 / 326 / 302 | **256 / 256 / 232** | **416 / 416 / 392** |
| `notice-body` box / ink | 326 × 40 / 285.12 × 19.42 | **256 × 40** / **240.03 × 37.42** (2 lines) | **416 × 40** / 285.12 × 19.42 |
| `action-primary` / `action-secondary` label w | 159 / 159 | **124 / 124** | **204 / 204** |
| action label inks (in 124 at 320) | 94.82 / 43.12 | fits | fits |
| `never-list` ink | 338.63 × 32.84 (2 lines) | **287.36 × 32.84** (2 lines) | **437.28 × 16.84** (1 line) |
| hidden `countdown-track/fill` box | 326 × 2 | **326 × 2** (hidden, 38 px past 320 frame) | 326 × 2 |

**Mechanism — Heart-rate zones — laptop (41 constraint writes on 41 nodes + 4 `layoutChild`
writes + 2 new boards + 20 reparents).** Constraints: header + `bottom-rule` `leftright`/`top`;
`cmp / nav-rail` + `nav-edge` `left`/`topbottom`; `sec-zones-r` (716 → **556 → 300**, ink 110.17),
`rule-zones`, `div-Z1..5`, `zones-note`, `rule-change`, `change-note`, `rule-power` `leftright`/`top`;
both `cmp / pref-row-wide` instances `leftright`/`top` with `row/value-block`
`layoutChild.horizontalSizing` `fix` → **`fill`** (852 → **692 → 436**), absolute `value` and
`divider` `leftright`/`top`.

The hand-built table (18 text cells, direct frame children spanning `264 … 1416`) got a new
transparent board **`zones-table`** at `264, 284` 1152 × 252 (`fills = []`, `strokes = []`,
`clipContent = false`, `leftright`/`top`); the 3 header labels and 15 row cells (5 ×
`z`/`pct`/`bpm`) were reparented into it (**18 reparents**, boxes preserved) and all 18 take
horizontal **`scale`** (table-column rule: header and rows share the 1152 container). Columns
400 / 200 / 152 → **344.44 / 172.22 / 130.89** @1280 and **255.56 / 127.78 / 97.11** @1024, the
`bpm` column ending flush at `frame − 24`; max ink per column 13.46 / 51.85 / 46.23 and headers
26.25 / 47.89 / 21.26 stay one line in 97.11 at 1024.

The power pair (`power-line` at 264, `power-note` at 856, each 560 wide) got a new transparent board
**`power-cols`** at `264, 836` 1152 × 18 (`fills = []`, `strokes = []`, `clipContent = false`,
`leftright`/`top`, flex **row**, `columnGap 32`, padding 0, `alignItems start`); both texts moved in
(**2 reparents**) with `layoutChild` `fill`/`fix` + **`maxWidth 560`**: **560 / 560** at 1440 →
**480 / 480** at 1280 (x 0 / 512) → **352 / 352** at 1024 (x 0 / 384); inks 183.96 / 293.88 fit
352. Fixed `left`/`top`: `over-maxhr`, `maxhr-big`, `maxhr-source` (560 box ends 824 < 1024),
`maxhr-note`, `sec-zones`, `sec-change`, `sec-power`.

`Heart-rate zones — laptop` (1440 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `sec-zones-r` w | 716 at x 700 | **556** | **300** |
| `rule-zones` / `div-Z1..5` / `rule-change` / `rule-power` | 1152 × 1 | **992 × 1** | **736 × 1** |
| `zones-note` / `change-note` w | 1152 | **992** | **736** |
| `zones-table` | `264, 284` 1152 × 252 | **992 × 252** | **736 × 252** |
| table columns `h1` / `h2` / `h3` box (x, w) | 264 / 700 / 1264, w 400 / 200 / 152 | **264 / 639.44 / 1125.11, w 344.44 / 172.22 / 130.89** | **264 / 542.55 / 902.89, w 255.56 / 127.78 / 97.11** |
| row `z` / `pct` / `bpm` boxes (x, w) | 264 / 700 / 1264, w 400 / 200 / 152 | **same as header** | **same as header** |
| `cmp / pref-row-wide` row w | 1152 | **992** | **736** |
| row `value-block` w | 852 at 300 | **692** | **436** |
| row `value` box w / ink | 852 / 48.26 × 22.09 | **692**, right-aligned at row end 1256 | **436**, ink ends ≈1000 |
| `power-cols` | `264, 836` 1152 × 18 | **992 × 18** | **736 × 18** |
| `power-line` / `power-note` box (x, w) | 264, 560 / 856, 560 | **264, 480 / 776, 480** | **264, 352 / 648, 352** |

**Mechanism — Heart-rate zones — phone (36 constraint writes on 36 nodes).** Direct 21: header
`leftright`/`top`; `cmp / chip-status` `right`/`top` (16 right inset); `maxhr-source`,
`maxhr-note`, `sec-zones`, `zones-note`, `rule-maxhr`, `sec-change`, `est-note`, `rule-power`
`leftright`/`top`; 5 × `cmp / hr-zone-row` and 3 × `cmp / pref-row-phone` `leftright`/`top`;
header `col-1`, `col-2` **`scale`**, `col-3` **`right`** (right inset 32). Nested in each of the 5
rows: `name` + `range` **`scale`**, `pct` **`right`** (row end inset 0), `chip` fixed `left`
4 px. `maxhr-value` fixed `left`/`top` (200 × 40). The hybrid keeps `col-2` on the row `range`
column (`146.05` vs `146.32` at 320; `219.08` vs `218.73` at 480) and preserves the drawn 16 px
offset of `col-3` left of `pct` (`204 / 220` at 320, `364 / 380` at 480; `274 / 290` at 390);
`pct` stays 84 wide, right aligned, ink ending flush at the row right edge (304 / 464).

`Heart-rate zones — phone` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| `maxhr-value` | `16, 84` 200 × 40 | unchanged | unchanged |
| `cmp / chip-status` x (16 right inset) | 254 | **184** | **344** |
| `maxhr-source` box / ink | 300 / 217.02 × 15.54 | **230** / 217.02 × 15.54 | **390** / 217.02 × 15.54 |
| `maxhr-note`, `sec-zones`, `zones-note`, `sec-change`, `est-note` box w | 358 | **288** | **448** |
| `rule-maxhr` / `rule-power` | 358 × 1 | **288 × 1** | **448 × 1** |
| `col-1` box (x, w) | 16, 120 | **13.13, 98.46** | **19.69, 147.69** |
| `col-2` box (x, w) | 178, 88 | **146.05, 72.21** | **219.08, 108.31** |
| `col-3` box (x, w) | 274, 84 | **204, 84** | **364, 84** |
| 5 × `cmp / hr-zone-row` | `16, y` 358 × 44 | **288 × 44** | **448 × 44** |
| row `name` box (x, w) | 28, 150 | **25.65, 120.67** | **31.02, 187.71** |
| row `range` box (x, w) | 178, 104 | **146.32, 83.66** | **218.73, 130.15** |
| row `pct` box (x, w) / ink right end | 290, 84 / 374 | **220, 84** / **304** | **380, 84** / **464** |
| row ink gap range → pct | — | **8.35** (229.32 → 237.67) | — |
| 3 × `cmp / pref-row-phone` | `16, y` 358 × 48 | **288 × 48** | **448 × 48** |
| row `label` / `value` / `chevron` box | 206 / 124 at 206 / 22 at 336 | **206 / 54 at 206 / 22 at 266** | **206 / 214 at 206 / 22 at 426** |
| `zones-note` ink | 305.7 × 14.24 (1 line) | **284.9 × 27.24** (2 lines) | 305.7 × 14.24 (1 line) |
| `est-note` ink | 354.29 × 27.24 (2 lines) | **273.67 × 27.24** (2 lines) | **380.03 × 14.24** (1 line) |

**Drawn-size read-back.** Baseline snapshot before the first write (91 / 55 / 105 / 62 nodes, box +
`textBounds` ink + text + visibility + constraints + layoutChild); diffed by id in later calls after
the writes, after the wrappers and again after clone cleanup: **0 geometry diffs, 0 ink diffs, 0
text / visibility / type diffs** on all four frames. Changed pre-existing nodes: Delete old rides —
laptop **20** (constraints), phone **28** (27 constraints + 1 `layoutChild`), Heart-rate zones —
laptop **43** (39 constraints + 4 `layoutChild`: 2 `value-block` fill, `power-line` / `power-note`
fill + maxWidth 560), phone **36** (constraints); Heart-rate zones — laptop adds **2 transparent
boards** and **20 reparents** whose absolute boxes are unchanged (relative `px/py` change only on
those 20 nodes). Frame boxes/positions and `flex = null` unchanged; direct children 24 / 24 / 24 /
22. New wrappers: `zones-table` `264, 284` 1152 × 252 with 18 children; `power-cols` `264, 836`
1152 × 18 flex row `columnGap 32`, children at `0, 0` 560 × 18 and `592, 0` 560 × 18.

**Off-canvas clones — 1280 × 900 / 1024 × 900 (laptop), 320 × 844 / 480 × 844 (phone), created
after the writes at x 20000…23200, y 90000, measured in calls separate from creation and from the
write, then deleted** (`TMP-DOL-L-1280/1024`, `TMP-DOL-P-320/480`, `TMP-HRZ-L-1280/1024`,
`TMP-HRZ-P-320/480`):

| frame | nodes | visible box outside frame | ink outside frame | ink outside parent | ink pairs | wraps (changed) |
|---|---|---|---|---|---|---|
| Delete old rides — laptop @1280 | 91 | 0 | 0 | 0 | 3 | 0 |
| Delete old rides — laptop @1024 | 91 | 0 | 0 | 0 | 3 | 0 |
| Delete old rides — phone @320 | 55 | 0 | 0 | 0 | 5 | 1 (`notice-body` 1 → 2 lines) |
| Delete old rides — phone @480 | 55 | 0 | 0 | 0 | 5 | 0 (never-list 2 → 1) |
| Heart-rate zones — laptop @1280 | 107 | 0 | 0 | 0 | 0 | 0 |
| Heart-rate zones — laptop @1024 | 107 | 0 | 0 | 0 | 0 | 0 |
| Heart-rate zones — phone @320 | 62 | 0 | 0 | 0 | 0 | 3 (`zones-note` 1 → 2 lines; value wraps) |
| Heart-rate zones — phone @480 | 62 | 0 | 0 | 0 | 0 | 0 (est-note 2 → 1) |

Box-out-of-parent counts are unchanged from the drawn frame: Delete old rides — laptop 3 (button
labels 0.8 px below their 200/171-wide button boxes), phone 1 (button label 0.8 px), Heart-rate
zones — laptop 4 (`pref-row-wide` `label-block` / `value-block` 56 high in the 55-high `row`,
master-drawn as on L07), phone 0. The phone `notice-body` 2-line ink at 320 is 240.03 × 37.42 in
the 40-high box (inside). `zones-note` 2-line ink at 320 is 284.9 × 27.24 in its 32-high box
(inside); `est-note` 2 lines at 390/320 (354.29 / 273.67 wide, 27.24 high) in 32 high, 1 line at 480.

**Findings (left open, not created here).**

- **`Heart-rate zones — phone` `pref-row-phone` value wraps at 320:** `Z1–Z7 · FTP` ink 41.37 ×
  32.84 (2 lines) in the 54-wide `value` box at row-local x 206; ink right edge 278.62 = **2.62 px
  past** the 54 box (276), 20.96 px clear of chevron ink (299.66); 0 ink pairs. The other two
  values stay one line (`220 − age` 48.26, `185 bpm` 47.18 in 54). At 480 all three one line
  (`value` box 214). Same class as the L07 / Data & privacy phone value wraps.
- **`Delete old rides — laptop` modal-over-scrim ink pairs:** the centred `card` moves left as it
  re-centres (`517 → 437 → 309`), so `consequence-count` × `card/title` overlaps behind the scrim
  (35.86 × 15.44 = **553.68 px²** @1280; 121.46 × 15.44 = **1875.34 px²** @1024) in addition to the
  two drawn-size pairs (`consequence-rule` × `title` 266; `consequence-kept` × `line` 1344.54 →
  2483.74 / 2809.98). Both Delete old rides — phone clones keep the drawn 5 pairs unchanged at
  320 and 480; Heart-rate zones has 0 pairs at every width. All under the 0.6 scrim; not layout
  defects (same rule as DSN-10 Take over — confirm).
- **`Delete old rides — phone` hidden `countdown-track` keeps its slot:** `countdown-caption` and
  `countdown-track` are hidden (`visible = false`); the hidden flex child keeps the master's 326
  width while the dialog inner is 256 at 320, so its `fill` (written `leftright`, 326 × 2) ends at
  frame x 358 — **38 px past the 320 frame**. 0 painted pixels; hidden-not-removed, the recorded
  hidden-child trap.
- **`Heart-rate zones — phone` header/row alignment and box overlap:** drawn `col-3` (274) sits
  16 px left of the row `pct` column (frame 290); the hybrid `scale`/`right` preserves that 16 px
  offset at 320 and 480 (`col-3` box 204/364 vs `pct` 220/380), `col-2` stays on `range`
  (≤ 0.35 px drift from the frame/row scale difference). At 320 the scaled `range` box ends 229.98
  and the 84-wide `pct` box starts 220 → **9.98 px box overlap** (transparent text boxes only);
  the inks keep an **8.35 px gap** (range ink ends 229.32, pct ink starts 237.67) and 0 ink pairs.
- **`Delete old rides — laptop` `opt-cap-*` boxes keep a 344 px right inset:** the drawn 800-wide
  caption boxes end at 1096 (not at the 1416 column edge); `leftright` preserves the inset, giving
  640 / 384 wide boxes at 1280 / 1024. Max ink 308.85 fits 384 (slack 75.15); no wrap, no box
  outside frame.
- **`Heart-rate zones — laptop` table and power pair needed wrappers, not frame-origin scale:**
  `scale` directly on the 18 frame-level table cells would scale x from frame x 0 (`264 → 187.7`
  at 1024, under the 240 rail); `zones-table` (1152 wide at 264) makes the factor content-relative.
  `power-note` right-anchored at 856 would start at 440 at 1024 while `power-line` ink ends 447.96
  (collision); the flex pair splits 352 / 352 with a 32 gap instead.
- **Pre-existing overshoots, identical at drawn size:** `maxhr-value` phone ink 42.74 high in its
  40-high box (118.83 wide); header-phone `title` ink 32.06 in 30-high `title-block`; rail device
  texts ink 14.25 in 14-high boxes.
- **All four frames still carry pre-shell chrome** (`cmp / nav-rail` + `cmp / screen-header` on
  both laptop frames, not `cmp / laptop-shell`). `card` is the `cmp / dialog` instance inside
  `Delete old rides — laptop`, not a shell instance; the notice dialog on the phone is the
  `cmp / notice-dialog` instance as drawn.
- **Masters untouched.** `cmp / screen-header`, `cmp / nav-rail`, `cmp / section-label`,
  `cmp / button-primary`, `cmp / dialog`, `cmp / screen-header-phone`, `cmp / notice-dialog`,
  `cmp / chip-status`, `cmp / hr-zone-row`, `cmp / pref-row-wide`, `cmp / pref-row-phone` carry
  no edit; `bottom-rule` / `nav-edge` overrides are per-frame as on L06/L07/DSN-10.

**Traps this pass measured.**

- **Reparent into a new wrapper: take coordinates from the id-keyed baseline, not from the frame
  or the new parent's live `.x`.** `setParentXY(node, base.px − wrapperLocalX, base.py − …)` for
  the 18 table cells (`264, 284`) and 2 power texts (`264, 836`) read back at delta 0 (0 abs
  geometry/ink diffs on all 18 + 2); the wrapper's own `appendChild` → `setParentXY` → `resize` →
  `fills = []` / `strokes = []` / `clipContent = false` order created no white patch.
- **`penpot.createBoard()` starts white-filled; clearing `fills`/`strokes` is mandatory**, and the
  18 cells must keep `clipContent = false` on the transparent wrapper (they span rows at y 0–252).
- **The `pref-row-wide` divider in this frame is a flex child (`flow fill/fix`), unlike L07's
  absolute divider** — both take `leftright`/`top` and follow the 736/436/692 widths; the absolute
  `value` needs `leftright` itself, its `layoutChild.horizontalSizing = 'fill'` on `value-block`
  does not cascade into it.
- **`notice-dialog/notice-body` carried a local `fix/fix` override** in this phone instance (the
  notice dialog frames had `fill/fill`); without the `horizontalSizing = 'fill'` write the 326 box
  stays 326 inside the 256 dialog at 320. Vertical `fix` keeps the 40-high box and the 2-line
  37.42 ink fits.
- **Pure `scale` on the phone `hr-zone-row` `pct` wraps the bpm text at 320** (box 84 → 67.58,
  ink 72.79) — `right` keeps 84 wide and right-aligned flush to the row edge; `range` + `name`
  scale, `col-2` `scale` matches `range`, `col-3` `right` keeps the drawn 16 px offset.
- **Cloned-frame path diff is not usable after reparenting** — reparented nodes change path; diff by
  shape id for the 20 moved cells and compare `px/py` separately (rel changed only on the 20).

**Cleanup.** Clones `TMP-DOL-L-1280`, `TMP-DOL-L-1024`, `TMP-DOL-P-320`, `TMP-DOL-P-480`,
`TMP-HRZ-L-1280`, `TMP-HRZ-L-1024`, `TMP-HRZ-P-320`, `TMP-HRZ-P-480` removed; page back to **170
roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a
later call: 91 / 55 / 107 / 62 nodes, 0 geometry / 0 ink diffs, all four frames `flex = null`,
direct children 24 / 24 / 24 / 22; no export files written to `docs/penpot/exports`.

### DSN-08 · Permissions — phone · Retention (laptop + phone) — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_ea7ed1a2`. File `V01.1`, page `Page 1`; roots `DSN-08 · Permissions — phone` (`0, 33716`,
390 × 844, 51 nodes, 11 direct, 8 instance roots), `DSN-08 · Retention — laptop` (`438, 31560`,
1440 × 900, 76 nodes, 22 direct, 4 instance roots), `DSN-08 · Retention — phone` (`0, 34584`,
390 × 844, 37 nodes, 22 direct, 2 instance roots); all three were read `frame.flex = null` with every
direct child `left`/`top` (none already responsive, none skipped). Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no
master edited; **0 new boards, 0 reparents, 0 `layoutChild` writes**.

**Mechanism — Permissions — phone (16 constraint writes on 16 nodes).** All 11 direct children take
`leftright`/`top`: `cmp / screen-header-phone`, `sec-granted`, 5 × `cmp / perm-row`, `sec-attn`,
2 × `cmp / pref-row-phone`, `attn-note`. Nested: the `state` text in each of the 5 `perm-row`
instances takes `right`/`top` (box 250 → **180 → 340** row-local, 108 wide, ink flush to
`frame − 16`). Already responsive in the instances and left as drawn: header-phone `title-block`
`fill/fix` + `title` `leftright`/`top`, pref-row-phone `value` `leftright`/`top` (box 124 → **54 →
214**), `chevron` `right`/`top` (22 at `row − 22`). `check-box`, `check-glyph`, `label` (200),
`purpose` (220) stay `left`/`top`.

`Permissions — phone` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` box w | 246 | **176** | **336** |
| `sec-granted` / `sec-attn` | `16, y` 358 × 16 | **288 × 16** | **448 × 16** |
| 5 × `cmp / perm-row` | `16, y` 358 × 64 | **288 × 64** | **448 × 64** |
| row `state` box (w 108) | x 250 row-local | **180** | **340** |
| row `state` ink right end | 374 = frame − 16 | **304 = frame − 16** | **464 = frame − 16** |
| row `label` / `purpose` box (fixed) | 200 / 220 | unchanged | unchanged |
| row `purpose` ink max end → `state` ink start | 248.26 → 332.26 | **248.26 → 262.26** (gap 14.0) | — |
| 2 × `cmp / pref-row-phone` | `16, y` 358 × 48 | **288 × 48** | **448 × 48** |
| pref-row `label` (fixed) / `value` box | 206 / 124 | **206 / 54** | **206 / 214** |
| pref-row `value` ink (row 1 / row 2) | 40.22 / 74.03 × 16.84 | **40.22 / 45.04 × 32.84** (row 2 = 2 lines) | 40.22 / 74.03 × 16.84 |
| pref-row 2 `value` ink right end (box 276) | 345.97 (box 346) | **278.62** (+2.62 past box) | **436** (box 436) |
| pref-row 2 `value` ink → `chevron` ink | 369.66 | **299.66** (gap 21.04) | 459.66 |
| `attn-note` box / ink | 358 × 48 / 352.37 × 27.24 (2 lines) | **288 × 48 / 280.27 × 27.24** (2 lines) | **448 × 48 / 418.54 × 27.24** (2 lines) |

**Mechanism — Retention — laptop (18 constraint writes on 18 nodes).** Frame stays layout-less:
header + `bottom-rule` `leftright`/`top`; `cmp / nav-rail` + `nav-edge` `left`/`topbottom`;
`opt-cap-0..2`, `div-0..2`, `never-list`, `never-note` `leftright`/`top`; `consequence` `leftright`/
`top` (+ its 4 children `consequence-head/-count/-rule/-kept` `leftright`/`top`);
`cmp / button-primary` **`right`/`top`** (`1216 → 1056 → 800`, ends at `frame − 24`). Fixed
`left`/`top` and unchanged: `cmp / section-label` (464 box, ink 84.4), `radio-0..2` + `radio-dot`,
`opt-label-0..2` (700 box ends 996 < 1024), `schedule` (700 box ends 964), `never-label` (600 box
ends 864).

`Retention — laptop` (1440 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `opt-cap-0..2` box w (ink max 308.85) | 800 at x 296 (ends 1096, inset 344) | **640** (inset 344) | **384** (inset 344) |
| `div-0..2` | 264, y 1152 × 1 | **992 × 1** | **736 × 1** |
| `consequence` | 264, 320 1152 × 128 | **992 × 128** | **736 × 128** |
| its head/count / rule/kept box w | 1000 / 1100 | **840 / 940** | **584 / 684** |
| `cmp / button-primary` | `1216, 812` 200 × 40 | **`1056`** | **`800`** |
| `never-list` / `never-note` box w (ink 485.44 / 413.46) | 1100 | **940** | **684** |

**Mechanism — Retention — phone (24 constraint writes on 24 nodes).** 18 direct children take
`leftright`/`top`: `cmp / screen-header-phone`, `sec-keep`, `opt-label-0..2`, `opt-cap-0..2`,
`div-0..2`, `consequence`, `schedule`, `cmp / button-primary`, `rule-never`, `never-label`,
`never-list`, `never-note`. Nested: the 4 `consequence` children and `cmp / button-primary/bg` +
`label` take `leftright`/`top` (6). `radio-0..2` + `radio-dot` stay drawn `left`/`top`.

`Retention — phone` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` w | 246 | **176** | **336** |
| `sec-keep` | `16, 84` 358 × 16 | **288 × 16** | **448 × 16** |
| `opt-label-*` / `opt-cap-*` box w | 320 at x 44 | **250** | **410** |
| `opt-label` ink max / `opt-cap` ink max | 105.59 / 165.75 | fits 250 | fits 410 |
| `div-0..2` / `rule-never` | `16, y` 358 × 1 | **288 × 1** | **448 × 1** |
| `consequence` | `16, 308` 358 × 104 | **288 × 104** | **448 × 104** |
| its 4 children box w (ink max 235.4) | 326 | **256** | **416** |
| `schedule` box / ink | 358 × 32 / 267.36 × 14.24 (1 line) | **288 × 32** / 267.36 (1 line) | **448 × 32** |
| `cmp / button-primary` + `bg` / `label` w | `16, 468` 358 × 48 | **288 × 48** | **448 × 48** |
| `never-label` | `16, 564` 358 × 16 | **288 × 16** | **448 × 16** |
| `never-list` box / ink | 358 × 40 / 338.63 × 32.84 (2 lines) | **288 × 40** / **287.36 × 32.84** (2 lines) | **448 × 40** / **437.28 × 16.84** (1 line) |
| `never-note` box / ink | 358 × 32 / 229.17 × 14.24 (1 line) | **288 × 32** | **448 × 32** |

**Drawn-size read-back.** Baseline snapshot before the first write (51 / 76 / 37 nodes, box +
`textBounds` ink + text + visibility + constraints); diffed by id in later calls after the writes and
again after clone cleanup: **0 geometry diffs, 0 ink diffs, 0 text / visibility / type diffs** on all
three frames; changed pre-existing nodes: Permissions — phone **16** (11 direct + 5 nested `state`),
Retention — laptop **18** (constraints incl. 2 header/rail nested), Retention — phone **24** (18
direct + 4 `consequence` children + `bg`/`label`). Frame boxes/positions and `flex = null` unchanged;
direct children 11 / 22 / 22; direct-child constraint histograms Permissions — phone 11 `leftright/top`;
Retention — laptop 10 `leftright/top` / 1 `left/topbottom` / 10 `left/top` / 1 `right/top`;
Retention — phone 18 `leftright/top` / 4 `left/top`. Node counts 51 / 76 / 37 before and after (no
boards added or reparented).

**Off-canvas clones — 320 × 844 / 480 × 844 (phone), 1280 × 900 / 1024 × 900 (laptop), created
after the writes at x 20000…26000, y 90000, measured in calls separate from creation and from the
write, then deleted** (`TMP-PRM-P-320/480`, `TMP-RET-L-1280/1024`, `TMP-RET-P-320/480`):

| frame | nodes | visible box outside frame | ink outside frame | ink outside parent | ink pairs | wraps (changed) |
|---|---|---|---|---|---|---|
| Permissions — phone @320 | 51 | 0 | 0 | 1 | 0 | 1 (`pref-row-phone` value 1 → 2 lines) |
| Permissions — phone @480 | 51 | 0 | 0 | 1 | 0 | 0 (`attn-note` 2 lines at both; ink width 352.37 → 418.54) |
| Retention — laptop @1280 | 76 | 0 | 0 | 0 | 0 | 0 |
| Retention — laptop @1024 | 76 | 0 | 0 | 0 | 0 | 0 |
| Retention — phone @320 | 37 | 0 | 0 | 1 | 0 | 0 (`never-list` stays 2 lines; ink 338.63 → 287.36) |
| Retention — phone @480 | 37 | 0 | 0 | 1 | 0 | 1 (`never-list` 2 → 1 line; ink 437.28 × 16.84) |

Box-out-of-parent counts are unchanged from the drawn frame: 1 on both phone frames (`title` ink
32.06 high in the 30-high `title-block`, master-drawn header-phone) and 0 on the laptop frame. The
phone `.state` ink at 320 sits 14.0 px clear of the `purpose` ink (262.26 vs 248.26) with 0 ink
pairs; at 480 the gap widens. No visible box lands outside any frame at any measured width.

**Findings (left open, not created here).**

- **`Permissions — phone` `pref-row-phone` value wraps at 320:** `3 of 5 granted` ink 74.03 × 16.84 →
  **45.04 × 32.84** (2 lines) in the 54-wide value box, ink right edge 278.62 = **2.62 px past** the
  54 box (276), **21.04 px clear** of the chevron ink (299.66); 0 ink pairs. Row 1 (`Battery`,
  40.22 × 16.84) stays one line. Same class as the L07 / Data & privacy / Heart-rate zones phone
  value wraps.
- **`Permissions — phone` `perm-row` `purpose` and `state` boxes overlap at 320:** `purpose` box
  48..268, `state` box 196..304 (72 px transparent-text box overlap); inks keep a 14.0 px gap and
  0 ink pairs (`state` ink right-aligned flush to frame − 16).
- **`Retention — phone` `never-list` sits 0.64 px under its box at 320:** ink 287.36 × 32.84 in the
  288-wide box (2 lines, 0 ink outside frame, 0 pairs); at 480 it unwraps to 437.28 × 16.84 (1 line).
- **`Retention — laptop` `opt-cap-*` boxes keep a 344 px right inset:** drawn 800 at x 296 ends 1096;
  `leftright` gives 640 / 384 at 1280 / 1024 with inset 344; max ink 308.85 fits 384 (slack 75.15).
- **Pre-existing overshoots, identical at drawn size:** header-phone `title` ink 32.06 in its 30-high
  `title-block` on both phone frames (`title` box 176 wide at 320; ink 125.18 / 101.47 fits).
- **Pre-shell chrome unchanged:** `Retention — laptop` carries `cmp / nav-rail` + `cmp / screen-header`
  (not `cmp / laptop-shell`); both phone frames carry `cmp / screen-header-phone`; no `bottom-bar`.
- **Masters untouched.** `cmp / screen-header`, `cmp / nav-rail`, `cmp / section-label`,
  `cmp / button-primary`, `cmp / screen-header-phone`, `cmp / perm-row`, `cmp / pref-row-phone` carry
  no edit; all `state` / `bg` / `label` / `bottom-rule` / `nav-edge` constraint writes are per-instance
  copies (verified on clones, not only on the source).

**Traps this pass measured.**

- **Constraint writes on instance-internal children stick per copy without touching the master:**
  `perm-row/state` → `right`/`top` on 5 instances and `button-primary/bg` + `label` → `leftright`/`top`
  on the phone/retention copies (plus `screen-header/bottom-rule`, `nav-rail/nav-edge`) all read back
  in a later call and behave on clones; masters stay editable for other frames.
- **`perm-row` `state` is `align: right`**, so a `right` anchor keeps the 108-wide box 108 wide and
  the ink flush at `frame − 16` at both 320 and 480; leaving it `left` pushes the box to x 250 in a
  288-wide row (ink ends 358, 38 px past the frame).
- **`pref-row-phone` nested `value`/`chevron` already carry `leftright`/`right`** on the instances
  (drawn), so only the row itself needs `leftright`; the 320 value box is 54 wide and the long value
  wraps (finding above), while the `chevron` box keeps its 22 width at `row − 22`.
- **`attn-note` changes line breaks without changing line count** (ink width 352.37 / 280.27 /
  418.54 at 390 / 320 / 480, height 27.24 = 2 lines, 48-high box); a `wrap` counter that only checks
  ink height would call 480 unchanged while the break moved.
- **Retention laptop reuses the Delete old rides rules verbatim** (`opt-cap-*` and `never-*`
  `leftright` with the drawn 344 px right inset on caps; `button-primary` `right` → `1056` / `800`;
  `consequence` + 4 children `leftright`); the phone reuses the DSN-08 phone rules minus the dialog
  (`never-list` at 320 lands 0.64 px inside its box, no shrink rule needed).
- **Cloned-frame node counts exclude the frame itself** if the walker starts at `f.children`; add 1
  when comparing against the baseline snapshot that includes the frame (50/75/36 → 51/76/37 here).

**Cleanup.** Clones `TMP-PRM-P-320`, `TMP-PRM-P-480`, `TMP-RET-L-1280`, `TMP-RET-L-1024`,
`TMP-RET-P-320`, `TMP-RET-P-480` removed; page back to **170 roots**, **0 `TMP-`**, **625
interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 51 / 76 / 37 nodes,
0 geometry / 0 ink / 0 text-visibility diffs, all three `flex = null`, direct children 11 / 22 / 22;
no export files written to `docs/penpot/exports`.

### DSN-01 · Add device (laptop) · Device fault (laptop) · Devices — roles and states (laptop) · Pair — failed (phone) — frame-level constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_c7c15944`. File `V01.1`, page `Page 1`; roots `DSN-01 · Add device — laptop` (`438, 33504`,
1440 × 900, 156 nodes incl. frame, 5 direct, **9 instance roots** — `cmp / screen-header`, 4 ×
`cmp / device-table-row-wide`, 4 × `cmp / device-row` inside the hand-built dialog), `DSN-01 ·
Device fault — laptop` (`438, 34452`, 1440 × 900, 225 nodes, 22 direct, **3 instance roots**:
header, `cmp / nav-rail`, `cmp / detail-panel`), `DSN-01 · Devices — roles and states` (`438,
35400`, 1440 × 900, 220 nodes, 7 direct, **12 instance roots**: header, nav-rail, detail-panel + 9 ×
`cmp / device-table-row` copies renamed `row-power … row-fallback-power`), `DSN-01 · Pair — failed`
(`0, 36448`, 390 × 844, 33 nodes, 7 direct, **2 instance roots**: `cmp / screen-header-phone`,
`cmp / bottom-bar-2` named `bottom-bar`); all four `frame.flex = null`. Page **170 roots**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export;
no master edited.

**Mechanism — Add device — laptop (23 constraint property writes on 22 nodes + 14 `layoutChild`
writes on 14 nodes).** Frame stays layout-less. Direct (5): `cmp / screen-header` `leftright`/`top`
(+ `bottom-rule` `leftright`/`top`); hand-built `nav` `left`/`topbottom` (+ `nav-edge`
`left`/`topbottom`; the 9 bottom-cluster children `nav-footer-div`, `athlete`, `rail-caption`,
`rail-dot-1…3`, `rail-device-1…3` `left`/`bottom`, top items stay `left`/`top`); `table-backdrop`
`leftright`/`top`; `scrim` `leftright`/`topbottom`; `dialog-add-device` (hand-built 560 × 644, not a
shell instance) **`center`/`top`** (`440 → 360 → 232`, the rule `(W − 560) / 2`, drawn y 120 kept).
Nested: `row-head` (`leftright`/`top`) converted from a layout-less board into a **flex row**
(padding 0, gaps 0, `alignItems start`, order `h0…h4, div` restored) — `h0` `fill` + `maxWidth
260`, `h1` `fill` + `maxWidth 300`, `h2` `fill`, `h3` `fix` 220, `h4` `fix` 72, hidden `div`
`layoutChild.absolute` + `leftright`/`top` at `0, 39`; the 4 `cmp / device-table-row-wide` copies
`leftright`/`top` and, as on L08, `category` `fill` + `maxWidth 260`, `device` `fill` + `maxWidth
300` (`connection` already `fill`, `signal-cell` 220 / `priority` 72 fixed, hidden `conn-dot`
absolute). `cmp / device-row` tiles and the dialog body need no child write (560 stays its drawn
width).

`Add device — laptop` (1440 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `nav` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `table-backdrop` | `264, 104` 1152 × 248 | **992 × 248** | **736 × 248** |
| `row-head` + `div` | 1152 × 40 + 1152 × 1 | **992 × 40 + 992 × 1** | **736 × 40 + 736 × 1** |
| header cells w (`h0` / `h1` / `h2` / `h3` / `h4`) | 260 / 300 / 300 / 220 / 72 | **233.33 × 3** / 220 / 72 | **148 × 3** / 220 / 72 |
| 4 × `cmp / device-table-row-wide` (y 40 / 92 / 144 / 196) | 1152 × 52 | **992 × 52** | **736 × 52** |
| row cells x (category / device / connection / signal / priority) | 0 / 260 / 560 / 860 / 1080 | **0 / 233.33 / 466.67 / 700 / 920** | **0 / 148 / 296 / 444 / 664** |
| row cell ink max per column | 80.01 / 115.42 / 28.90 / 29.32 / 7.69 | fits 233.33 | fits **148** (slack ≥ 16.6) |
| `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `dialog-add-device` | `440, 120` 560 × 644 | **`360`**, 120 | **`232`**, 120 |
| dialog `note` ink (512 box) | 278.16 × 14.25 | unchanged | unchanged |
| dialog `btn-cancel` / `btn-pair` x | 464 / 776 | **384 / 696** | **256 / 568** |

**Mechanism — Device fault — laptop (133 constraint property writes on 132 nodes).** Direct (22):
`cmp / screen-header` + `bottom-rule` `leftright`/`top`; `readiness-strip` `leftright`/`top` with
its right block `right`/`top` — `divider`, `right-1`, `right-2`, `badge-ready` (`caption`,
`decision`, `fallback` stay `left`/`top`); `state-legend` `leftright`/`top` (items stay `left`);
`table` `leftright`/`top`; `btn-add-device` `right`/`top` (inset 80, as on L08: `1200 → 1040 →
784`, 16 px before the header `menu-slot`); `cmp / nav-rail` + `nav-edge` `left`/`topbottom`;
`cmp / detail-panel` `right`/`topbottom` (`1096 → 936 → 680`, 320 kept, ends `frame − 24`);
the 15 frame-level characteristic texts `cc-caption`, `cc-name-0…3`, `cc-val-0…3`, `cc-rule`,
`cc-erg-caption`, `cc-erg-state`, `cc-erg-body`, `cc-rec-caption`, `cc-rec-state` `right`/`top`
(right inset 48 for the 272-wide block, 130 for the 190-wide names — they keep the panel's 24 px
inner inset). Nested (table, 105 nodes): the 5 `table-header-*` `scale`/`top`; `div-header`
`leftright`/`top`; all 9 rows `row-power … row-fallback-power` `leftright`/`top`; in each row
`category`, `device`, `device-sub`, `connection`, `connection-sub`, `signal-dot`, `signal`,
`signal-sub`, `priority`, `priority-sub` `scale`/`top` and `div` `leftright`/`top`.

**Mechanism — Devices — roles and states (119 constraint property writes on 118 nodes).** Direct
(7): `cmp / screen-header` + `bottom-rule` `leftright`/`top`; `readiness-strip` `leftright`/`top`
with `divider`, `right-1`, `right-2`, `badge-ready` `right`/`top`; `state-legend` `leftright`/`top`;
`table` `leftright`/`top`; `btn-add-device` `right`/`top`; `cmp / nav-rail` + `nav-edge`
`left`/`topbottom`; `cmp / detail-panel` `right`/`topbottom`. Nested (table, 111 nodes): the 5
`table-header-*` `scale`/`top`, `div-header` `leftright`/`top`, the 9 row copies `leftright`/`top`,
and in every copy the 10 cells `scale`/`top` (`connection` / `connection-sub` had been `leftright`
and `signal-dot` / `signal` / `signal-sub` / `priority` / `priority-sub` `right` — overwritten to
`scale`), `div` already `leftright`/`top`. The rows are copies of `cmp / device-table-row` (a
layout-less 808 × 56 master, 11 children); the child writes stick per copy (read back on the
clones) without touching the master.

`Device fault — laptop` and `Devices — roles and states` (1440 drawn / 1280 / 1024) — the two
frames share the shell, strip, legend, table and panel numbers (DFT rows are hand-built, DRS rows
are the 9 copies):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `subtitle` ink (16.84 high, 1 line) | 292.77 | unchanged | unchanged (ends 616.77) |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `btn-add-device` | `1200, 12` 160 × 40 | **`1040`**, 12 | **`784`**, 12 |
| `readiness-strip` | `264, 88` 808 × 88 | **648 × 88** | **392 × 88** |
| strip `divider` x / `right-1`, `right-2` x / `badge-ready` x | 736 / 760 / 952 | **576 / 600 / 792** | **320 / 344 / 536** |
| strip `decision` box / ink | 432 / 373.46 × 24.05 | 432 (ends 720) | 432 (ends 720) |
| `state-legend` | `264, 752` 808 × 40 | **648 × 40** | **392 × 40** |
| `table` | `264, 192` 808 × 544 | **648 × 544** | **392 × 544** |
| header columns w (5) | 180 / 280 / 140 / 128 / 80 | **144.36 / 224.55 / 112.28 / 102.65 / 64.16** | **87.33 / 135.84 / 67.92 / 62.10 / 38.81** |
| header columns x (5) | 264 / 444 / 724 / 864 / 992 | **264 / 408.36 / 632.91 / 745.19 / 847.84** | **264 / 351.33 / 487.17 / 555.09 / 617.19** |
| 9 rows (y 232 … 680, pitch 56) | 808 × 56 | **648 × 56** | **392 × 56** |
| `signal-dot` | 6 × 6 | **4.81 × 6** | **2.91 × 6** |
| `cmp / detail-panel` / `panel-edge` | `1096, 88` 320 × 812 / 1 × 812 | **`936`**, 88 | **`680`**, 88 |
| `panel-footer` | `1120, 836` 272 × 40 | **`960`**, 836 | **`704`**, 836 |
| `cc-caption`, `cc-name-0…3` x / w (DFT only) | 1120 / 190 | **960 / 190** | **704 / 190** |
| `cc-val-0…3` x / w (DFT only) | 1300 / 92 | **1140 / 92** | **884 / 92** |
| `cc-val` ink right end / `cc-rule` span | 1392 / 1120…1392 | **1232 / 960…1232** | **976 / 704…976** |

**Mechanism — Pair — failed (phone) (17 constraint property writes on 15 nodes).** Direct (7): the
six column children `cmp / screen-header-phone`, `label-pairing`, `failed-card`,
`label-options`, `option-power-only`, `note` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`
(flush bottom as drawn — 756…844). Nested: `failed-card` → `badge-failed` `right`/`top` (inset
16), `headline`, `reason`, `div`, `kept` `leftright`/`top`, `status-dot` / `name` / `meta` stay
`left`/`top`; `option-power-only` → `title` `leftright`/`top`, `chevron` `right`/`top` (inset 16);
`bottom-bar` → `bar` `leftright`/`topbottom` (its constraint read `null`/`top` before; `bar-edge`
and both slot labels already `leftright`/`top`). `bottom-bar` is the `cmp / bottom-bar-2` copy
(flex row, `justifyContent end`, padding 16): `slot-secondary` `fill` + `maxWidth 132`,
`slot-primary` `fix` 200 with `leftMargin 26` — the secondary absorbs the deficit (62 @ 320),
capped at 132 above 390.

`Pair — failed` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| 6 column children | `16, y` 358 | **288** | **448** |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` w / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `title` ink | 111.89 × 32.06 (30-high block) | unchanged | unchanged |
| `failed-card` | `16, 104` 358 × 208 | **288 × 208** | **448 × 208** |
| `badge-failed` frame x | 278 (80 × 20) | **208** | **368** |
| `headline` / `reason` / `kept` box w | 326 | **256** | **416** |
| `reason` ink | 323.88 × 35.83 (2 lines) | **249.02 × 54.84** (3 lines) | **411.65 × 35.84** (2 lines) |
| `kept` ink (1 line) | 255.13 × 15.54 | 255.13 × 15.55 (0.87 slack) | 255.13 |
| `option-power-only` | `16, 352` 358 × 96 | **288 × 96** | **448 × 96** |
| option `title` box w / `chevron` x | 300 / 330 | **230 / 260** | **390 / 420** |
| `note` ink | 339.06 × 16.84 (1 line) | **268.68 × 34.84** (2 lines) | 339.06 × 16.84 |
| `bottom-bar` / `bar` / `bar-edge` | `0, 756` 390 × 88 | **320 × 88** | **480 × 88** |
| `slot-secondary` x, w | 16, 132 | **16, 62** | **106, 132** |
| `slot-primary` x, w | 174, 200 | **104, 200** | **264, 200** |
| slot label box w (secondary / primary) | 132 / 200 | **62 / 200** | **132 / 200** |

**Drawn-size read-back.** Baseline snapshot before the first write (156 / 225 / 220 / 33 nodes,
box + `textBounds` ink + text + visibility + constraints + `layoutChild`); diffed by id in later
calls after the writes and again after clone cleanup: **0 geometry diffs, 0 ink diffs, 0 text /
visibility / type diffs** on all four frames. Changed pre-existing nodes: Add device — laptop **22**
(23 constraint properties) + **14 `layoutChild`** nodes (6 `row-head` children + 4 rows ×
`category` / `device`), Device fault **132** (133 properties), Devices — roles and states **118**
(119), Pair — failed **15** (17). Frame boxes/positions and `flex = null` unchanged; direct
children 5 / 22 / 7 / 7; direct-child constraint histograms: Add device 2 `leftright/top` / 1
`left/topbottom` / 1 `leftright/topbottom` / 1 `center/top`; Device fault 4 `leftright/top` / 16
`right/top` / 1 `left/topbottom` / 1 `right/topbottom`; Devices 4 `leftright/top` / 1 `right/top` /
1 `left/topbottom` / 1 `right/topbottom`; Pair — failed 6 `leftright/top` / 1 `leftright/bottom`.
Node counts 156 / 225 / 220 / 33 before and after (no board added, removed or reparented).

**Off-canvas clones — `1280 × 900` / `1024 × 900` (laptop), `320 × 844` / `480 × 844` (phone),
created after the writes at x 20000…30800, y 90000, measured in calls separate from creation and
from the write, then deleted** (`TMP-ADD-1280/1024`, `TMP-DFT-1280/1024`, `TMP-DRS-1280/1024`,
`TMP-PRF-320/480`):

| frame | nodes | visible box outside frame | ink outside frame | ink outside parent | ink pairs | wraps (changed) |
|---|---|---|---|---|---|---|
| Add device — laptop @1280 | 156 | 0 | 0 | 0 | 3 | 0 |
| Add device — laptop @1024 | 156 | 0 | 0 | 0 | 7 | 0 |
| Device fault — laptop @1280 | 225 | 0 | 0 | 0 | 3 | 1 |
| Device fault — laptop @1024 | 225 | 0 | 0 | 3 | 6 | 16 |
| Devices — roles and states @1280 | 220 | 0 | 0 | 0 | 3 | 2 |
| Devices — roles and states @1024 | 220 | 0 | 0 | 3 | 10 | 22 |
| Pair — failed @320 | 33 | 0 | 0 | 1 | 0 | 2 |
| Pair — failed @480 | 33 | 0 | 0 | 1 | 0 | 0 (reason 2 lines, ink width 411.65; note 1 line) |

Box-out-of-parent (visible) counts: drawn control 0 / 3 / 3 / 0 (Add device / Device fault /
Devices / Pair — failed; hidden out-of-parent 2 / 0 / 0 / 1); clones: Add device 0 at both widths,
Device fault **3 → 8**, Devices **3 → 7**, Pair — failed 0 at both (the 1 ink-out-of-parent on PRF
is the pre-existing header-phone `title` 32.06 in its 30-high `title-block`). Followed nodes
(relative box changed at the clone): Add device 44 of 155 at both widths, Device fault 134 of 224,
Devices 129 of 219, Pair — failed 23 of 32 @320 / 22 of 32 @480. No visible box and no text ink
leaves any frame at any measured width.

**Findings (left open, not created here).**

- **Both laptop tables scale proportionally and the sub-text wraps below 1440.** The hand-built
  `table` (DFT) and the layout-less `cmp / device-table-row` copies (DRS) take horizontal `scale`
  on every column (× 0.802 at 1280, × 0.485 at 1024) because the 5 columns 180 / 280 / 140 / 128 /
  80 partition the 808 exactly. Wraps (ink height changed): Device fault **1** @1280 (`priority-sub`
  `fallback: Kickr` 64.54 × 14.25 → **41.21 × 28.25** in the 64.16 box — 0.38 px over its drawn
  ink), **16** @1024; Devices **2** @1280 (the same + `signal-sub` `power + cadence only` 99.50 →
  **79.59 × 27.24** in 93.03), **22** @1024. At 1024 the headers `CONNECTION` and `PRIORITY` wrap
  to 2 lines (ink 66.25 / 35.29 × 28.25, inside their 40-high boxes). Sub-cells: DFT's hand-built
  texts grow their boxes — `priority-sub` in `row-trainer2` box 38.81 × **42** (3 lines, 14 px
  past the 56-high row); DRS's copy texts keep the master's 14-high box and centre the ink —
  `signal-sub` in `row-trainer2` ink 40.55 × 40.24 at y 539.28 → 11.52 px past the row bottom.
  2-line sub inks stay inside the 56-high row (ends 568.25 / 567.52) and no wrapped cell touches
  the next row's ink (0 cross-row ink pairs). The 16 / 22 wrapped cells per frame are the price of
  the 392 column; the one-line floor at 1440 is category 84.39, device 131.92, connection-sub
  101.89, signal-sub 99.50, priority-sub 64.54 (+ headers 58.65 / 40.38 / 74.57 / 41.19 / 52.75) —
  key-above-value stacking (R3.1, row 56 → 96) or dropping the signal column below 900 is a
  composition decision, not a constraint.
- **The 6 × 6 status dot squashes with its column.** `signal-dot` → **4.81 × 6** @1280, **2.91 ×
  6** @1024 on both laptop tables. DRS's rows are `cmp / device-table-row` copies and refuse a
  wrapper (`appendChild` → `Cannot change the structure of a component copy`), and the master is
  layout-less; a round dot needs the master rebuilt with a dot slot (component card). The
  hand-built Device fault rows deliberately keep `scale` too, so the two sibling tables do not
  disagree.
- **`readiness-strip` left and right blocks collide below 1440 (DFT and DRS).** Drawn: `decision`
  ink 373.46 (frame x 288 → 661.46) and `fallback` 357.70 on the left, right block `divider` 736 /
  `right-1`, `right-2` 760 / `badge-ready` 952; the content needs ≈ 742 in the drawn 808, and the
  strip is **648** at 1280 and **392** at 1024. With the right block `right`-anchored it moves
  160 / 416 px left: @1280 ink pairs `decision × right-1` (61.1 × 8.0 = 490 px²), `decision ×
  right-2` (61.1 × 8.3 = 505), `fallback × right-2` (45.3 × 3.0 = 137); @1024 five pairs (`caption
  × right-1` 208, `decision × right-1` 1219, `decision × right-2` 1114, `decision × badge label`
  511, `fallback × right-2` 407) plus the table pair `priority-sub × priority` (12.0 × 6.1 = 74 px²,
  from the 3-line `priority-sub` in `row-trainer2`); `decision` ink ends 5.46 px past the 392 strip
  (661.46 vs 656) and the `decision` / `fallback` boxes 64 px outside it (288 + 432 = 720). Shrinking the left text boxes would wrap
  the 22-high `decision` box instead of reflowing the strip; below 1440 the strip needs a taller
  two-line composition (a composition decision, not a constraint).
- **`state-legend` overhangs its 392 strip at 1024.** Legend items keep their drawn x (span 0…560
  strip-local, 648 strip still holds them at 1280); at 1024 `st-lost` (frame 592…732) and
  `st-readonly-badge` (748…824) hang 76 / 168 px past the 392 strip (ends 656) and `st-lost` ink
  41.69 px too. The overhang sits in the detail panel's spacer band (y 752…792, no panel ink there
  → 0 ink pairs; painted behind the panel).
- **`dialog-add-device` (Add device — laptop) covers the table at both widths** (table 992 / 736;
  dialog 360…920 / 232…792). Text ink pairs at drawn size: 5 (`device` cell behind the dialog ×
  `title`, `caption-nearby`, `lbl-t`, `lbl-r`, `meta`); at 1280 **3** (`device × caption-nearby /
  lbl-r / meta`), at 1024 **7** (`category × title / caption-nearby / lbl-t / meta`, `signal-word
  × scan-note`, `device × lbl-r / meta`) — the modal-over-table class, all under the 0.6 scrim and
  the opaque dialog.
- **`cc-*` texts stay `top`-anchored (DFT).** The 15 characteristic texts follow the panel
  horizontally (`right`, insets 48 / 130) but keep their drawn y (494…744); on a taller frame the
  panel's flex column moves `panel-footer` down and leaves that block at its drawn y. Height was
  not measured on this card (widths only).
- **Pre-existing overshoots, identical at drawn size:** header-phone `title` ink 32.06 in its
  30-high `title-block` (PRF, ink-out-of-parent 1 at all widths); hidden `subtitle` 176 / 336 in
  the phone `title-block` (hidden out-of-parent 1); hidden `rule` 512 wide in two `device-row`
  tiles (Add device, hidden out-of-parent 2); `badge-ready` `label` box 104 in the 96 badge
  (DFT/DRS); `btn-change-role` / `btn-forget` labels 0.8 px below their 40-high buttons; rail
  device texts 14.25 high in 14-high boxes.
- **Pre-shell chrome unchanged:** Add device carries the hand-built `nav` + `cmp / screen-header`;
  Device fault and Devices carry `cmp / nav-rail` + `cmp / screen-header` (not
  `cmp / laptop-shell`); Pair — failed carries `cmp / screen-header-phone` + `cmp / bottom-bar-2`.
  No `bottom-bar` on the three laptop frames.
- **Masters untouched.** `cmp / screen-header`, `cmp / nav-rail`, `cmp / detail-panel`,
  `cmp / device-table-row-wide`, `cmp / device-row`, `cmp / device-table-row`,
  `cmp / screen-header-phone`, `cmp / bottom-bar-2` carry no edit; `bottom-rule` / `nav-edge` /
  row-cell / `bar` constraints are per-copy overrides (read back on the clones).

**Traps this pass measured.**

- **`cmp / device-table-row` copies take per-copy constraint writes but refuse structure.** The
  10 cell writes per copy stuck and behaved on the clones (scale/top + `div` `leftright`); a
  wrapper around `signal-dot` is impossible on them (`Value not valid: Cannot change the structure
  of a component copy`, `:appendChild`). The throwing batch had already written the earlier rows
  (row-power) — re-read the table before resuming instead of re-running blindly.
- **A throw after `penpot.createBoard()` leaves a root-level board.** The same failed pass left a
  100 × 100 `Board` at the page root (roots read 171); it was deleted before cloning, and the
  cleanup check counted 170 again.
- **`row-head` flex conversion on a layout-less board reproduces the drawn boxes exactly.**
  `addFlexLayout()` reversed the child order; restored with `insertChild(i, …)`; the absolute
  `div` needed `layoutChild.absolute = true` + `setParentXY(0, 39)` (and `resize(1152, 1)` guard)
  to stay a 1152 × 1 rule — all 6 children read delta 0 after the conversion.
- **Copy rows and hand-built rows wrap differently.** DRS's `device-table-row` copies keep the
  master's fixed-height sub-text boxes and centre 2–3-line ink (spills equally above and below);
  DFT's hand-built texts grow their box downwards. Both were measured separately — do not quote
  one frame's wrap geometry for the other.
- **`bottom-bar` (PRF) needed only `bar`.** The `cmp / bottom-bar-2` copy already carries the flex
  row (`slot-secondary` `fill` + `maxWidth 132`, `slot-primary` `fix` 200, `leftMargin 26`); the
  absolute `bar` had `null`/`top` and gained `leftright`/`topbottom`, `bar-edge` and both labels
  were already `leftright`.

**Cleanup.** Clones `TMP-ADD-1280`, `TMP-ADD-1024`, `TMP-DFT-1280`, `TMP-DFT-1024`,
`TMP-DRS-1280`, `TMP-DRS-1024`, `TMP-PRF-320`, `TMP-PRF-480` removed; page back to **170 roots**,
**0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later
call: 156 / 225 / 220 / 33 nodes, 0 geometry / 0 ink / 0 text-visibility diffs, all four
`flex = null`, direct children 5 / 22 / 7 / 7; no export files written to `docs/penpot/exports`.

### DSN-01 · Pair — nearby and role · Pair — nothing found · Pair — scanning (phone) · Source switch — laptop ride — frame-level constraints, 320/480 and 1280/1024 measured — 2026-12-15

Card `t_7c577052`. File `V01.1`, page `Page 1`; roots `DSN-01 · Pair — nearby and role` at
`0, 37316`, `DSN-01 · Pair — nothing found` at `0, 38184`, `DSN-01 · Pair — scanning` at
`0, 39052` (all **390 × 844**), `DSN-01 · Source switch — laptop ride` at `438, 5820`,
**1440 × 900**. All four `frame.flex = null`, constraint-driven; **0 ink pairs** on the three phone
frames at 320 and 480, **0** new pairs on the ride; 0 visible box and 0 text ink outside any frame
at every measured width. Nodes including frame: **62 / 28 / 49 / 188** after the pass (descendants
60 / 27 / 48 / 180 before → 61 / 27 / 48 / 187 after; new: `role-options` wrapper, `plot`, six
`xlabel-slot-*`). **192 constraint property writes on 172 nodes** (164 pre-existing + 8 new: 29 /
11 / 24 / 108 nodes per frame; see per frame below). Page **170 roots**, **625 interactions** (506 navigate-to / 85
open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited.

**Mechanism — Pair — nearby and role (31 writes on 29 nodes: 28 pre-existing + new `role-options`).**
Direct (7): `cmp / screen-header-phone`, `label-nearby`, `tile-kickr-expanded`, `tile-tacx-readonly`,
`tile-power`, `tile-hrm` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`. Nested: `bottom-bar`
→ `bar` `leftright`/`topbottom`; `tile-kickr-expanded` → `device-row` `leftright`, `transport-note`
`right` (inset 16), `btn-pair-control` + its `label` `leftright`, three role chips wrapped in new
transparent `role-options` (`fills = []`, `strokes = []`, `clipContent = false`, `16, 132` local,
**298 × 28**, `leftright` right inset 44) whose `role-control` / `role-power` / `role-second` boards
and their `label` texts are `scale` (drawn 96 / 78 / 108); `tile-tacx-readonly` → `device-row`
`leftright`, `reason` `leftright`, `pair` `right` (inset 16), and its `device-row/meta` overridden
from the inherited `leftright` to **`left`** (drawn 214 box kept — see finding); `tile-power` /
`tile-hrm` → `bg` `leftright`, `name` `leftright`, `status-label` `right` (16 inset, box 84 kept);
`meta` stays `left`, `status-dot` `left`. The drawn `chip-status`-style `role-options` wrapper was
the only structural add: three chips 96 + 8 + 78 + 8 + 108 = 298 exceed the 256 px column at 320, so
`scale` on the chips directly (without the wrapper) would have pulled the left edge from 16 to 12.87;
the wrapper keeps x 16 and scales the group inside it (298 → 228 → 388).

`Pair — nearby and role` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| 6 column children + `bottom-bar` | `16, y` 358 / `0, 756` 390 | **288 / 320** | **448 / 480** |
| header `title-block` w / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `tile-kickr-expanded` / `device-row` | 358 / 358 | **288 / 288** | **448 / 448** |
| `transport-note` box x, w / ink right | 184, 174 / 358 | **114, 174 / 288** | **274, 174 / 448** |
| `role-options` wrapper x, w (right inset 44) | 32, 298 | **32, 228** | **32, 388** |
| chips `role-control` / `role-power` / `role-second` w | 96 / 78 / 108 | **73.45 / 59.68 / 82.63** | **124.99 / 101.56 / 140.62** |
| role label ink h (3) / longest ink | 14.69 / 57.16 | 14.69 / 57.16 (in 82.63) | 14.69 / 57.16 (in 140.62) |
| `btn-pair-control` / `label` box w | 326 | **256** | **416** |
| `tile-tacx-readonly` / `device-row` | 358 × 108 / 358 | **288 × 108 / 288** | **448 × 108 / 448** |
| tacx `meta` box w / ink | 214 / 145.17 × 14.25 (1 line) | **214** / 145.17 × 14.25 | **214** / 145.17 × 14.25 |
| tacx `reason` box w / ink h | 326 / 29.25 (2 lines) | **256** / 29.25 (2 lines) | **416** / 14.25 (1 line) |
| tacx `pair` box x (right inset 16) | 256 | **186** | **346** |
| `tile-power` / `tile-hrm` `bg` | 358 × 72 | **288 × 72** | **448 × 72** |
| tile `name` box w | 220 | **150** | **310** |
| tile `status-label` box x / ink right | 274 / 358 | **204 / 288** | **364 / 448** |
| `bottom-bar` / `slot-secondary` x, w | 390 × 88 / 16, 132 | **320 × 88 / 16, 62** | **480 × 88 / 106, 132** |
| `slot-primary` x, w | 174, 200 | **104, 200** | **264, 200** |

**Mechanism — Pair — nothing found (13 writes on 11 nodes).** Direct (5):
`cmp / screen-header-phone`, `label-scan`, `note`, `cmp / empty-state` `leftright`/`top`;
`bottom-bar` `leftright`/`bottom`. Nested: `bottom-bar` → `bar` `leftright`/`topbottom`;
`cmp / empty-state` → `title` `leftright`, `action` + hidden `body` `leftright`, `icon` **`center`**
(24 × 24 centred: 148 at 320, 228 at 480), hidden `action/action-label` `leftright` (so its 358 box
stops overhanging a 320 frame).

`Pair — nothing found` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / empty-state` / `title` box w | 358 / 358 | **288 / 288** | **448 / 448** |
| `title` ink x, w | 139.86, 110.28 | **104.86**, 110.28 | **184.36**, 110.28 |
| `icon` box x | 183 | **148** | **228** |
| `note` box w / ink | 358 / 339.06 × 16.84 | **288** / 284.45 × 34.84 (2 lines) | **448** / 303.96 × 16.84 |
| `bottom-bar` / `slot-secondary` x, w | 390 × 88 / 16, 132 | **320 × 88 / 16, 62** | **480 × 88 / 106, 132** |
| `slot-primary` x, w | 174, 200 | **104, 200** | **264, 200** |

**Mechanism — Pair — scanning (26 writes on 24 nodes).** Direct (9): `cmp / screen-header-phone`,
`label-searching`, `scan-sources`, `label-nearby`, `tip-card`, `tile-wahoo`, `tile-assioma`,
`tile-garmin` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`. Nested: `bottom-bar` → `bar`
`leftright`/`topbottom`; `scan-sources` → `val-ble`, `val-ant` `leftright` (right inset 16, ink stays
right-aligned), `track-ble` `leftright`, `fill-ble` stays `left` (see finding); `tip-card` →
`caption`, `body` `leftright`; the three tiles → `bg` `leftright`, `name` `leftright`,
`status-label` `right`; `meta` / `status-dot` stay `left`; `dot-ble` / `dot-ant` / `src-*` stay
`left`.

`Pair — scanning` (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `scan-sources` / `tip-card` / tiles w | 358 / 358 / 358 × 72 | **288** | **448** |
| `val-ble` / `val-ant` box x, w | 136, 222 | **136, 152** | **136, 312** |
| `val-ble` ink right | 358 | **288** | **447.96** |
| `val-ant` ink right | 358 | **288** | **446.99** |
| `track-ble` / `fill-ble` x, w | 32, 326 / 32, 200 | **32, 256 / 32, 200** | **32, 416 / 32, 200** |
| `tip-card` `caption` / `body` box w | 326 | **256** | **416** |
| tile `name` box w / `status-label` box x | 220 / 274 | **150 / 204** | **310 / 364** |
| tile `status-label` ink right | 358 | **288** | **448** |
| `bottom-bar` / slots | 390 × 88; 132 / 200 | **320 × 88; 62 / 200** | **480 × 88; 132 / 200** |

**Mechanism — Source switch — laptop ride (122 writes on 108 nodes: 101 pre-existing + 7 new;
26 reparents into `plot` + 6 into slots).** The frame stays layout-less; the fixed 360 stats column
(`cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue`, `erg-source-note`) stays
`left`/`top`; the ride shell, the 984 chart column, the source panel and the bottom bar move.

- **direct (5 nodes, 6 writes)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`
  `leftright`/`top`; `bottom-bar` `leftright`/`bottom`. `source-panel` + its 14 floating `src-*`
  siblings `right`/`top` (insets from the right edge: panel **32**, `src-caption` / `src-title` /
  `src-r1sub` / `src-r2sub` / `src-note` / `src-erg` / `src-written` / `src-btnlabel` and both rules
  **56**, `src-r1` / `src-r2` **116**, `src-bar` **377**).
- **ride-topbar instance (3)** — `bottom-rule` `leftright`; `name-block/name` `leftright`;
  `cmp / scale-stepper` `right` (inset 24, drawn x 1226). The topbar flex row absorbs the delta:
  name-block 1116 → 956 → 700, stepper x 1226 → 1066 → 810, `exit` stays `24, 10`.
- **bottom-bar (3)** — `top-border` `leftright`; `device-chips` `right` (inset 216);
  `cmp / segmented` `right` (inset 24); `pause` stays `32, 20`; bar y 812 at every width.
- **graph (rail 4 + hrtick 9 + plot 102)** — `rail`, `rail/rail-rule`, `rail/cmp / notice-row`
  `leftright` (row right inset 232 → 740 → 580 → 324), row `label` / `cause` `leftright`;
  `hrtick-60…200` + `axis-hr-unit` `right` (inset 8); `tick-0…400` + `axis-power-unit` stay
  `left`. New transparent `plot` board at graph-local `64, 78`, **832 × 379**, `fills = []`,
  `strokes = []`, `clipContent = false`, inserted at graph index 0, `leftright` right inset 88
  (832 → 672 → 416); into it 26 shapes reparented in original z-order — 9 `grid-*` `leftright`,
  17 data shapes `scale` (`block-fill-1…7`, `block-line-1…6`, `plan-profile`, `cursor`,
  `trace-power`, `trace-hr`) — and 6 new transparent `xlabel-slot-*` boards (166 × 14, plot-local
  x `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y 365, `scale`/`top`) each holding its `xlabel-*` at
  slot-local `67, 0`, 32 × 14, `center`/`top`.
- **overview instance (15)** — `block-0…6`, `ov-label-0…6`, `position` `scale`/`top`.
- **session (14)** — 5 `-label`, 5 `-value`, 4 `-unit` texts `scale`/`top`.
- **source panel (15 overrides, per frame)** — the `src-*` nodes are frame children, not children
  of `source-panel`, so the empty panel board alone would not carry them; the panel + all 14
  `src-*` siblings got `right`/`top`.

`Source switch — laptop ride` (1440 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `name-block` / `name` box w | 1116 | **956** | **700** |
| `cmp / scale-stepper` x (inset 24) | 1226 | **1066** | **810** |
| `graph` | `424, 88` 984 × 484 | **824** | **568** |
| `plot` (graph-local 64, 78) | 832 × 379 | **672 × 379** | **416 × 379** |
| `grid-0…400` (plot-local) | 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `-3` / `-7` w | 166 / 50 / 67 | **134.08 / 40.38 / 54.12** | **83 / 25 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` / `trace-power` / `trace-hr` | 832 × 90.9 / 832 × 353 | **672** × same | **416** × same |
| `xlabel-slot-0` / `-5` plot-local x, w | -83 / 749, 166 | **-67.04 / 604.96, 134.08** | **-41.5 / 374.5, 83** |
| `xlabel-0` / `xlabel-5` ink x (frame) | 478.44 / 1307.71 | 478.44 / **1147.72** | 478.44 / **891.71** |
| `hrtick-60…200` + `axis-hr-unit` x | 904 | **1168** | **912** |
| `rail` / `rail-rule` / `notice-row` | 984 / 984 / 740 | **824 / 824 / 580** | **568 / 568 / 324** |
| `notice-row` `label` / `cause` box w | 716 | **556** | **300** |
| `cmp / overview` / `block-0` / `block-2` | 984 / 196.8 / 59.04 | **824 / 164.8 / 49.44** | **568 / 113.6 / 34.08** |
| `ov-label-6` / `position` x (frame) | 1329.28 / 1161 | **1182.08 / 1041.16** | **946.56 / 849.42** |
| `session` / cell box w | 984 / 196 | **824 / 164.13** | **568 / 113.14** |
| `cell-4-unit` (session-local x) | 849 | **710.95** | **490.07** |
| `bottom-bar` / `top-border` / y | 1440 × 88 / 1440 × 1 / 812 | **1280 / 1280 / 812** | **1024 / 1024 / 812** |
| `device-chips` / `cmp / segmented` x | 920 / 1240 | **760 / 1080** | **504 / 824** |
| `source-panel` box x (right edge = W − 32) | 1048 (1408) | **888 (1248)** | **632 (992)** |
| `src-caption` / `src-r1` / `src-bar` x | 1084 / 1084 / 1060 | **924 / 924 / 900** | **668 / 668 / 644** |
| `src-rule1` / `src-btn` / `src-btnlabel` x | 1072 / 1272 / 1272 | **912 / 1112 / 1112** | **656 / 856 / 856** |

**Drawn-size read-back.** Baseline snapshot before the first write (descendant boxes +
`textBounds` ink + text + visibility + type, by id for the three phone frames and the ride);
diffed in fresh calls after the writes, after the two late constraint overrides (`meta` `left`,
`action-label` `leftright`), and again after deleting the clones: **0 geometry diffs, 0 ink diffs,
0 text / visibility / type diffs** on all four frames. Frames unchanged (`390 × 844` at `0, 37316 /
38184 / 39052`; `1440 × 900` at `438, 5820`), all four `flex = null`; direct children 7 / 5 / 9 /
25; direct-child histograms: nearby 6 `leftright/top` + 1 `leftright/bottom`; nothing found 4 + 1;
scanning 8 + 1; ride 4 `leftright/top` / 5 `left/top` / 1 `leftright/bottom` / 15 `right/top`.
Pre-existing nodes changed (constraints): 28 / 11 / 24 / 101; node counts 62 / 28 / 49 / 188 incl.
frame after the pass (61 / 28 / 49 / 181 before; no board removed, 8 new: 1 wrapper + 7 ride).

**Off-canvas clones — `320 × 844` / `480 × 844` (phone), `1280 × 900` / `1024 × 900` (laptop),
created after the final writes at x 20000…34000, y 90000, measured in a call separate from creation
and from the writes, then deleted** (`TMP-NAR-320/480`, `TMP-NF-320/480`, `TMP-SCAN-320/480`,
`TMP-SRC-1280/1024`):

| frame | nodes | visible box outside frame | ink outside frame | ink pairs | wraps (changed) |
|---|---|---|---|---|---|
| Pair — nearby and role @320 | 61 | 0 | 0 | 0 | 0 |
| Pair — nearby and role @480 | 61 | 0 | 0 | 0 | 1 (`reason` 29.25 → 14.25) |
| Pair — nothing found @320 | 27 | 0 | 0 | 0 | 1 (`note` 16.84 → 34.84) |
| Pair — nothing found @480 | 27 | 0 | 0 | 0 | 0 |
| Pair — scanning @320 | 48 | 0 | 0 | 0 | 0 |
| Pair — scanning @480 | 48 | 0 | 0 | 0 | 0 |
| Source switch — laptop ride @1280 | 187 | 0 | 0 | 5 | 0 |
| Source switch — laptop ride @1024 | 187 | 0 | 0 | 5 | 0 |

Box-out-of-parent (visible): drawn control 0 (nearby) / 0 / 0 / 3 (ride: pre-existing
`current-sub` 18-high box at y 24 in its 40-high `name-block`, `notice-row` 44 high at y 6 in the
48-high `rail`); at the clones: nearby 0, nothing found 0, scanning 0, ride **4** (the two
pre-existing + transparent `xlabel-slot-0` / `-5` overhanging `plot` by 67.04 / 41.5 px, inside
`graph`, paint nothing, `plot.clipContent = false`). Ink-out-of-parent (visible): 1 on each phone
clone = the pre-existing `screen-header-phone` `title` ink 32.06 in its 30-high `title-block`
(−0.93, unchanged from drawn); 9 on the ride at both widths = pre-existing
`cmp / scale-stepper/label` (−1), `current-sub` (+2.23), `notice-row/label` (−0.21) + 6
`xlabel-*` ink 14.24 in their 14-high slots (0.22 px above/below, glyphs render on one line).
Followed nodes (relative box changed at the clone vs drawn): nearby 38 of 61, nothing found 24 of
27, scanning 34 of 48, ride 89 of 187 at both widths. Ink pairs on the ride at both widths:
`hrtick-200 × axis-hr-unit` 20.36 px² (pre-existing at 1440) + `cell-1…4-unit × value` — 59.92 /
45.82 / 25.83 / 118.26 px² at 1280, **213.24 / 171.83 / 152.77 / 354.57 px² at 1024**; **0 pairs
involving the source-panel texts** against chart/overview/session ink at either width.

**Findings (left open, not created here).**

- **`fill-ble` in `Pair — scanning` keeps its drawn 200 px at both widths.** Drawn 200 / 326 =
  61 % of `track-ble`; at 320 it is 200 / 256 = 78 %, at 480 200 / 416 = 48 %. `scale` would have
  moved its left inset from 16 to 12.87 (track is `leftright`, inset 16), so a proportional fill
  needs a wrapper or a nested track; 4 px bar, no ink, left fixed.
- **`role-options` chips stretch/shrink with the wrapper.** Drawn 96 / 78 / 108 at gap 8; 320 →
  73.45 / 59.68 / 82.63 (gap 6.12); 480 → 124.99 / 101.56 / 140.62 (gap 10.4). Ink stays 14.69
  high and centred in its chip (`2nd power` 57.16 in 82.63 at 320, 140.62 at 480); no ink pairs.
- **`tile-tacx-readonly/device-row/meta` had `leftright` in the baseline and wrapped at 320.** Its
  214 box shrank to 144 against the 145.17 ink `Trainer · FTMS, no Control Point` (1.17 px short),
  ink 14.25 → 28.25 high and **216.88 px² ink pair with `reason`** (first clone run, fixed).
  Overridden to `left`: the drawn 214 box (ends 262 < 288) keeps the line at both widths; box-only
  overlap with `state` at 320 (70 px) with **42.4 px ink gap**. Same class as DSN-12's `meta`
  `left`.
- **Ride session cells scale their units into the value ink** (the recorded `L03 Ride` / DSN-10
  finding): 4 pairs at both widths (areas above); a value/unit regroup inside the cell would be a
  layout change, not a constraint. `hrtick-200 × axis-hr-unit` 20.36 px² is pre-existing at 1440
  (ink overlap 1.24 px vertically).
- **`Pair — nothing found` `note` wraps to 2 lines at 320** (ink 284.45 × 34.84 in its 32-high box;
  ends 741.32, 14.68 px above the bar top 756 — no pair). `Pair — nearby and role` tacx `reason`
  wraps 2 lines at 320 and 1 at 480; at 320 its ink ends 597.7 against `pair` ink start 599.99
  (2.29 px gap).
- **Pre-existing overshoots, identical at drawn size:** header-phone `title` ink 32.06 in its
  30-high `title-block` (nearby / nothing found / scanning, ink-out-of-parent 1 at all widths);
  hidden `subtitle`; ride `cmp / scale-stepper/label` ink −1, `current-sub` box/ink past its
  40-high `name-block` (+2), `notice-row` 44 high at y 6 in the 48-high `rail` (2 px box overhang),
  `xlabel-slot-0/5` transparent overhang of `plot`.
- **Ride bottom-bar/source panel are per-frame overrides only.** Masters untouched
  (`cmp / ride-topbar`, `cmp / overview`, `cmp / detail-panel`, `cmp / notice-row`, `cmp /
  screen-header-phone`, `cmp / bottom-bar-2`, `cmp / empty-state`); other ride frames still need
  the same topbar/overview/session overrides until the shell family card.
- **Ride has no nav rail** — full-screen ride, the height proof is the bottom bar's `bottom`
  constraint only; bar y 812 at 900 high.

**Traps this pass measured.**

- **A pre-existing `leftright` on a text box can be the defect at 320.** `tile-tacx-readonly`'s
  `meta` was already `leftright` in the baseline (not written by this pass); the first clone run
  showed its wrap and the 216.88 px² `reason × meta` pair. Read the baseline constraints, not only
  the children the pass names; the fix is an override (`left`, drawn box kept) and a re-clone.
- **Wrap a chip row before scaling it.** `scale` on the three drawer role chips without a wrapper
  moves the group's left edge from 16 to 12.87 at 320 (scale is measured from the parent's left
  edge); a transparent wrapper at the drawn x (`16, 132`, 298 × 28) carries the `leftright` edge
  and the chips `scale` inside it — drawn boxes delta 0, chips 73/60/83 at 320.
- **Reparenting into a new `plot`/slot board keeps page boxes exact when the offset is subtracted
  from `parentX/parentY`** (26 + 6 shapes, 0 geometry / 0 ink diffs at 1440); the `plot` constraint
  written after `graph.insertChild(0, plot)` **stuck** (read back `leftright` on both clones:
  plot 832 → 672 → 416), matching the DSN-10 reorder trap's fix order.
- **`src-*` are frame children, not children of `source-panel`.** The empty `source-panel` board
  (360 × 360) sits behind 14 floating texts/rules; anchoring only the board would leave the panel
  content at its drawn x while the board moves — all 15 got `right`/`top`.
- **Hidden-parent boxes still count in a naive out-of-frame sweep.** `cmp / empty-state/action` is
  hidden; its `action-label` stayed 358 wide at a 320 clone until given `leftright` — no ink moves,
  but the transparent box no longer overhangs the frame.

**Cleanup.** Clones `TMP-NAR-320`, `TMP-NAR-480`, `TMP-NF-320`, `TMP-NF-480`, `TMP-SCAN-320`,
`TMP-SCAN-480`, `TMP-SRC-1280`, `TMP-SRC-1024` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 61 / 27 /
48 / 187 descendants, 0 geometry / 0 ink / 0 text-visibility diffs, direct children 7 / 5 / 9 / 25,
all four `flex = null`; no export files written to `docs/penpot/exports`.

### DSN-07 · Audit log — laptop · Conflict / Credential rejected / Disconnect — queue (phone) — frame-level constraints + background and sheet-card bodies, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_ddd3cf51`. File `V01.1`, page `Page 1`; roots `DSN-07 · Audit log — laptop` (`438, 53320`,
1440 × 900, **109 nodes** incl. frame = 108 pre-existing + 1 new `audit-table`, 6 direct, 2 shell
instance roots `cmp / screen-header` + `cmp / nav-rail`), `DSN-07 · Conflict — phone` (`0, 48116`,
390 × 844, 99 nodes = 98 + new `card-actions`, 3 direct), `DSN-07 · Credential rejected — phone`
(`0, 48984`, 390 × 844, 101 nodes = 100 + `card-actions`, 3 direct), `DSN-07 · Disconnect — queue —
phone` (`0, 49852`, 390 × 844, 101 nodes = 100 + `card-actions`, 3 direct); all four `frame.flex =
null`. Direct-child histograms: Audit log 2 `leftright/top` / 1 `left/topbottom` / 1 `left/top` / 1
`right/top` / 1 `right/bottom`; the three phones 3 `leftright/topbottom` (`background`, `sheet-shell`,
`sheet-slot`). Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**; no export; no master edited. Per-frame interactions unchanged: 7 / 5 /
4 / 4.

**Mechanism — Audit log — laptop (121 constraint property writes on 61 nodes + 54 reparents into 1
new transparent board).** The table is a hand-built absolute body (5 header cells, 8 rows × 5 cells,
9 rules) whose columns partition the 1152 content width (120 + 8 + 170 + 8 + 210 + 8 + 470 + 38 + 120),
so the conversion is L12's scaled-column pattern inside a new wrapper:

- **`audit-table`** — new transparent board at `264, 115`, **1152 × 426** (`fills = []`, `strokes =
  []`, `clipContent = false`), constraint `leftright`/`top` (insets 264 / 24); the 54 table children
  (`head-1…5`, `rule-head`, `time-/dest-/cat-/event-/res-1…8`, `rule-1…8`) moved into it by id with
  their page boxes kept (local offset = page box − board box). Header and rows share the one 1152
  container so every column edge stays aligned at both widths (factor × 0.8611 at 1280, × 0.6389 at
  1024).
- **frame direct (7 nodes, 13 writes)** — `cmp / screen-header` + nested `bottom-rule`
  `leftright`/`top`; `cmp / nav-rail` `left`/`topbottom` + nested `nav-edge` `topbottom`;
  `overline-log` stays `left`/`top` (600 box ends 864 < 1024); `count` `right`/`top` (right inset 24,
  right-aligned ink ends at `frame − 24`); `export-log` `right`/`bottom` (insets 24 / 88).
- **inside `audit-table` (54 nodes, 108 writes)** — `rule-head`, `rule-1…8` `leftright`/`top` (inset
  0); the 45 column texts (`head-1…5` + 8 rows × 5) `scale`/`top`.

`Audit log — laptop` (1440 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `overline-log` x, w / ink | 264, 600 / 55.55 × 16.02 | unchanged (ends 864) | unchanged (ends 864) |
| `count` x, w / ink right end | 984, 432 / 1416 | **824, 432 / 1256** | **568, 432 / 1000** |
| `export-log` | `1216, 772` 200 × 40 | **`1056`, 772** | **`800`, 772** |
| `audit-table` | `264, 115` 1152 × 426 | **992 × 426** | **736 × 426** |
| `rule-head` / `rule-1…8` | 1152 × 1 | **992 × 1** | **736 × 1** |
| `time` column x, w | 264, 120 | 264, **103.33** | 264, **76.67** |
| `dest` column x, w | 392, 170 | **374.22, 146.39** | **345.78, 108.61** |
| `cat` column x, w | 570, 210 | **527.5, 180.83** | **459.5, 134.17** |
| `event` column x, w | 788, 470 | **715.22, 404.72** | **598.78, 300.28** |
| `res` column x, w | 1296, 120 | **1152.67, 103.33** | **923.33, 76.67** |
| widest ink per column (time / dest / cat / event / res) | 29.05 / 69.39 / 95.79 / 333.82 / 43.15 | fits (`event` 333.82 in 404.72) | fits `event-8` wraps (below) |
| `event-8` ink | 333.82 × 16.84 (1 line) | unchanged 1 line | **291.89 × 32.84 (2 lines)**, y 483.78…516.62 |

**Mechanism — the three phone frames (Conflict 104 constraint property writes on 52 nodes;
Credential rejected and Disconnect 108 each on 54 nodes; + 2 `layoutChild` writes and 2 reparents per
frame, 1 new `card-actions` board per frame).** The shell card had already made `sheet-shell` and
`sheet-slot` fluid; two pieces were open and are converted here — the `background` screen and the
hand-built sheet-card body:

- **`background` (40 nodes, 80 writes per frame; identical subtree on all three)** — `background`
  `leftright`/`topbottom`; its 15 direct children (all `x 16`, 358 wide) `leftright`/`top` with the
  same 16 px inset, `action-disconnect` `leftright`/`bottom` (bottom inset 16). Nested: `status-text`
  `leftright`/`top`; the 4 `sync-*` rows' `label` `leftright`/`top` (right inset 98) and `toggle-hit`
  `right`/`top`; the 4 queue rows' `label` / `meta` `leftright`/`top` (right inset 128) and
  `cmp / sync-state-chip` `right`/`top`; `action-disconnect/label` `leftright`/`topbottom`; the 3
  `seg-athlete/opt-*/Text` `leftright`/`top` (the `opt-*` copies keep their `fill`).
- **sheet card** — Conflict: `title`, `body`, `rule` `leftright`/`top`; `cap-local` / `val-local`
  `left`/`top`; `cap-remote` / `val-remote` `right`/`top` (inset 16); `action-detach` + its `label`
  `leftright`/`top`; the two buttons wrapped in a new transparent **`card-actions`** flex row (`16,
  172`, 326 × 44, `fills = []`, `clipContent = false`, `dir row`, `columnGap 8`, padding 0,
  `leftright`/`top`), both buttons `fill`/`fix`, both `label`s `leftright`/`top` (24 writes on 12
  nodes + 2 `layoutChild`). Credential rejected / Disconnect: `title`, `body`, `rule-top`,
  `rule-bottom`, `footnote` `leftright`/`top`; `row-label-1…3` `left`/`top`; `row-value-1…3`
  `right`/`top` (inset 16); the same `card-actions` wrapper at `16, 214` (28 writes on 14 nodes + 2
  `layoutChild`).

Phone `background` + shell (identical numbers on all three frames; 390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame / `background` / `sheet-shell` / `sheet-slot` | 390 × 844 | **320 × 844** | **480 × 844** |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` w / `action-slot` x | 246 / 330 | **176 / 260** | **336 / 420** |
| `status` / `status-text` box w / ink | `16, 80` 358 × 56 / 342 / 218.8 × 16.84 | **288 × 56 / 272** | **448 × 56 / 432** |
| `over-sync`, `overline-queue`, `overline-athlete` box w | 358 | **288** | **448** |
| `sync-*` rows (4) | `16, 184…352` 358 × 56 | **288 × 56** | **448 × 56** |
| sync `label` box w / `toggle-hit` x | 260 / 330 | **190 / 260** | **350 / 420** |
| queue rows (4) | `16, 490…622` 358 × 44 | **288 × 44** | **448 × 44** |
| queue `label` / `meta` box w / chip x | 230 / 254 | **160 / 184** | **320 / 344** |
| `action-disconnect` / `label` | `16, 772` 358 × 56 / 358 | **288 × 56 / 288** (ink 189.06 centred at 65.47) | **448 × 56 / 448** (ink at 145.47) |
| `seg-athlete` / `opt-1…3` w | 358 × 40 / 119.33 | **288 × 40 / 96** | **448 × 40 / 149.33** |
| `opt-*/Text` box w | 119 / 119.5 / 120 | **95.67 / 96 / 96.67** (ink centred) | **148.99 / 149 / 150** |

Sheet cards (`sheet-slot`, flex-centred card `min(frameW − 32, 406)`, height fixed by the card):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| Conflict card (`16, 279` 358 × 286) | `16, 279` 358 × 286 | **`16, 279` 288 × 286** | **`37, 279` 406 × 286** |
| Conflict `title` / `body` / `rule` box w | 326 | **256** | **374** |
| Conflict `body` ink | 327.35 × 34.83 (2 lines) | **247.85 × 52.83 (3 lines)**, y 322.8…375.63 | **359.26 × 34.83 (2 lines)** |
| Conflict `cap-local` / `val-local` x | 32 | 32 | **53** |
| Conflict `cap-remote` / `val-remote` x (box 155) | 203 | **133** | **272** |
| Conflict `card-actions` / buttons w | `32, 451` 326 × 44 / 159 + 8 + 159 | **256 × 44 / 124 + 8 + 124** | **374 × 44 / 183 + 8 + 183** |
| Conflict `action-detach` box w / label ink | 326 / 224.7 × 15.54 | **256 / 224.7** | **374 / 224.7** |
| CRE / DIS card (`16, 264` 358 × 316) | `16, 264` 358 × 316 | **`16, 264` 288 × 316** | **`37, 264` 406 × 316** |
| CRE / DIS `title`, `body`, `rule-top`, `rule-bottom`, `footnote` box w | 326 | **256** | **374** |
| row `label` x, w / `value` x, w (inset 16) | 32, 200 / 168, 190 | 32, 200 / **98**, 190 | 53, 200 / **237**, 190 |
| CRE `body` / `footnote` ink | 233.5 × 34.8 / 318.8 × 31.5 | **233.55 × 34.83** / **249.68 × 31.54 (2 lines)** | **233.55 × 34.83** / **362.91 × 15.54 (1 line)** |
| DIS `body` / `footnote` ink | 318.29 × 52.83 / 282.4 × 15.5 | **250.75 × 52.83 (3 lines)** / **247.08 × 31.54 (2 lines)** | **358.06 × 34.83 (2 lines)** / **282.44 × 15.54 (1 line)** |
| CRE / DIS `card-actions` / buttons w | `32, 478` 326 × 44 / 159 + 8 + 159 | **256 × 44 / 124 + 8 + 124** | **374 × 44 / 183 + 8 + 183** |

**Drawn-size read-back.** Baseline snapshot before the first write (boxes + `textBounds` ink + text +
visibility + constraints + `layoutChild`, 108 / 98 / 100 / 100 nodes incl. frame), diffed by id in a
later call after the writes and again after clone cleanup: **0 geometry diffs, 0 ink diffs, 0 text /
visibility / type diffs** on all four. Audit log was snapshotted once more after the wrapper was built
and the table top nudged from 116 to 115 (child local y +1, page boxes kept: `head-1` 115.999,
`res-8` 492.003, `rule-8` 539.999 — ≤ 0.004 px) — that 109-node snapshot then diffed 0. Pre-existing
nodes changed: 61 / 52 / 54 / 54 (121 / 104 / 108 / 108 constraint properties). Node counts 109 / 99
/ 101 / 101 after (108 / 98 / 100 / 100 before; 4 new transparent boards: `audit-table`, 3 ×
`card-actions`; 54 + 6 reparents, no board removed, no drawn node resized). Direct children 6 / 3 / 3
/ 3; all four `flex = null`.

**Off-canvas clones — `1280 × 900` / `1024 × 900` (laptop), `320 × 844` / `480 × 844` (phone),
created after the final writes at x 20000…34000, y 90000, measured in calls separate from creation
and from the write, then deleted** (`TMP-AL-1280/1024`, `TMP-CONF-320/480`, `TMP-CRE-320/480`,
`TMP-DIS-320/480`):

| frame | nodes | visible box outside frame | hidden box outside | ink outside frame | box out of parent (visible) | ink out of parent | ink pairs | wraps |
|---|---|---|---|---|---|---|---|---|
| Audit log — laptop @1280 | 109 | 0 | 1 | 0 | 1 | 3 | 0 | 0 |
| Audit log — laptop @1024 | 109 | 0 | 1 | 0 | 1 | 3 | 0 | 1 (`event-8` 16.84 → 32.84) |
| Conflict — phone @320 | 99 | 0 | 1 | 0 | 1 | 1 | 5 | 1 (`body` 34.83 → 52.83) |
| Conflict — phone @480 | 99 | 0 | 0 | 0 | 1 | 1 | 3 | 0 (`body` 2 lines, ink w 359.26) |
| Credential rejected — phone @320 | 101 | 0 | 1 | 0 | 1 | 1 | 7 | 0 |
| Credential rejected — phone @480 | 101 | 0 | 0 | 0 | 1 | 1 | 7 | 0 |
| Disconnect — queue — phone @320 | 101 | 0 | 1 | 0 | 1 | 1 | 7 | 0 (3 lines → 3 lines, ink w 250.75) |
| Disconnect — queue — phone @480 | 101 | 0 | 0 | 0 | 1 | 1 | 5 | 0 (3 lines → 2 lines) |

- **Box out of parent (visible) 1 on every clone is pre-existing:** Audit log `export-log/label` box
  `773, 40` in the 40-high button at `772` (label y 773, drawn too); phones `seg-athlete/opt-3/Text`
  box 0.66–1 px wider than its `opt` (drawn 120 in 119.33).
- **Ink out of parent 3 on Audit log** = pre-existing `rail-device-1…3` (ink 14.25 in 14-high boxes);
  **1 on the phones** = pre-existing `cmp / screen-header-phone` `title` ink 32.06 in its 30-high
  `title-block` (same count at drawn size).
- **Hidden box outside 1 at 320 (all three phones):** the hidden nested `sheet` of `sheet-shell`
  (`visible = false`, hidden-not-removed per the shell card) keeps its 390-wide phone body, so its
  hidden `btn-action/label` box (16, 358) overhangs a 320 shell by 54 px; paints nothing. 0 at 480.
- **Ink pairs are all `background × sheet`** — background text under the 40 % scrim and the opaque
  card: Conflict 5 @320 / 3 @480 (drawn 3), Credential rejected 7 / 7 (drawn 7), Disconnect 7 / 5
  (drawn 7), 0 within the background or within the card, 0 on Audit log.
- **Followed nodes:** Audit log 67 of 108 descendants at both widths (the 41 unchanged are the rail
  subtree and the left-anchored overline). Phones: Conflict 84 of 98 @320 (86 @480), Credential
  rejected / Disconnect 86 of 100 (89 @480) on mapped paths, plus the 7 / 6 unmapped paths (`card-
  actions` + its buttons/labels and the re-indexed `action-detach` / `footnote`) that all move —
  every wrapper-subtree node shrinks with its card.

**Findings (left open, not created here).**

- **`event-8` wraps to two lines at 1024 on Audit log.** The `event` column is scaled
  proportionally 470 → 404.72 → 300.28 (× 0.6389) while its widest ink (`Skipped — already at
  destination, content hash equal (r-2418)`) is 333.82, so at 1024 it goes 1 → 2 lines: ink 291.89 ×
  32.84 at y 483.78…516.62 in its fixed 16-high box (8.2 px above / 8.6 px below its own box, 23.4 px
  above `rule-8` at 540, no ink pairs). All other 44 column texts stay one line at both widths
  (widest inks time 29.05 / dest 69.39 / cat 95.79 / res 43.15; header labels max 64.3). Rebalancing
  the column shares or a wider breakpoint rule is a composition decision, not a constraint.
- **Audit log table columns scale rather than keeping fixed trailing cells** — same class as L12:
  column boxes and drawn 8 / 38 px gaps shrink with the factor (time 76.67 at 1024, dest 108.61, cat
  134.17, event 300.28, res 76.67; header and rows stay aligned because they share the one container).
  Widths below 1024 were not measured; 736 is the tested floor.
- **Phone card bodies wrap more at 320** — Conflict `body` 2 → 3 lines (ink 52.83 in its fixed
  52-high box; ends 375.63, 8.67 px above `cap-local` ink at 384.3), Disconnect `body` stays 3 lines
  (250.75 × 52.83) and its `footnote` goes 1 → 2 lines (247.08 × 31.54 in the 34-high box, ends
  562.66 < card bottom 579.98), Credential rejected `body` / `footnote` stay 2 lines (249.68 × 31.54).
  No ink pair inside the card at either width; the card heights (286 / 316) absorb the wraps.
- **Pre-existing 1 px / sub-pixel overhangs, identical at drawn size:** `export-log/label` box y 773
  in the 772 button; `seg-athlete/opt-3/Text` box 0.67 px wider than the opt (120 in 119.33, 96.66 in
  96 after resize); header-phone `title` ink 32.06 in the 30-high block; `rail-device-1…3` ink 14.25
  in 14-high boxes.
- **`background` was `left` with all 15 children `left` on the three phones** (the shell card left it
  open: 37 / 37 / 38 / 38 visible nodes outside a 320 clone). Converted here; the background content
  is per-frame (no master edited), so the sibling `DSN-07 · Upload failed — retry and repair —
  phone` (not on this card) still carries `background` `left` with every child `left` and its card
  body absolute.
- **Masters untouched.** `cmp / screen-header`, `cmp / nav-rail`, `cmp / screen-header-phone`,
  `cmp / sync-state-chip`, the `seg-athlete` `opt-*` copies and `cmp / sheet-shell` carry no edit;
  `bottom-rule`, `nav-edge`, `toggle-hit`, chip, toggle and card constraints are per-frame / per-copy
  overrides (read back on the clones). No `cmp / device-row`-style structural write was needed; the
  two card buttons are hand-built boards (no component) and each kept its interaction through the
  reparent (4-5 interactions per phone frame, 7 on Audit log, page 625).

**Traps this pass measured.**

- **`setParentXY` is not on this build's shape proxy** (`b.setParentXY is not a function`): the
  working route is the `parentX` / `parentY` setters on the new board and on every reparented child
  (`b.appendChild(c); c.parentX = rel; c.parentY = rel`).
- **`Array.from(parent.children).indexOf(shape)` is −1 on proxies**, so a baseline path built with it
  reads `/root/-1:name` and every later path lookup misses (`followed` read 0 for all 109 nodes). Build
  paths with a counter, or diff by id (id diff stays valid when a wrapper re-parents children).
- **A wrapper's own top edge can create ink-out-of-parent.** `head-1…5` ink is 14.68 high in a 14-high
  box at y 116; a table board at y 116 flagged 5 ink-out-of-parent by 0.44 px. Board top lowered to
  115 (height 426) with every child's local y raised by 1 — page boxes unchanged.
- **`addFlexLayout()` reverses two children:** the row read `[action-secondary, action-primary]` and
  `action-primary` rendered at x 199. `insertChild(0, primary)` + `insertChild(1, secondary)` gives
  the right order, and the positions only read correctly in the next call (same call still showed
  primary 199, next call 32 / 199). `resize()` on a flex child resets `horizontalSizing` to `fix`, so
  set `fill` after the wrapper's `resize`.
- **One undeclared assignment aborts the whole call in strict mode** (`derived = null` → `derived is
  not defined`): the `card-actions` wrapper was left with flex set, children reversed and `fix` sizing
  — continue from a fresh read, never re-run the batch blind.
- **A 1-px pre-existing label overhang is not yours to fix:** `export-log/label` (y 773, 40 high) in
  the 40-high button at 772 flagged `box out of parent 1` at drawn size too.

**Cleanup.** Clones `TMP-AL-1280`, `TMP-AL-1024`, `TMP-CONF-320`, `TMP-CONF-480`, `TMP-CRE-320`,
`TMP-CRE-480`, `TMP-DIS-320`, `TMP-DIS-480` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 109 / 99 / 101 /
101 nodes, 0 geometry / 0 ink / 0 text-visibility diffs, frames unchanged (`1440 × 900` at `438,
53320`; `390 × 844` at `0, 48116 / 48984 / 49852`), direct children 6 / 3 / 3 / 3; no export files
written to `docs/penpot/exports`.

### DSN-07 · Field mapping — Strava — phone · Upload failed — retry and repair — phone — frame-level + nested constraints, 320 and 480 measured — 2026-12-15

Card `t_7822eb6c`. File `V01.1`, page `Page 1`; roots `DSN-07 · Field mapping — Strava — phone`
(`0, 50720`, 390 × 340, 39 nodes, 6 direct, `frame.flex = null`), `DSN-07 · Upload failed — retry
and repair — phone` (`0, 51084`, 390 × 844, **100 nodes** = 99 pre-existing + 1 new `card-actions`,
3 direct, `frame.flex = null`). Page **170 roots**, **625 interactions** (506 navigate-to /
85 open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited; **1 new board,
2 reparents, 2 `layoutChild` writes**. Neither frame was already responsive: Field mapping's 6 direct
children were all `left`/`top`; Upload failed still had `background` `left`/`top` with every one of
its 15 children `left` and the hand-built sheet card absolute (the shell card had already made only
`sheet-shell` / `sheet-slot` `leftright` + `topbottom`).

**Mechanism — Field mapping — Strava — phone (14 constraint pairs on 14 nodes / 28 property
writes).** All 6 direct children take `leftright`/`top`: `cmp / screen-header-phone`, `overline-sent`,
`field-name`, `field-description`, `field-privacy`, `field-sport-type` (all drawn `16, y` 358 wide,
16 px insets kept). The four field rows are `cmp / toggle-row` **instances** whose children carry
per-copy constraints: the 140-wide `label` takes `left`/`top` (overriding the master's `leftright`,
which would squeeze it to 70 at 320 where `Description` inks 74.3) and the right-aligned `state` takes
`leftright`/`top` (overriding the master's `right`; drawn box `150, 0` 160 × 56 → 90 at 320, 250 at
480, right inset 48 kept, widest state ink 58.93 fits). `switch-slot` stays `right`/`top` (44 × 24),
hidden `meta` stays `left`/`top`. The row keeps its gaps (label 140 | 10 | state | 4 | switch 44) and
nothing wraps.

`Field mapping — Strava — phone` (390 drawn / 320 / 480):

| measure | 390 × 340 (drawn) | 320 × 340 | 480 × 340 |
|---|---|---|---|
| frame / `cmp / screen-header-phone` | 390 × 340 / `16, 16` 358 × 48 | **320 × 340 / 288 × 48** | **480 × 340 / 448 × 48** |
| header `title-block` w / `title` ink | 298 / 76, 50744.07 147.66 × 32.06 | **228** / 76, 24.07 147.66 × 32.06 | **388** / unchanged |
| `overline-sent` box | `16, 80` 358 × 16 | **288 × 16** | **448 × 16** |
| 4 `field-*` rows | `16, 100…268` 358 × 56 | **288 × 56** | **448 × 56** |
| row `label` box (fixed) / ink `Description` | `0, 8` 140 × 40 / 74.3 × 20.04 | `0, 8` 140 × 40 / 74.3 × 20.05 | unchanged |
| row `state` box (row-local x, w; right inset 48) | `150`, 160 | **`150`, 90** | **`150`, 250** |
| row `state` ink right end (frame) | 326 = 390 − 64 | **256 = 320 − 64** | **416 = 480 − 64** |
| row `switch-slot` (row-local → frame) | `314`, 44 → 330–374 | **`244`, 44 → 260–304** | **`404`, 44 → 420–464** |
| `Description` ink end → `state` ink start | 90.3 → 267.07 | **90.3 → 197.07** (gap 106.77) | 90.3 → 357.07 |

**Mechanism — Upload failed — retry and repair — phone (49 constraint pairs on 49 pre-existing nodes
/ 98 property writes + 2 `layoutChild` writes, 2 reparents, 1 new `card-actions` board).** Same card
anatomy as the three DSN-07 phones in `t_ddd3cf51` minus the footnote.

- **frame direct** — `background` `leftright`/`topbottom`; `sheet-shell` and `sheet-slot` were already
  `leftright`/`topbottom` from the shell card (direct histogram now 3 × `leftright/topbottom`).
- **`background` subtree (40 nodes, 80 property writes)** — `background` `leftright`/`topbottom`; its
  15 direct children (all `x 16`, 358 wide) `leftright`/`top` with the same 16 px inset,
  `action-disconnect` `leftright`/`bottom` (bottom inset 16). Nested: `status-text` `leftright`/`top`
  (box 342 → 272 → 432); the 4 `sync-*` rows' `label` `leftright`/`top` (right inset 98) and
  `toggle-hit` `right`/`top` (44 × 44); the 4 queue rows' `label` / `meta` `leftright`/`top` (right
  inset 128) and `cmp / sync-state-chip` `right`/`top` (120 × 24); `action-disconnect/label`
  `leftright`/`topbottom`; the 3 `seg-athlete/opt-*/Text` `leftright`/`top` (the `opt-*` copies keep
  their `fill`).
- **sheet card (9 pre-existing nodes, 18 property writes + 1 new board)** — `title`, `body`,
  `rule-top`, `rule-bottom` `leftright`/`top`; `row-value-1…3` `right`/`top` (inset 16);
  `row-label-1…3` stay `left`/`top`; the two buttons wrapped in a new transparent **`card-actions`**
  flex row (`16, 214`, 326 × 44, `fills = []`, `strokes = []`, `clipContent = false`, `dir row`,
  `columnGap 8`, padding 0, `alignItems start`, `justifyContent start`, `leftright`/`top`), both
  buttons `fill`/`fix`, both `label`s `leftright`/`top` (2 reparents).

Upload failed — phone `background` + shell (390 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame / `background` / `sheet-shell` / `sheet-slot` | 390 × 844 | **320 × 844** | **480 × 844** |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| `status` / `status-text` box w / ink | `16, 80` 358 × 56 / 342 / 218.8 × 16.84 | **288 × 56 / 272** | **448 × 56 / 432** |
| `over-sync`, `overline-queue`, `overline-athlete` box w | 358 | **288** | **448** |
| `sync-*` rows (4) | `16, 184…352` 358 × 56 | **288 × 56** | **448 × 56** |
| sync `label` box w / `toggle-hit` frame x | 260 / 330–374 | **190 / 260–304** | **350 / 420–464** |
| queue rows (4) | `16, 490…622` 358 × 44 | **288 × 44** | **448 × 44** |
| queue `label` / `meta` box w / chip frame x | 230 / 254–374 | **160 / 184–304** | **320 / 344–464** |
| `action-disconnect` / `label` | `16, 772` 358 × 56 / 358 | **288 × 56 / 288** (ink 65.47–254.53 centred) | **448 × 56 / 448** (ink 145.47–334.53) |
| `seg-athlete` / `opt-1…3` w | 358 × 40 / 119.33 | **288 × 40 / 96** | **448 × 40 / 149.33** |
| `opt-*/Text` boxes | 119 / 119 / 120 | **95.67 / 95.67 / 96.67** | **149 / 149 / 150** |

Sheet card (`sheet-slot` flex-centred card `min(frameW − 32, 406)`, height fixed by the card):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| card (`sheet`) | `16, 263.999` 358 × 316 | **`16, 263.97` 288 × 316** | **`37, 263.97` 406 × 316** |
| `title`, `body`, `rule-top`, `rule-bottom` box w | 326 | **256** | **374** |
| `body` ink | 320.61 × 34.83 (2 lines) | **248.94 × 52.83 (3 lines)**, y 307.78…360.61 | **368.44 × 34.83 (2 lines)** |
| row `label` x, w / `value` x, w (inset 16) | 32, 200 / 168, 190 | 32, 200 / **98**, 190 | 53, 200 / **237**, 190 |
| `card-actions` / buttons w | `32, 478` 326 × 44 / 159 + 8 + 159 | **256 × 44 / 124 + 8 + 124** | **374 × 44 / 183 + 8 + 183** |
| button `label` box w / ink | 159 / 56.86 and 36.46 centred | **124** / centred | **183** / centred |

**Drawn-size read-back.** Baseline snapshot before the first write (39 / 99 nodes: page box +
`textBounds` ink + characters + visibility + constraints, stored by id under `t_7822eb6c_base`),
diffed by id in a later call after the writes and again after clone cleanup: **0 geometry diffs,
0 ink diffs, 0 text / visibility diffs** on both frames; 14 / 49 constraint pairs differ; Field
mapping stays 39 nodes, Upload failed 100 nodes (1 new `card-actions`, 0 missing). Frames unchanged
(`0, 50720` 390 × 340; `0, 51084` 390 × 844), direct children 6 / 3, both `flex = null`; direct
histograms 6 `leftright/top` and 3 `leftright/topbottom`.

**Off-canvas clones — `320 × 340`, `480 × 340` (Field mapping), `320 × 844`, `480 × 844` (Upload
failed), created after the final writes at x 20000…21500, y 90000, measured in calls separate from
creation and from the write, then deleted** (`TMP-FMS-320/480`, `TMP-UF-320/480`):

| frame | nodes | visible box outside frame | hidden box outside | ink outside frame | box out of parent (visible) | ink out of parent | ink pairs | wraps |
|---|---|---|---|---|---|---|---|---|
| Field mapping — Strava @320 | 39 | 0 | 2 | 0 | 0 | 1 | 0 | 0 |
| Field mapping — Strava @480 | 39 | 0 | 0 | 0 | 0 | 1 | 0 | 0 |
| Upload failed — retry and repair @320 | 100 | 0 | 1 | 0 | 1 | 1 | 4 | 1 (`body` 2 → 3 lines) |
| Upload failed — retry and repair @480 | 100 | 0 | 0 | 0 | 1 | 1 | 3 | 0 (`body` stays 2 lines, ink w 320.61 → 368.44) |

- **Box out of parent (visible) 1 on Upload failed** is pre-existing: `seg-athlete/opt-3/Text`
  96.67 in 96 (480: 150 in 149.33; drawn 120 in 119.33). Field mapping has 0.
- **Ink out of parent 1 on every clone** is pre-existing `cmp / screen-header-phone` `title` ink
  32.06 in its 30-high `title-block` (same count at drawn size).
- **Hidden box out of frame — Field mapping @320: 2** = the hidden `action-slot` + `action-icon`
  of the header copy (`left` constraint keeps x 330, 44 wide, past 320; inside at 480; paints
  nothing). **Upload failed @320: 1** = the hidden nested `sheet` of `sheet-shell` (hidden-not-removed
  from the shell card, keeps its 390-wide body; paints nothing). 0 at 480.
- **Ink pairs — Upload failed 4 @320 / 3 @480 are all `background × sheet`** (background text under
  the 40 % scrim and opaque card), 0 within `background` and 0 within the card; Field mapping 0.
- **Followed nodes:** Field mapping 26 of 39 at both widths (the 13 unchanged: header back-block /
  back / glyph, hidden action-slot / action-icon, 4 fixed 140-wide labels, 4 hidden 1 × 1 metas).
  Upload failed 87 of 100 @320 and 90 of 100 @480 (all wrapper-subtree nodes shrink with the card).

**Findings (left open, not created here).**

- **`Upload failed` `body` wraps to 3 lines at 320:** ink 320.61 × 34.83 → **248.94 × 52.83** in its
  fixed 52-high box (inside card, 0 ink pairs; card height 316 absorbs it); at 480 it returns to 2
  lines (368.44 × 34.83). Same class as the Conflict body wrap in `t_ddd3cf51`.
- **Field mapping `cmp / toggle-row` copies override the master:** `label` `left` and `state`
  `leftright` are per-copy overrides on these four rows (the laptop master stays `label` `leftright`,
  `state` `right` — read back untouched). A 140-wide label left is what keeps `Description` (74.3)
  and `Sport type` (67.83) un-wrapped at 320.
- **Hidden header `action-slot` sits outside a 320 Field mapping frame** (x 330, 44 wide, hidden —
  the same hidden slot the master carries; paints nothing).
- **Pre-existing overhangs unchanged:** `seg-athlete/opt-3/Text` 0.67 px wider than its opt
  (1 px at 480); header-phone `title` ink 32.06 in the 30-high block; hidden nested `sheet` of
  `sheet-shell` overhangs a 320 frame by 54 px (paints nothing).
- **Masters untouched.** `cmp / screen-header-phone`, `cmp / toggle-row`, `cmp / sync-state-chip`,
  `seg-athlete` `opt-*` copies, `cmp / sheet-shell` and the hidden nested `cmp / sheet` carry no edit;
  all constraint writes are per-frame / per-copy overrides (read back on the clones). No component
  instance was detyped; the two card buttons are hand-built boards and kept their interactions
  through the reparent (page 625, 0 dangling).

**Traps this pass measured.**

- **`flex.justifyItems = null` throws `Value not valid. Code: :justifyItems` and aborts the rest of
  the call** — earlier statements in the same call had already applied (`card-actions` existed and
  the buttons sat at the card origin because the script had addressed `card.appendChild` instead of
  `wrapper.appendChild`). Re-read the card before continuing; the wrapper's flex config (row,
  gap 8, padding 0) was already in place, and only the child reparent + `layoutChild` sizing were
  missing.
- **`addFlexLayout()` on an empty board keeps its size and flex defaults** (`alignItems start`,
  `justifyContent start`, `justifyItems null`), and `layoutChild.horizontalSizing = 'fill'` sticks
  when no `resize()` follows on the child (buttons read 159 + 8 + 159 → 124 + 8 + 124 / 183 + 8 + 183).
- **A phone copy of a laptop-width master keeps its own boxes:** the `toggle-row` master is 1152
  wide with a 1000-wide label, the frame copies 358 with a 140-wide label — constraint writes on the
  copy's children are overrides and do not move the master.

**Cleanup.** Clones `TMP-FMS-320`, `TMP-FMS-480`, `TMP-UF-320`, `TMP-UF-480` removed; page back to
**170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a
later call: 39 / 100 nodes, 0 geometry / 0 ink / 0 text-visibility diffs, frames unchanged (`390 ×
340` at `0, 50720`; `390 × 844` at `0, 51084`), direct children 6 / 3; no export files written to
`docs/penpot/exports`.

### DSN-06 · Duplicate ride (laptop) · Merged ride (laptop) · No rides match (phone) · Ride actions (phone) — frame-level + nested constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_aebfe7ad`. File `V01.1`, page `Page 1`; the four DSN-06 frames, **all four read `flex = null`
with every direct child `left`/`top` when opened**, so none was skipped. Page **170 roots**,
**0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**; no export; no master edited. Every write was read back in a later call; every frame
was measured on off-canvas clones created after the final writes, and the clones were deleted before
the closing read-back.

**Mechanism.**

- **Laptops (`Duplicate ride`, `Merged ride`)** stay layout-less, on constraints. Shell:
  `cmp / screen-header` `leftright` + its `bottom-rule` `leftright` (instance override);
  `cmp / nav-rail` and `nav-edge` `topbottom` (240 fixed, bottom inset 0); the content column
  `leftright` at the 264/24 insets. `Duplicate ride` adds `filters` **`right`** (inset 80, so the row
  keeps its right edge on the header `title-block`'s right edge: 1360 / 1200 / 944), the hand-built
  `history-table` with **`scale`** columns (the L12 rule) and one small transparent
  **`sync-dot-slot`** (16 × 6, `scale`) per row so the 6 × 6 dot stays round and proportionally
  placed; `scrim` `leftright` + `topbottom`; `cmp / dialog — form` and the frame-level `dialog-body`
  both **`center` / `top`** — the 406-wide card re-centres (`(W − 406) / 2` = 517 / 437 / 309) and
  the 358 body keeps the same centre and the 24 px card inset (541 / 461 / 333). `Merged ride` adds
  the **`plot` box** (`64, 35`, 1032 × 458, `leftright` insets 64 / 56), 25 shapes reparented into it
  (9 `grid-*` `leftright`, 16 data shapes `scale`), 6 transparent **`xlabel-slot-*`** (100 × 14,
  `scale`) each holding one x-label (`center`, slot-local `26, 0`), `hrtick-60…200` and `axis-hr-unit`
  `right` (inset 0), and `leftright` on `facts`/`devices`/`snapshot`/`sources` — the L11 chart anatomy
  with the same numbers.
- **Phones (`No rides match`, `Ride actions`)** sit on the 16 px column: `cmp / screen-header-phone`,
  `filters`, `month`, rows, dividers `leftright`; `menu` `right` (inset 16); `tab-bar` `leftright` +
  `bottom` (16 px inset, proven on the 927-high clones), `bar-rule` `leftright`, the four tabs
  `scale`, each tab's `icon` `center` and `label` `leftright` (the 13 History rules). **`filters` is
  a flex row** — `columnGap 58`, `justifyContent space-between`, `alignItems start`, `cmp / segmented`
  `layoutChild` `fill` + `maxWidth 176`, `chip-hit` `fix` + constraint `right`, both option `Text`
  children `leftright` — the rule 13 History already recorded for these three DSN-06 phone frames.
  `No rides match`: `clear` `right` (inset 32); `cmp / empty-state` `leftright` with `title`, `body`,
  `action`, `action-label` `leftright` and the `icon` group `center` (per-copy overrides). `Ride
  actions`: `scrim` `leftright` + `topbottom`; the hand-built `sheet` `leftright` + `bottom`
  (0 inset, 152 high); inside it `grabber` `center` / `top`, `title`/`sub`/`rule`/
  `cmp / pref-row-phone` `leftright` / `top`, `close` `right` / `top` (inset 16), `home-indicator`
  `center` / `bottom` (inset 12); each of the 5 rows `leftright` with `sync-dot` `right` (inset 108)
  and `sync-state` `right` (inset 14, 88 × 16 box kept) as on 13 History.

**Writes.**

| frame | writes | nodes | new boards | reparents |
|---|---|---|---|---|
| `DSN-06 · Duplicate ride — laptop` | **136 constraint property writes on 69 nodes** (63 pre-existing + 6 new slots) | 168 incl. frame (162 + 6) | 6 × `sync-dot-slot` | 6 (`sync-dot` into slot) |
| `DSN-06 · Merged ride — laptop` | **96 constraint property writes on 49 nodes** (42 pre-existing + 7 new boards) | 111 incl. frame (104 + 7) | `plot` + 6 × `xlabel-slot-*` | 31 (25 into `plot`, 6 labels into slots) |
| `DSN-06 · No rides match — phone` | **54 constraint property writes on 27 nodes** + `filters` flex row (1 flex config + 6 `layoutChild`/`chip-hit` writes) | 55 incl. frame | 0 | 0 |
| `DSN-06 · Ride actions — phone` | **96 constraint property writes on 48 nodes** + `filters` flex row (1 flex config + 6 `layoutChild`/`chip-hit` writes) | 91 incl. frame | 0 | 0 |

No drawn node resized; no master edited; 0 interactions added. Instance roots: Duplicate ride 3
(`cmp / screen-header`, `cmp / nav-rail`, `cmp / dialog — form`), Merged ride 2 (header, rail),
No rides match 3 (header-phone, menu, empty-state), Ride actions 2 (header-phone, menu).

**`DSN-06 · Duplicate ride — laptop`** — `438, 24876` **1440 × 900**, `flex = null`, 7 direct
children (direct histogram: `leftright/top` 2, `right/top` 1, `left/topbottom` 1,
`leftright/topbottom` 1, `center/top` 2).

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (instance override) | `0, 63` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `title-block` w (at x 280) / `menu-slot` x | 1080 / 1376 | **920 / 1216** | **664 / 960** |
| `filters` x / w / right edge (inset 80) | 972 / 388 / 1360 | **812 / 388 / 1200** | **556 / 388 / 944** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `history-table` | `264, 104` 1152 × 376 | **992** × 376 | **736** × 376 |
| `table-header` / `row-1…6` / `div-0…4` | 1152 × 40 / 1152 × 56 / 1152 × 1 | **992** | **736** |
| `col-date` / `cell-0` | `264` w 160 | `264` w **137.78** | `264` w **102.22** |
| `col-workout` / `cell-1` | `424` w 360 | `401.78` w **310** | `366.22` w **230** |
| `col-dur` / `cell-2` | `784` w 160 | `711.78` w **137.78** | `596.22` w **102.22** |
| `col-avgw` / `cell-3` | `944` w 140 | `849.56` w **120.56** | `698.44` w **89.44** |
| `col-work` / `cell-work` | `1084` w 140 | `970.11` w **120.56** | `787.89` w **89.44** |
| `col-sync` / `cell-sync` | `1240` w 176 | `1104.44` w **151.56** | `887.56` w **112.44** |
| `sync-dot-slot` (row-local 960, 25) | `1224` w 16 | **`1090.67` w 13.78** | **`877.33` w 10.22** |
| `sync-dot` | `1224, 169` 6 × 6 | `1090.67, 169` **6 × 6** | `877.33, 169` **6 × 6** |
| `scrim` | `0, 0` 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `cmp / dialog — form` (`center`/`top`) | `517, 313` 406 × 274 | **`437`**, 313 406 × 274 | **`309`**, 313 406 × 274 |
| `dialog-body` (`center`/`top`) | `541, 363` 358 × 136 | **`461`**, 363 | **`333`**, 363 |

At every width the table ends at `frame − 24` (1416 / 1256 / 1000) and header and row column edges
coincide (`264 / 366.22 / 596.22 / 698.44 / 787.89 / 887.56` at 1024 — `col-sync` = `cell-sync`, the
dot sits 10 → 7.78 → 4.23 px left of the text). Ink at 1024: date 64.33 in 102.22, workout 112.99 in
230, dur 38.74 in 102.22, sync 39.42 in 112.44 (header `SYNC` 27.18) — 0 wraps.

**`DSN-06 · Merged ride — laptop`** — `438, 25824` **1440 × 900**, `flex = null`, 7 direct children
(6 `leftright/top` + rail `left/topbottom`).

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280** | **1024** |
| `title-block` w (at x 324) / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `chart` | `264, 104` 1152 × 520 | **992** × 520 | **736** × 520 |
| `plot` (chart-local 64, 35) | 1032 × 458 | **872** × 458 | **616** × 458 |
| `grid-0…400` (plot-local) | `0, y` 1032 × 1 | **872 × 1** | **616 × 1** |
| `block-fill-1` / `block-fill-7` w | 206 / 83 | **174.06 / 70.13** | **122.96 / 49.54** |
| `block-fill-7` x (plot-local) | 949 | **801.87** | **566.46** |
| `trace-power` / `trace-hr` | 1032 × 432 | **872 × 432** | **616 × 432** |
| `plan-profile` | `0, 212.76` 1030.92 × 92.88 | **871.09** | **615.36** |
| `xlabel-slot-0` / `slot-5` (plot-local) | `-50` / `982`, 444, 100 × 14 | **`-42.25` / `829.75`** 84.5 × 14 | **`-29.84` / `586.16`** 59.69 × 14 |
| `xlabel-0…5` slot centres (frame x) | 328 · 534 · 741 · 947.2 · 1153.6 · 1360 | **328 · 502.06 · 676.97 · 851.2 · 1025.6 · 1200** | **328 · 450.96 · 574.52 · 697.6 · 820.8 · 944** |
| `hrtick-60…200` / `axis-hr-unit` x (frame) | 1368 / 1306 | **1208 / 1146** | **952 / 890** |
| `hrtick` + `axis-hr-unit` ink right edge | 1416 | **1256** | **1000** |
| `facts` / `devices` / `snapshot` / `sources` box w | 1152 | **992** | **736** |
| body inks (facts / devices / snapshot / sources) | 455.86 / 359.34 / 501.88 / 594.54 | unchanged | unchanged (one line, 141.46 slack on `sources`) |

Plot right edge stays `chart − 56`, HR ink flush with the content edge, x-label centres on the scaled
time marks (`328 → 944` at 1024); min x-label ink gap 98.50 px at 1024 (chart-law floor 48).

**`DSN-06 · No rides match — phone`** — `0, 26644` **390 × 844**, `flex = null`, 7 direct children
(4 `leftright/top`, 2 `right/top` [`menu`, `clear`], 1 `leftright/bottom` [`tab-bar`]). 35 rel-box
nodes follow at 320, 30 at 480, 35 at the 927 height proof.

| block | 390 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` / `title-block` / `action-slot` x | 358 / 290 / 314 | **288 / 220 / 244** (frame 260) | **448 / 380 / 404** (frame 420) |
| `menu` | `330, 18` 44 × 44 | **260**, 18 | **420**, 18 |
| `filters` | `16, 72` 358 × 40 | **288** × 40 | **448** × 40 |
| `cmp / segmented` (filters-local, options) | 0, 176; 88 / 88 | **0, 106; 53 / 53** | **0, 176; 88 / 88** |
| `30 days` / `All` ink x (frame) | 38.93–81.07 · 140.85–155.15 | **21.43–63.57 · 88.35–102.65** (5.43 slack) | **38.93–81.07 · 140.85–155.15** |
| `chip-hit` (filters-local → frame) | 234–358 | **148–288** (frame 164–304) | **324–448** (frame 340–464) |
| gap segmented → chip | 58 | 58 | **148** |
| `month` / `clear` box w, `clear` ink right | 358 / 68, 358 | **288 / 68, 288** | **448 / 68, 448** |
| `cmp / empty-state` / `title` / `body` / `action` / `action-label` w | 358 each | **288** each | **448** each |
| `empty-state/icon` x (24 × 24, `center`) | 183 | **148** | **228** |
| `body` ink | 217.6 × 16.84 | unchanged, one line | unchanged |
| `tab-bar` | `16, 772` 358 × 56 | **288** × 56 | **448** × 56 |
| 4 tabs (frame x, w) | 16 / 105.5 / 195 / 284.5, 89.5 | **16 / 88 / 160 / 232, 72** | **16 / 128 / 240 / 352, 112** |
| tab `icon` x (tab-local) / centre = tab centre | 34.75 / 0.00 | **26 / 0.00** | **46 / 0.00** |
| tab `label` box w / ink centre − tab centre | 71.6 / 0.00 | **54.1 / +0.05** | **94.1 / +0.05** |

Height proof `320 × 927`: `tab-bar` `16, 855` 288 × 56 → bottom inset 16; header, filters, month,
`menu` keep their y.

**`DSN-06 · Ride actions — phone`** — `0, 27512` **390 × 844**, `flex = null`, 16 direct children
(12 `leftright/top`, `menu` `right/top`, `tab-bar` + `sheet` `leftright/bottom`, `scrim`
`leftright/topbottom`). 58 rel-box nodes follow at 320 and 927H, 53 at 480.

| block | 390 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| header / `filters` / `month` w | 358 | **288** | **448** |
| `segmented` / options; `chip-hit` frame x | 176; 88 / 88; 250 | **106; 53 / 53; 180** | **176; 88 / 88; 340** |
| `menu` x | 330 | **260** | **420** |
| `row-ride-1…5` box w / y | 358 / 144 … 464 | **288**, same y | **448**, same y |
| row `sync-dot` x (frame) | 258 | **188** | **348** |
| row `sync-state` box x / ink right (frame) | 272 / 304.09 (row 3: 322) | **202 / 234.09 (252)** | **362 / 394.09 (412)** |
| row left ink max right (`duration`) | 128.33 | unchanged (never meets dot at 188) | unchanged |
| `divider-1…4` w | 358 | **288** | **448** |
| `scrim` | 390 × 844 | **320 × 844** | **480 × 844** |
| `sheet` | `0, 692` 390 × 152 | **320** × 152 | **480** × 152 |
| `grabber` / `home-indicator` x (centred) | 177 | **142** | **222** |
| `title` / `sub` / `rule` / `cmp / pref-row-phone` w | 300 / 358 / 358 / 358 | **230 / 288 / 288 / 288** | **390 / 448 / 448 / 448** |
| `close` x (w 38) | 336 | **266** | **426** |
| pref-row `label` / `value` box w / `chevron` x (frame) | 206 / 124 / 352 | **206 / 54 / 282** | **206 / 214 / 442** |
| pref-row `value` ink | 105.72 × 16.84 (1 line) | **50.96 × 48.84 (3 lines)** | 105.72 × 16.84 (1 line) |
| `tab-bar` | `16, 772` 358 × 56 | **288** × 56 | **448** × 56 |
| tabs w / icon x / label w | 89.5 / 34.75 / 71.6 | **72 / 26 / 54.1** | **112 / 46 / 94.1** |

Height proof `320 × 927`: `tab-bar` `16, 855`, `sheet` `0, 775` 320 × 152 (bottom-anchored, sheet
covers the tab bar as at 844), `home-indicator` `142, 911`, `close`/`grabber` keep their sheet-local y,
rows and header keep their y.

**Off-canvas clones** — `TMP-D6D-1280/1024/1100H`, `TMP-D6M-1280/1024/1100H`,
`TMP-D6N-320/480/927H`, `TMP-D6R-320/480/927H`, created after the final writes at x 6000…9200,
y 90000…93000, measured in calls separate from creation and from the write, then deleted:

| clone | nodes | box out frame vis/all | box out parent vis/all | ink out frame | ink out parent | ink pairs | wraps |
|---|---|---|---|---|---|---|---|
| Duplicate ride @1280 | 167 | 0 / 0 | 6 / 6 | 0 | 5 | 10 (occluded) | 0 |
| Duplicate ride @1024 | 167 | 0 / 0 | 6 / 6 | 0 | 5 | 12 (occluded) | 0 |
| Duplicate ride @1440×1100 | 167 | 0 / 0 | 6 / 6 | 0 | 5 | 6 | 0 |
| Merged ride @1280 | 110 | 0 / 1 | 2 / 3 | 0 | 9 | 0 | 0 |
| Merged ride @1024 | 110 | 0 / 1 | 2 / 3 | 0 | 9 | 0 | 0 |
| Merged ride @1440×1100 | 110 | 0 / 0 | 2 / 2 | 0 | 9 | 0 | 0 |
| No rides match @320 | 54 | 0 / 0 | 0 / 1 | 0 | 4 | 4 | 0 |
| No rides match @480 | 54 | 0 / 0 | 0 / 1 | 0 | 4 | 4 | 0 |
| No rides match @320×927 | 54 | 0 / 0 | 0 / 1 | 0 | 4 | 4 | 0 |
| Ride actions @320 | 90 | 0 / 0 | 0 / 1 | 0 | 5 | 7 | 1 (`value` 1 → 3 lines) |
| Ride actions @480 | 90 | 0 / 0 | 0 / 1 | 0 | 4 | 7 | 0 |
| Ride actions @320×927 | 90 | 0 / 0 | 0 / 1 | 0 | 5 | 7 | 1 |

- **Duplicate ride box-out-of-parent 6 (visible)** is the dialog master's own drawing: the five
  button `label` boxes (y 0.8 offset, 48 in a 48-high button, also inside hidden `void-*` rows) and
  `body/void-fmt/opt-3/Text` (120 in a 119.33 option, hidden) — the same 6 at 1440, boxes unchanged.
  **Ink-out-of-parent 5** = the three `rail-device-*` texts (ink 14.25 in 14-high boxes) + dialog
  `head/title` (24.04 in 24) + `dialog-body/reason` (14.24 in 14), all pre-existing and unchanged.
- **Merged ride**: vis-out-of-parent 2 = `xlabel-slot-0` and `xlabel-slot-5` overhanging the plot
  horizontally (transparent, inside the chart — slot-0 frame x 278 / 285.75 / 298.16 at 1440 / 1280 /
  1024; slot-5 right edge 1410 / 1242.25 / 973.85 ≤ content edge 1416 / 1256 / 1000), as on L11; the
  third (hidden) is the hidden header `subtitle`.
  Box out of frame (hidden) 1 at 1280/1024 = the same hidden `subtitle` (1036-wide box inside the
  876/620 `title-block`; paints nothing). Ink-out-of-parent 9 = 3 rail texts + the 6 x-labels
  (14.24 ink in the 14-high box, 0.22 overshoot, clip-free slots) — identical at every width.
- **Phones**: the 1 hidden box out of parent on all six phone clones and both sources is the hidden
  header `subtitle` (290 wide, 16 high at parent y 46 in the 30-high `title-block`, 7 px overhang).
  Ink-out-of-parent 4 on No rides match = header `title` ink 32.06 in the 30-high block + 3 tab
  glyph inks (20.72 in 20); Ride actions 4 at 480, 5 at 320/927H (the wrapped pref-row `value`).
- **`Duplicate ride` ink pairs** at 1280/1024 are all `history-table` cell ink × `dialog` /
  `dialog-body` text — the opaque `scrim` + dialog cover them. The 1440 source has 6 same-class pairs
  inside the dialog (hidden `void-fmt` option Texts × `dialog-body` lines, hidden `void-row-*`
  button labels × the visible labels).
- **`sync-dot-slot`** exists only because `scale` directly on the 6 × 6 ellipse would leave it
  6 × 3.83 at 1024. With the aligned header column (`col-sync` = `cell-sync`) the dot rides on the
  wrapper's scaled left edge (`960 × factor`), so the dot→text gap shrinks 10 → 7.78 → 4.23 px and
  the dot stays 6 × 6 at every width.
- **Dialogs**: `cmp / dialog — form` is a library instance (its `head`/`body`/`rule`/`actions` are
  flex children; body slot hidden) and stays 406 × 274; the frame-level `dialog-body` (358 × 136) is
  drawn over the hidden body slot and only needs the same `center`/`top`, so `461 = 437 + 24` and
  `333 = 309 + 24` hold the card inset at both widths.

**Findings (left open, not created here).**

- **`Ride actions` `pref-row-phone` value wraps 1 → 3 lines at 320**: ink 105.72 × 16.84 →
  **50.96 × 48.84** in the 54-wide box (124 → 54 → 214), 0.84 px over the 48-high row, 0 ink pairs;
  back to 1 line at 480. Same class as Data & privacy (4 of 6), Heart-rate zones, Permissions (3 of
  5) — the `pref-row-phone` rule (`label` 206 `left`, `value` `leftright` 28 inset, `chevron` `right`).
- **Hidden header `subtitle` cannot follow** on the phones (stays 290 wide, overhangs the 220-wide
  `title-block` at 320) nor on Merged ride (stays 1036, overhangs the frame at 1280/1024) — hidden,
  paints nothing; same class as L04 / L11.
- **Duplicate ride hidden `back` + `chevron` stay at x 264** (flex child chain of the header, as on
  L01 / L06 / L07 / L08 / L12).
- **`tab-bar` glyph ink over its own label ink** (3 pairs, identical at every width — pre-existing
  glyph metric, same as the 13 History clone triple); on `Ride actions` the opaque `sheet` covers the
  tab bar, so the 3 tab × sheet ink pairs and the drawn tab-bar/tab-bar pairs are not visible (the
  clones show 7 pairs vs 9 at the source, none new).
- **`Merged ride` `chart` is hand-built** (50 hand-placed shapes on the frame, not a `chart-panel`
  or `chart-frame` instance), as §7 records for every chart; `plot` and the six slots are frame-local
  transparent wrappers, not master adoption.
- **Masters untouched.** `cmp / screen-header`, `cmp / screen-header-phone`, `cmp / nav-rail`,
  `cmp / dialog — form`, `cmp / empty-state`, `cmp / pref-row-phone`, `cmp / segmented`, `cmp / menu`,
  `cmp / interval-chip` read back pristine (`bottom-rule`/`nav-edge`/`title` there stay `left`/
  `leftright` as before); all writes on instance children are per-copy overrides.

**Drawn-size read-back.** Baseline snapshot of all four frames before the first write (162 / 104 /
55 / 91 nodes by id: box + `textBounds` ink + characters + visibility + constraints), diffed in later
calls after the writes and again after clone cleanup: **0 ink diffs, 0 text/visibility diffs** on all
four frames; the only geometry diffs are the **37 reparented nodes** (6 `sync-dot` at row-local `0, 0` in
their slots; 25 plot shapes and 6 x-labels by the plot/slot offsets) whose frame-absolute boxes are
unchanged — `row-1/sync-dot-slot/sync-dot` at `1662, 25045` 6 × 6 (`438+264+960`,
`24876+104+40+25`), `chart/plot/block-fill-1` `766, 26268.64`, `trace-power` `766, 25963`
1032 × 432, `plan-profile` `766, 26175.76`, `grid-0` `766, 26395`, `xlabel-0:00` `742, 26407`,
`xlabel-50:00` `1774, 26407`. Constraint values changed on 63 / 42 / 28 / 49 pre-existing nodes;
frames unchanged (`1440 × 900` at `438, 24876` and `438, 25824`; `390 × 844` at `0, 26644` and
`0, 27512`), `flex = null`, direct children 7 / 7 / 7 / 16; no drawn node resized, 0 interactions
added, 0 dangling.

**Cleanup.** Clones `TMP-D6D-1280`, `TMP-D6D-1024`, `TMP-D6D-1100H`, `TMP-D6M-1280`, `TMP-D6M-1024`,
`TMP-D6M-1100H`, `TMP-D6N-320`, `TMP-D6N-480`, `TMP-D6N-927H`, `TMP-D6R-320`, `TMP-D6R-480`,
`TMP-D6R-927H` removed; page back to **170 roots**, **0 `TMP-`**, **625 interactions** (506 / 85 /
34), **0 dangling**; source re-read in a later call: 168 / 111 / 55 / 91 nodes incl. frame, 0 ink /
0 text-visibility diffs, frames unchanged; no export files written to `docs/penpot/exports`.

### DSN-06 · Rides filtered — phone — frame-level + nested constraints, 320 and 480 measured — 2026-12-15

Card `t_3e406248`. File `V01.1`, page `Page 1`; root `DSN-06 · Rides filtered — phone` at `0, 28380`,
**390 × 844**, `flex = null`, 12 direct children (all `left`/`top` when opened, so not skipped). Page
**170 roots**, **0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**; no export; no master edited. Every write read back in a later call; the frame was
measured on off-canvas clones created after the final writes and the clones were deleted before the
closing read-back. 70 nodes incl. frame (69 descendants; 66 visible, 3 own-hidden: `back-block`,
`subtitle`, `action-icon`), 29 visible text layers, 37 visible painted shapes, **4 component-instance
roots** (`cmp / screen-header-phone`, `menu`, `cmp / segmented`, `cmp / interval-chip`; 2 of them direct
frame children).

**Mechanism.**

- The frame stays layout-less; 12 direct children: `cmp / screen-header-phone`, `filters`, `month`,
  `row-ride-1…3`, `divider-1…3` **`leftright`/`top`** (16 px insets, right inset 16 kept); `menu`
  **`right`** (inset 16); `clear` **`right`** (inset 32); `tab-bar` **`leftright` + `bottom`** (16 px
  inset, proven at 927H). Direct histogram `leftright/top` 9, `right/top` 2, `leftright/bottom` 1.
- **Rows (`row-ride-1…3`, 358 × 72):** `when`, `duration` stay `left`; `workout` **`leftright`** (box
  drawn 300 wide, right inset 44 — see the finding below; 230 at 320, 390 at 480, ink 30–110.56
  unchanged); `sync-dot` **`right`** (inset 108), `sync-state` **`right`** (inset 14, 88 × 16 box
  kept), `chevron` **`right`** (inset 0, flush to the row edge) — the 13 History rule.
- **`tab-bar` (358 × 56):** `bar-rule` **`leftright`**; `tab-home`, `tab-workouts`, `tab-ride`,
  `tab-history` **`scale`**; each tab's `icon` **`center`** (20 × 20 box kept) and `label`
  **`leftright`** (right inset 8.95 kept); `tab-history/icon` children (`ring`, `hand-h`, `hand-v`)
  stay `left`. The tab boxes were already re-centred (icon local `34.75`, label local `8.95`), so the
  same constraints hold the content on the tab centre.
- **`filters` is a flex row** — `columnGap 58`, `justifyContent space-between`, `alignItems start`,
  paddings 0; `cmp / segmented` `layoutChild.horizontalSizing = fill`, `verticalSizing = fix`,
  **`maxWidth 176`**; `chip-hit` `fix`/`fix` + constraint **`right`**; both option `Text` children
  **`leftright`** (per-copy overrides on the `segmented` instance, as on 13 History and No rides
  match). At 390 the row is 176 + 58 + 124 (`chip-hit` 124 wide, not 140) = 358. The elastic
  control absorbs the below-390 deficit: 176 at 390 and 480, **106** at 320 (`53` per option — `30
  days` ink 42.14 leaves 5.43 px slack each side); `space-between` puts the free width at 480 into
  the gap (58 → 148) so the chip stays on the 16 px inset.
- **Header instance** `leftright`; its `title-block` is already `fill`/`fix` and `title`/`subtitle`
  already `leftright`/`top`, `action-slot` `fix` — no nested write, `title-block` is 290 → 220 → 380
  by itself (`action-icon` hidden, `subtitle` hidden).

**Writes.** **41 constraint property writes on 40 nodes** (12 direct: 11 horizontal + `tab-bar`
`constraintsVertical = bottom` = 13 writes; 12 row-child writes on 12 nodes: 9 `right` + 3 `workout`
`leftright`; 13 `tab-bar`-nested writes on 13 nodes; `chip-hit` `right`; 2 option `Text` `leftright`),
plus the `filters` flex row (1 flex config, child order restored after `addFlexLayout`, 5
`layoutChild` writes). 0 new boards, 0 reparents, no `resize`, no master edit. Nodes 70 incl. frame
(69 descendants, unchanged before/after). Masters read back after the pass, untouched:
`screen-header-phone` (`title-block`/`action-slot`/`back-block` `left`/`top`, `title`/`subtitle`
`leftright`), `menu` dots `left`/`top`, `segmented` options `left`/`null` with `Text` children `null`,
`interval-chip` `bg`/`label` `left`/`top`. All writes on instance children (`segmented` option
`Text`s) are per-copy overrides.

| block | 390 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame | 390 × 844 | 320 × 844 | 480 × 844 |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288** × 48 | `16, 16` **448** × 48 |
| `title-block` (header-local) | `16, 9` 290 × 30 | `16, 9` **220** × 30 | `16, 9` **380** × 30 |
| `action-slot` (header-local → frame) | 314 → 330–374 | **244** → 260–304 | **404** → 420–464 |
| `menu` | `330, 18` 44 × 44 | **260, 18** | **420, 18** |
| `filters` | `16, 72` 358 × 40 | **288** × 40 | **448** × 40 |
| `cmp / segmented` (filters-local → frame, w; options) | 0 → 16–192, 176; 88 / 88 | **0 → 16–122, 106; 53 / 53** | **0 → 16–192, 176; 88 / 88** |
| option `Text` box (filters-local → frame) | 0 → 16–104 · 104 → 104–192, 88 each | **0 → 16–69 · 53 → 69–122, 53 each** | **0 → 16–104 · 104 → 104–192, 88 each** |
| seg inks (frame x) `30 days` · `All` | 38.93–81.07 · 140.85–155.15 | **21.43–63.57 · 88.35–102.65** (5.43 slack) | 38.93–81.07 · 140.85–155.15 |
| `chip-hit` (filters-local → frame, w) | 234 → 250–374, 124 | **164 → 180–304**, 124 | **324 → 340–464**, 124 |
| chip `label` ink (frame x) | 276.21–347.79 | **206.21–277.79** | **366.21–437.79** |
| gap segmented → chip | 58 | 58 | **148** |
| `month` / box w, ink | 358, 16–161.66 | **288**, unchanged | **448**, unchanged |
| `clear` box (frame x) / ink x | 290–358 / 321.97–358 | **220–288 / 251.97–288** | **380–448 / 411.97–448** |
| `row-ride-1…3` box (frame y) | `16, 144 / 224 / 304` 358 × 72 | **288**, same y | **448**, same y |
| row `sync-dot` (frame x) | `258, y` 8 × 8 | **188**, same y | **348**, same y |
| row `sync-state` box (frame x, w) / ink right | 272, 88 / 304.09 (row 3: 322) | **202, 88 / 234.09 (row 3: 252)** | **362, 88 / 394.09 (row 3: 412)** |
| row `chevron` box / ink (frame x) | 356–374 / 356–360.34 | **286–304 / 286–290.34** | **446–464 / 446–450.34** |
| row `workout` box (frame x, w) / ink | 30, 300 / 30–110.56 | **30, 230** / unchanged | **30, 390** / unchanged |
| row left ink max right (`duration`) | 128.33 | unchanged (never meets dot) | unchanged |
| `divider-1…3` | `16, 220 / 300 / 380` 358 × 1 | **288** | **448** |
| `tab-bar` | `16, 772` 358 × 56 | **288** × 56 | **448** × 56 |
| `bar-rule` (frame x) | 16–374, y 772 | **16–304** | **16–464** |
| 4 tabs (frame x, w) | 16 / 105.5 / 195 / 284.5, 89.5 | **16 / 88 / 160 / 232, 72** | **16 / 128 / 240 / 352, 112** |
| tab `icon` box (tab-local → frame) | 34.75 → 50.75–70.75 | **26 → 42–62** | **46 → 62–82** |
| tab `label` box (tab-local, w) | 8.95, 71.6 | 8.95, **54.1** | 8.95, **94.1** |
| tab label inks (frame x, Home / Workouts / Ride / History) | 46.6–74.3 · 127.98–171.92 · 229.13–249.77 · 312.35–345.55 | **38.1–65.8 · 101.98–145.92 · 185.63–206.27 · 251.35–284.55** | **58.1–85.8 · 161.98–205.92 · 285.63–306.27 · 391.35–424.55** |
| icon centre − tab centre / label ink centre − tab centre | 0.00 / −0.30 | **0.00 / −0.05** | **0.00 / −0.05** |

Height proof `320 × 927`: `tab-bar` **`16, 855`** 288 × 56 (855 + 56 = 911 → **bottom inset 16**),
`bar-rule` 288 at y 855, tabs/labels follow (label inks y 884.28), header `16, 16`, filters `16, 72`,
month `16, 120`, rows `16, 144 / 224 / 304`, dividers `220 / 300 / 380`, `menu` `260, 18`, `clear`
`220, 117` keep their y.

**Off-canvas clones** — `TMP-D6F-320`, `TMP-D6F-480`, `TMP-D6F-927H`, created after the final writes at
x 6000 / 6600 / 7200, y 28380, measured in calls separate from creation and from the write, then
deleted:

| clone | nodes | box out frame vis/all | box out parent vis/all | ink out frame | ink out parent | ink pairs | wraps |
|---|---|---|---|---|---|---|---|
| Rides filtered @320 | 70 | 0 / 0 | 0 / 1 | 0 | 4 | 4 | 0 |
| Rides filtered @480 | 70 | 0 / 0 | 0 / 1 | 0 | 4 | 4 | 0 |
| Rides filtered @320×927 | 70 | 0 / 0 | 0 / 1 | 0 | 4 | 4 | 0 |

- **Painted shapes outside the frame: 0** at every width (`37` visible painted shapes, `29` visible
  text layers, identical on source and clones).
- **Box out of parent (hidden) 1** on source and all clones = hidden header `subtitle` (box 16 high at
  title-block-local y 21 in the 30-high block → 7 px vertical overhang; its width follows `290 → 220 →
  380` because `subtitle` is already `leftright`; paints nothing).
- **Ink out of parent 4** = header `title` ink 32.06 in the 30-high `title-block` + the 3 tab glyph
  inks (`25.36` / `28.88` in 20-high boxes), identical four paths at 390 / 320 / 480 / 927H.
- **Ink pairs 4** at every width: the 3 tab glyph inks over their own label inks (glyph metric,
  pre-existing) + hidden `back-block/back/back-glyph` ink × `title` ink (`back-block` hidden, paints
  nothing). No visible pair is added or lost by the resize; no ink leaves the frame.
- **Wraps 0.** The only height delta against the source is `tab-home/icon/glyph` (25.36 → 34.84 on
  all three clones — the clone rasterises `⌂` taller; the 13 History note reports the same raster
  class); every real text keeps its line count and height.

**390 read-back.** Baseline snapshot of the 69 descendant nodes (box + `textBounds` ink + characters +
visibility + constraints) taken before the first write, diffed in later calls after the writes and
again after clone cleanup: **0 geometry diffs, 0 ink diffs, 0 text/visibility diffs**; 40 nodes carry
changed constraint values (41 writes). Frame stays `390.00001 × 843.99996` at `0, 28380`, `flex = null`,
12 direct children; `filters` reads `row`, `columnGap 58`, `space-between`, `start`, children
`cmp / segmented` `0, 0` 176 × 40 (`fill`, `maxWidth 176`) and `chip-hit` `234, 0` 124 × 40 (`fix`,
`right`); the two option `Text`s read 88 × 40 at `0, 0` and `leftright`.

**Findings (left open, not created here).**

- **`workout` box is drawn 300 wide on this frame (right inset 44) vs 270 (inset 74) on 13 History and
  Ride actions.** At 320 the 358-row becomes 288 and a `left`-anchored 300 box would overhang the row
  and the frame by 26 px (14 + 300 = 314 > 288; box only, ink 30–110.56 stays inside). Set
  **`leftright`** on the three `workout` texts: 230 at 320 / 390 at 480, ink unchanged, box-overhang
  gone. The siblings keep `left` because their 270-wide box fits (14 + 270 = 284 ≤ 288); their
  constraint rule is not changed here.
- **Hidden header `subtitle` box overhangs `title-block` vertically by 7 px** (title-block-local y 21,
  16 high, in a 30-high block) at every width; width follows 290 → 220 → 380 (`leftright`), hidden,
  paints nothing — same class as the other phone headers.
- **`tab-bar` glyph ink over its own label ink** (3 pairs, identical at every width — pre-existing
  glyph metric, as on 13 History / No rides match); `back-glyph` ink overlaps `title` ink but its
  parent `back-block` is hidden.
- **Pre-existing text-ink overshoots unchanged**: header `title` 32.06 in 30, 3 tab glyph inks in
  20-high boxes.
- **Masters untouched** (`screen-header-phone`, `menu`, `segmented`, `interval-chip` read back
  pristine; the `segmented` option `Text` `leftright` writes are per-copy overrides).

**Cleanup.** Clones `TMP-D6F-320`, `TMP-D6F-480`, `TMP-D6F-927H` removed; page back to **170 roots**,
**0 `TMP-`**, **625 interactions** (506 / 85 / 34; all 34 close-overlay actions carry no destination),
**0 dangling**; source re-read in a later call: 70 nodes incl. frame, 0 geometry / 0 ink / 0
text-visibility diffs, frame unchanged; no export files written to `docs/penpot/exports`.

### DSN-09 · Connection log (laptop + phone) · Diagnostics (laptop + phone) — frame-level + nested constraints, 1280/1024 and 320/480 measured — 2026-12-15

Card `t_5617a9a8`. File `V01.1`, page `Page 1`. Four root boards, all `frame.flex = null` with every
direct child `left`/`top` at first read (none already responsive, none skipped): `DSN-09 · Connection
log — laptop` (`438, 60324`, 1440 × 900, 144 nodes incl. frame, 24 direct), `DSN-09 · Connection log —
phone` (`0, 55680`, 390 × 844, 81, 15), `DSN-09 · Diagnostics — laptop` (`438, 61272`, 1440 × 900,
140 → **143** nodes after the column wrapper, 36 → **3** direct), `DSN-09 · Diagnostics — phone`
(`0, 56548`, 390 × 844, 60, 13). Page **170 roots**, **625 interactions** (506 navigate-to / 85
open-overlay / 34 close-overlay), **0 dangling**, **0 `TMP-`**; no export; no master edited.

**Mechanism.** **148 constraint property writes on 144 nodes** (20 / 48 / 60 / 20 — laptop Connection
log / phone Connection log / laptop Diagnostics / phone Diagnostics) plus **3 new boards**
(`diag-columns`, `col-left`, `col-right`), **34 reparents**, **4 `layoutChild` sizing writes** (2
nodes) and **1 flex config** on the wrapper — `Diagnostics — laptop` only; no `resize`, no layout
mode on any frame, no master edit. The four frames stay layout-less and take constraints alone:
chrome (`cmp / screen-header` `leftright`/`top` + `bottom-rule` `leftright`/`top`, `cmp / nav-rail`
`left`/`topbottom` + `nav-edge` `left`/`topbottom`), `leftright` on every column-spanning child and
rule, `right` with the drawn 24 px laptop / 16 px phone inset on trailing controls, `bottom` on the
phone `cmp / bottom-bar-2` with `bar` `leftright`/`topbottom` (inset 16 inside the 88-high bar kept),
and the `Diagnostics — laptop` two-column body wrapped in one transparent flex row like DSN-08 `Data
& privacy — laptop`.

**Per-child constraints written:**

| frame | children and constraints |
|---|---|
| `Connection log — laptop` (20 nodes) | direct (18): `cmp / screen-header` `leftright`/`top`; `cmp / nav-rail` `left`/`topbottom`; `h-entry`, `rule-head`, 13 × `cmp / log-row-wide` `leftright`/`top`; `cmp / button-primary` `right`/`top`. Nested (2): `screen-header/bottom-rule` `leftright`/`top`; `nav-rail/nav-edge` `left`/`topbottom`. Fixed and unchanged: `segmented-3`, `count`, `h-time`, `h-src`, `h-code`, `earlier` (`left`/`top`; boxes end ≤ 980 < 1024) |
| `Connection log — phone` (48 writes on 46 nodes) | direct (15): `cmp / screen-header-phone`, `ride-line`, `ride-meta`, `segmented-3`, 9 × `cmp / log-row`, `earlier` `leftright`/`top`; `cmp / bottom-bar-2` `leftright`/`bottom`. Nested (31): each `segmented-3` option `Text` `leftright`/`top` (3); each `log-row`: `rule`, `msg`, `code` `leftright`/`top` (27); `bottom-bar-2/bar` `leftright`/`topbottom` (1 node, 2 writes) |
| `Diagnostics — laptop` (60 nodes) | direct (3): `cmp / screen-header` `leftright`/`top`, `cmp / nav-rail` `left`/`topbottom`, new `diag-columns` `leftright`/`top`. Nested: `screen-header/bottom-rule` `leftright`/`top`; `nav-rail/nav-edge` `left`/`topbottom`; `col-left` 14 children `leftright`/`top` (`sec-build`, `rule-build`, 5 × `cap-row-wide`, `sec-caps`, `rule-caps`, 4 × `cap-row-wide`, `cap-note`); `col-right` 19 children `leftright`/`top` (`sec-logs`, `rule-logs`, 2 × `cap-row-wide`, `sec-export`, `rule-export`, `sec-leaves`, `rule-leaves`, `leaves-note`, `sec-preview`, `rule-preview`, `preview-box`, `preview-0…5`, `preview-foot`; `cmp / button-primary` stays `left`/`top`, 200 × 40); 11 × `cap-row-wide` internals: `label` `leftright`/`top` (right inset 200) + `state` `right`/`top` (22) — per-copy overrides, master `state` remains `leftright` |
| `Diagnostics — phone` (18 nodes) | direct (13): `cmp / screen-header-phone`, `sec-build`, 3 × `cmp / pref-row-phone`, `sec-caps`, 4 × `cmp / perm-row`, `sec-logs`, `cmp / pref-row-phone` `leftright`/`top`; `cmp / bottom-bar-2` `leftright`/`bottom`. Nested (5): `perm-row/state` `right`/`top` on each of the 4 copies; `bottom-bar-2/bar` `leftright`/`topbottom`. Already responsive and left as drawn: `pref-row-phone` `value` `leftright`/`top`, `chevron` `right`/`top` |

**`Diagnostics — laptop` two-column wrapper.** `diag-columns` (`264, 104`, 1152 × 672, `fills = []`,
`strokes = []`, `clipContent = false`, flex `row`, `columnGap 32`, `rowGap 0`, padding 0,
`alignItems start`, `justifyContent start`) holds `col-left` (560 × 656) and `col-right` (560 × 672;
both `fills = []`, `clipContent = false`, `layoutChild.horizontalSizing = fill`,
`verticalSizing = fix`). 14 left-column children moved into `col-left`, 20 right-column children into
`col-right` (original order kept; `preview-box` before `preview-0…5`; 34 reparents, boxes unchanged).
Both columns fill equally: `(1152 − 32) / 2 = 560` at 1440, **480** at 1280, **352** at 1024; the
right column ends at `frame − 24` (1256 / 1000). Each of the 11 `cap-row-wide` instances gets `label`
`leftright` (right inset 200 → 340 / 260 / **132**) and `state` `right` (184 wide at row width − 16 −
184: drawn 360 → **280** at 1280 → **152** at 1024 row-local); at 560 this reproduces the drawn
340 / 184 boxes exactly, and at 352 it splits the row into two non-overlapping text zones.

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (425 nodes:
144 / 81 / 140 / 60 incl. frame, stored in the plugin `storage` under `t_5617a9a8_base`), diffed by id
in later calls after the writes and again after the clones were deleted: **0 geometry diffs** on all
four (every `x/y/w/h` identical); **0 ink diffs** on `Connection log — laptop`, `Connection log —
phone`, `Diagnostics — phone`; `Diagnostics — laptop` **1 ink-bounds delta**: `cap-note` ink
`453.74 × 18.68` → `452.51 × 16.41` after the reparent (box unchanged `264, 724`, 560 × 36; text
characters, visibility and font unchanged — see finding); **0 text / visibility diffs**; **0
missing**; **3 added** boards (`diag-columns` 1152 × 672 at `264, 104`, `col-left` 560 × 656,
`col-right` 560 × 672). Frames stay at their drawn boxes, `flex = null`; direct children 24 / 15 /
3 / 13; constraint histograms: Connection log laptop 16 direct `leftright`/`top` + 1 `left`/
`topbottom` + 1 `right`/`top` + 6 `left`/`top`; phone 14 `leftright`/`top` + 1 `leftright`/`bottom`;
Diagnostics laptop 1 `leftright`/`top` + 1 `left`/`topbottom` + 1 `leftright`/`top` (wrapper);
Diagnostics phone 12 `leftright`/`top` + 1 `leftright`/`bottom`.

`Connection log — laptop` (1440 × 900 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `segmented-3` (fixed) | `264, 104` 358 × 40 | unchanged | unchanged |
| `count` box x / ink right edge | 640, 340 / 980 | unchanged | unchanged |
| `h-entry` box w at x 568 (right inset 272) / ink | 600 / 33.87 × 16.02 | **440** / unchanged | **184** / unchanged |
| `rule-head` | `264, 178` 1152 × 1 | **992 × 1** | **736 × 1** |
| 13 × `cmp / log-row-wide` | `264, y` 1152 × 44 | **992 × 44** | **736 × 44** |
| row `msg` box x / w (right inset 0) | 568 / 848 | **568 / 688** | **568 / 432** |
| 13 row `msg` inks (max = row 11) | 332.92 × 16.84 | unchanged (1 line) | unchanged (1 line; 99.08 slack) |
| row `rule` | 1152 × 1 | **992 × 1** | **736 × 1** |
| `earlier` box | `264, 772` 600 × 16 | unchanged | unchanged |
| `cmp / button-primary` x (200 × 40, right inset 24) / label ink | 1216 / 37.24 × 17.36 | **1056** / unchanged | **800** / unchanged |

0 visible box outside frame, 0 ink outside frame, 0 ink pairs at 1280 and 1024. Every row message stays
one line (widest ink 332.92 in 432 at 1024).

`Connection log — phone` (390 × 844 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` w / `action-slot` x (frame) | 246 / 330 | **176 / 260** | **336 / 420** |
| `ride-line` / `ride-meta` box (ink 213.17 / 130.59) | 358 | **288** | **448** |
| `segmented-3` | `16, 120` 358 × 40 | **288 × 40** | **448 × 40** |
| 3 options box (frame x, w) | 16 / 135.33 / 254.67, 119.33 | **16 / 112 / 208, 96** | **16 / 165.33 / 314.67, 149.33** |
| option `Text` box (w; inks 13.2 / 59.32 / 44.3) | 119 / 119 / 120 | **95.67 / 95.67 / 96.67** | **149 / 149 / 150** |
| option inks (frame x) | 68.9 · 165.17 · 292.52 | **56.9 · 129.84 · 233.85** | **83.9 · 210.17 · 367.52** |
| 9 × `cmp / log-row` | `16, y` 358 × 56 (y 172…620) | **288 × 56**, same y | **448 × 56**, same y |
| row `rule` | 358 × 1 at y 55 local | **288 × 1** | **448 × 1** |
| row `code` box frame x / w (ink right flush) | 190 / 184 → 374 | **190 / 114 → 304** | **190 / 274 → 464** |
| row `msg` box (ink max 223.11 × 16.84) | 358 × 32 | **288 × 32** (1 line) | **448 × 32** |
| `earlier` box; ink x | 358; 117.72 (centred) | **288**; **82.72** | **448**; **162.72** |
| `cmp / bottom-bar-2` / `bar` | `0, 756` 390 × 88 | **320 × 88**, y 756 | **480 × 88**, y 756 |
| `slot-secondary` frame x / w | 16 / 132 | **16 / 62** | **106 / 132** |
| secondary label ink x (44.92 wide) | 59.54 | **24.54** | **149.54** |
| `slot-primary` frame x / w | 174 / 200 | **104 / 200** | **264 / 200** |
| primary label ink x (51.56 wide) | 247.72 | **178.22** | **338.22** |

0 box / 0 ink outside frame, 0 visible ink pairs, **0 wraps** at 320 and 480. **Height proof**
(`TMP-CLP-320H`, 320 × 927): `cmp / bottom-bar-2` / `bar` move 756 → **839** (320 × 88, ends 927 =
frame bottom), slots y 756 → **855** (16 inset), labels follow; everything above (header 16,
`segmented-3` 120, rows 172…620, `earlier` 684) keeps its y.

`Diagnostics — phone` (390 × 844 drawn / 320 / 480):

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| `sec-build` / `sec-caps` / `sec-logs` | `16, y` 358 × 16 | **288 × 16** | **448 × 16** |
| 4 × `cmp / pref-row-phone` | `16, y` 358 × 48 | **288 × 48** | **448 × 48** |
| pref-row `label` box (fixed) | 206 | 206 | 206 |
| rows 1–3 `value` box x / w (right inset 32) | 110 / 232 | **110 / 162** | **110 / 322** |
| rows 1–3 value ink right edge | 342 (e.g. `0.1.0` x 316.17) | **272** | **432** |
| row `Connection log` `value` box x / w (right inset 54) | 96 / 224 | **96 / 154** | **96 / 314** |
| row `Connection log` value ink x / right edge | 216.13 / 320 | **146.13 / 250** | **306.13 / 410** |
| row `Connection log` `chevron` box x / ink x | 352 / 369.66 | **282 / 299.66** | **442 / 459.66** |
| 4 × `cmp / perm-row` | `16, y` 358 × 64 | **288 × 64** | **448 × 64** |
| `perm-row/state` box x (108 wide, right anchored) | 266 (ends 374 = frame − 16) | **196 (ends 304)** | **356 (ends 464)** |
| state ink right edges | 374 | **304** | **464** |
| `cmp / bottom-bar-2` / slots | `0, 756` 390 × 88; 16/132, 174/200 | **320 × 88; 16/62, 104/200** | **480 × 88; 106/132, 264/200** |

0 box / 0 ink outside frame, 0 visible ink pairs, **0 wraps** at 320 and 480: all pref values stay one
line (max ink 105.66 in the 162-wide box at 320; `Connection log` value ink 103.87 in 154).

`Diagnostics — laptop` (1440 × 900 drawn / 1280 / 1024):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` w / `menu-slot` x | 1036 / 1376 | **876 / 1216** | **620 / 960** |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `diag-columns` (new) | `264, 104` 1152 × 672 | **992 × 672** | **736 × 672** |
| `col-left` (x / w) / `col-right` (x / w) | 264 / 560 · 856 / 560 | **264 / 480 · 776 / 480** | **264 / 352 · 648 / 352** |
| `sec-build` / `rule-build` / `sec-caps` / `rule-caps` box w | 560 (560 × 20 / 1) | **480** | **352** |
| 11 × `cap-row-wide` box | `y …` 560 × 56 | **480 × 56** | **352 × 56** |
| row `label` box (right inset 200) | 340 (x 20 row-local) | **260** | **132** |
| left rows `state` box frame x (184 wide) | 624 (ends 808 = row − 16) | **544 (ends 728)** | **416 (ends 600)** |
| left row 6 state ink (`0 corrupt records · 18 rides`, 143.44) | 664.56 → 808 | **584.56 → 728** | **456.56 → 600** |
| right rows `state` box frame x / ink right edge | 1216 / 1400 (`48 entries · Tue 9 Dec` 113.48) | **1056 / 1240** | **800 / 984** |
| right rows `chevron` box x / ink x (3.52 wide) | 1392 / 1412.48 → 1416 | **1232 / 1252.48 → 1256** | **976 / 996.48 → 1000** |
| state ink end → chevron ink start | 12.48 | 12.48 | 12.48 |
| wrapped row labels @1024 | — | — | `Background recording` ink 81.13 × 38.05; `Connection log — last ride` 115.44 × 38.05 (2 lines in 56-high rows) |
| `cap-note` box / ink | 560 × 36 / 452.51 × 16.41 | **480 × 36** / same (1 line) | **352 × 36** / **349.28 × 28.12** (2 lines, y 723.28…751.40) |
| `leaves-note` box / ink | 560 × 54 / 558.51 × 27.24 (2 lines) | **480 × 54** / **477.35 × 27.24** (2 lines) | **352 × 54** / **341.60 × 27.24** (2 lines) |
| `cmp / button-primary` (fixed 200 × 40) frame x | 856 | **776** | **648** |
| `preview-box` | `856, 576` 560 × 200 | **776, 576 480 × 200** | **648, 576 352 × 200** |
| `preview-0…5` / `preview-foot` box x / w | 872 / 528 | **792 / 448** | **664 / 320** |
| max preview ink (`preview-4` 303.52 × 14.24) | 303.52 (fits 528) | unchanged (fits 448) | unchanged (fits 320, 16.48 slack) |
| `preview-foot` ink | 155.43 × 14.24 | unchanged | unchanged |

0 visible box outside frame, 0 ink outside frame, 0 visible ink pairs at 1280 and 1024. All 11 rows
keep one-line labels at 1280 (max ink 167.87 in 260); at 1024 two labels wrap to 2 lines
(`Background recording`, `Connection log — last ride`) with ink 38.05 high inside their 56-high rows
and clear of the state ink (left row gaps 416 − 365.13 = 50.87; right row state ink starts 870.52 vs
label ink ends 783.44). `cap-note` at 1024 wraps to 2 lines and stays inside its 36-high box and the
left column; `leaves-note` stays 2 lines at every width (line breaks shift: 558.51 → 477.35 →
341.60) and stays inside its 54-high box; preview lines stay one line (max ink 303.52 in 320).

**Off-canvas clones — 9 created / 9 deleted** (`TMP-CLP-320/480/320H`, `TMP-DGP-320/480`, `TMP-CLL-
1280/1024`, `TMP-DGL-1280/1024`), created after the final writes at x 6000…10800, y 100000, measured
in calls separate from creation and from the writes, then deleted:

| clone | nodes (desc.) | box out frame vis | box out parent vis / all | ink out frame | ink out parent vis | ink pairs vis | wraps (real) | ink-changed |
|---|---|---|---|---|---|---|---|---|
| Connection log phone @320 | 80 | 0 | 1 / 2 | 0 | 1 | 0 | 0 | 0 |
| Connection log phone @480 | 80 | 0 | 1 / 2 | 0 | 1 | 0 | 0 | 0 |
| Connection log phone @320×927 | 80 | 0 | 1 / 2 | 0 | 1 | 0 | 0 | 0 |
| Diagnostics phone @320 | 59 | 0 | 0 / 1 | 0 | 1 | 0 | 0 | 0 |
| Diagnostics phone @480 | 59 | 0 | 0 / 1 | 0 | 1 | 0 | 0 | 0 |
| Connection log laptop @1280 | 143 | 0 | 2 / 3 | 0 | 3 | 0 | 0 | 0 |
| Connection log laptop @1024 | 143 | 0 | 2 / 3 | 0 | 3 | 0 | 0 | 0 |
| Diagnostics laptop @1280 | 142 | 0 | 1 / 1 | 0 | 3 | 0 | 0 | 1 (`leaves-note` line break) |
| Diagnostics laptop @1024 | 142 | 0 | 1 / 1 | 0 | 3 | 0 | 2 labels + `cap-note` | 1 (`leaves-note`) |

- **Box out of parent (visible) 1** on both phone frames at every width = the pre-existing
  `segmented-3/opt-3/Text` box 0.67 px wider than its option at drawn size (96.67 in 96 at 320, 150
  in 149.33 at 480); the hidden header `subtitle` adds the second (all) on Connection log phone.
  Laptop frames: 2 pre-existing on Connection log (`opt-3/Text` 0.67; `button-primary/label` 0.8
  high in the 40-high button) and 1 pre-existing on Diagnostics (`button-primary/label` 0.8) — the
  hidden `screen-header/subtitle` box stays 1036 wide inside the shortened `title-block` (160 / 416
  overhang at 1280 / 1024; hidden, paints nothing; the 3rd all-only on Connection log laptop).
- **Ink out of parent (3)** on both laptop frames at every width = pre-existing nav-rail device texts
  ink 14.25 high in their 14-high boxes (`rail-device-1…3`); phone ink-out 1 = header `title` ink
  32.06 in its 30-high `title-block` (master-drawn header-phone, identical at drawn / 320 / 480).
- **Ink pairs visible 0** at every measured width; hidden pair 1 on both phone frames (`title` ink ×
  hidden `subtitle` ink, the latter paints nothing), 0 on both laptop frames.
- **Wraps 0 real** on phone frames; on laptop clones the only height deltas besides the two 1024 row
  labels and `cap-note` are the 3 nav-rail icon glyph rasters (ink height 30.58 → 26.86 on clones —
  pre-existing glyph-metric class, same as the DSN-06 tab glyph raster); `leaves-note` changes line
  breaks without changing line count (ink height stays 27.24).

**Findings (left open, not created here).**

- **`Diagnostics — laptop` `cap-note` ink re-measured on reparent:** box unchanged (`264, 724`, 560 ×
  36, `fontSize 11`, `lineHeight 1.2`, same characters), ink `453.74 × 18.68` at `y 722.06` before →
  `452.51 × 16.41` at `y 721.99` after the move into `col-left`; no other node changed, 0 ink pairs,
  text still one line at 1440 / 1280 (at 1024 two lines, 349.28 × 28.12).
- **`Diagnostics — laptop` two labels wrap at 1024** (`Background recording`, `Connection log — last
  ride`): ink 81.13 / 115.44 × 38.05 in their 132-wide boxes and 56-high rows, 2 lines; 0 ink pairs,
  0 outside frame. At 1280 (260 box) all 11 labels stay one line. A 1024 viewport is the 352-column
  floor for the two-column body; below 352 a label would take a third line.
- **`Diagnostics — laptop` `cap-note` wraps to 2 lines at 1024** (ink 349.28 × 28.12 in 352 × 36,
  y 723.28…751.40) — stays inside its box and column.
- **`Diagnostics — laptop` `leaves-note` line breaks move at 1280 / 1024** with line count fixed at 2
  (ink widths 558.51 → 477.35 → 341.60, height 27.24, box 560 → 480 → 352 × 54).
- **Pre-existing `segmented-3` option Text box 0.67 px overhang** (drawn 120 in 119.33; 96.67 in 96
  at 320 and 150 in 149.33 at 480) and **`button-primary/label` 0.8 px below its 40-high button**
  (laptop frames, all widths) — both unchanged by the constraints.
- **Hidden `screen-header/subtitle` stays 1036 wide on Connection log laptop clones** (inside
  `title-block` 876 / 620) — hidden, paints nothing, same class as the phone header hidden subtitle
  (7 px vertical overhang inside the 30-high `title-block`).
- **`nav-rail` icon glyph raster ink heights 30.58 → 26.86 on clones** (3 icons: `nav-item-1/3/4`),
  identical on all four laptop clones; not a wrap and no layout change.
- **Pre-existing glyph overshoots:** nav-rail device texts 14.25 in 14-high boxes (3 per laptop
  frame); header-phone `title` ink 32.06 in 30 (both phone frames).
- **All four frames still carry the pre-shell chrome** (`cmp / nav-rail` + `cmp / screen-header` on
  both laptop frames, not `cmp / laptop-shell`; `cmp / screen-header-phone` + `cmp / bottom-bar-2` on
  both phone frames, no `bottom-bar` on laptop frames). The chrome writes reproduce the shell numbers
  at 1280 / 1024 (header 1280 / 1024, `title-block` 876 / 620, `menu-slot` 1216 / 960, rail 240 × 900,
  `nav-edge` 900 high) and at 320 / 480 (phone header 288 / 448, `title-block` 176 / 336, action-slot
  260 / 420).
- **Masters untouched.** `cmp / screen-header`, `cmp / nav-rail`, `cmp / screen-header-phone`,
  `cmp / segmented-3`, `cmp / bottom-bar-2`, `cmp / log-row`, `cmp / log-row-wide`, `cmp / cap-row-wide`,
  `cmp / perm-row`, `cmp / pref-row-phone`, `cmp / button-primary` read back with their original
  master constraints (`cap-row-wide` `label`/`state` `left`/`leftright`; `log-row` `rule`/`code`/`msg`
  `left`; `segmented-3` option `left`; `bottom-bar-2/bar` `left`; `perm-row/state` `left`;
  `screen-header/bottom-rule` `left`; `nav-rail/nav-edge` `left`); every write is a per-instance copy
  override (verified on the clones).

**Traps this pass measured.**

- **Path-keyed baseline diffing must not split on `/`:** shape names contain ` / ` (`cmp / log-row`),
  so `path.split('/')` makes every baseline key mismatch (143 "diffs" on an untouched frame in the
  first diff); split on the index terminator `/(?<=\])\//` and compare by id first.
- **Hidden children of a flex header do not follow the fill:** the hidden `subtitle` on Connection log
  laptop keeps its 1036-wide box when `title-block` shrinks to 876 / 620 (Diagnostics's visible
  subtitle follows via its layout fill); it paints nothing — listed as a finding, not patched.
- **A flex column child lands at `y −0.006` / `−0.0116`** after `addFlexLayout` + `appendChild` on the
  wrapper; compute the reparent offset from the new parent's page `x`/`y` (`oldPage − col.x/y`), not
  from a rounded frame offset, and the absolute drawn boxes stay exact (0 geometry diffs).
- **`cap-row-wide` `state` cannot stay `leftright` in a 352-wide column:** left offset 360 minus right
  inset 16 yields a negative width; overriding the copy's `state` to `right` and `label` to
  `leftright` (right inset 200) reproduces 340 / 184 at 560 exactly and gives 260 / 184 at 480 and
  132 / 184 at 1024 with `label` ink clear of `state` ink at every width.
- **`bar` inside the `bottom-bar-2` instance needed the override:** the flex row (`slot-secondary`
  `fill` + `maxWidth 132`, `slot-primary` `fix` 200 + `leftMargin 26`) already handled 320 / 480, but
  the absolute `bar` read `null`/`top`; `leftright`/`topbottom` keeps it 320 / 480 wide and 88 high
  (and 839 high at a 927-tall clone).

**Cleanup.** Clones `TMP-CLP-320`, `TMP-CLP-480`, `TMP-CLP-320H`, `TMP-DGP-320`, `TMP-DGP-480`,
`TMP-CLL-1280`, `TMP-CLL-1024`, `TMP-DGL-1280`, `TMP-DGL-1024` removed; page back to **170 roots**,
**0 `TMP-`**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call:
144 / 81 / 143 / 60 nodes incl. frame, 0 geometry / 0 text-visibility diffs, 1 ink-bounds delta
(`Diagnostics — laptop` `cap-note`), all four frames `flex = null`, direct children 24 / 15 / 3 / 13;
no export files written to `docs/penpot/exports`.

### DSN-09 · No ride logged — phone — frame-level + nested constraints, 320 and 480 measured — 2026-12-15

Card `t_c20b3856`. File `V01.1`, page `Page 1`; root `DSN-09 · No ride logged — phone` at `0, 57416`,
**390 × 844**, `flex = null`, 4 direct children (all `left`/`top` when opened, so not skipped). Page
**170 roots**, **0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**; no export; no master edited. 23 nodes incl. frame (22 descendants; 5 visible text
layers, 2 visible painted shapes, 5 own-hidden: header `subtitle`, `action-icon`, icon
`base-background`, empty-state `action`, `cmp / button-secondary`), **3 component-instance roots**
(`cmp / screen-header-phone`, `cmp / empty-state`, `cmp / button-secondary`), all 3 direct frame
children; 1 interaction (`back-block` navigate-to Connection log — phone) kept.

**Mechanism.**

- The frame stays layout-less; 3 of 4 direct children set **`leftright`/`top`** (16 px insets kept):
  `cmp / screen-header-phone`, `sec-log`, `cmp / empty-state`. The hidden `cmp / button-secondary`
  (200 × 40 at `16, 524`) stays **`left`/`top`** — fixed width, 16 + 200 = 216 ≤ 288 at 320, no
  overhang. Direct histogram: `leftright/top` 3, `left/top` 1.
- **Header instance** `leftright`; `title-block` is already `fill`/`fix` and `title`/`subtitle`
  already `leftright`/`top`, `action-slot` `fix` — no nested write: `title-block` 246 → 176 → 336,
  `action-slot` 330 → 260 → 420 by itself. Header `title` ink 155.7 stays one line (20.3 px slack at
  176).
- **`cmp / empty-state`** `leftright`; nested per-copy overrides (the DSN-01 `Pair — nothing found` /
  DSN-06 `No rides match` rule): `title`, `body`, `action` and `action/action-label` **`leftright`**,
  `icon` group **`center`** (24 × 24 centred: 183 → 148 → 228; group children `svg-circle`,
  `svg-path` keep their offsets, `base-background` hidden). `action` is hidden itself, `action-label`
  sits inside it — its 358-wide box becomes 288 / 448, so it cannot overhang a 320 frame.
- The frame has **no bottom-anchored child** (no tab bar, no bottom bar, no scrim): content ends at
  local y 564 (hidden button bottom), 280 px of empty frame below; no height proof needed.

**Writes.** **8 constraint property writes on 8 nodes** — 3 direct (`leftright` on header, `sec-log`,
`empty-state`) + 5 nested (`title`, `body`, `action`, `action-label` `leftright`; `icon` `center`).
0 new boards, 0 reparents, no `resize`, no master edit; frame stays `390 × 844` at `0, 57416`,
`flex = null`. Baseline snapshot of the 22 descendants taken before the first write, diffed in later
calls: **0 geometry diffs, 0 ink diffs, 0 text/visibility diffs**.

| block | 390 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame | 390 × 844 | 320 × 844 | 480 × 844 |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | `16, 16` **288** × 48 | `16, 16` **448** × 48 |
| `title-block` (frame x, w) | 76, 246 | **76, 176** | **76, 336** |
| `action-slot` / `back-block` (frame x) | 330 / 16 | **260 / 16** | **420 / 16** |
| header `title` ink | 76, 24.07 155.7 × 32.06 | unchanged (1 line) | unchanged |
| `sec-log` box (frame x, y, w) | `16, 84` 358 × 16 | **288** × 16 | **448** × 16 |
| `sec-log` ink (`RIDE LOG`) | 16, 83.79 48.25 × 16.02 | unchanged | unchanged |
| `cmp / empty-state` | `16, 240` 358 × 180 | **288** × 180 | **448** × 180 |
| empty `title` box w / ink x, w | 358 / 136.67, 116.66 × 20.04 | **288** / **101.17**, 116.66 × 20.05 | **448** / **181.67**, 116.66 × 20.05 |
| `icon` box (frame x, y) | 183, 288 24 × 24 | **148, 288** | **228, 288** |
| `icon` centre − frame centre | 0.00 | **0.00** | **0.00** |
| empty `body` box w / ink x, w | 358 / 102.05, 185.9 × 16.84 | **288** / **66.55**, 185.9 × 16.84 | **448** / **147.05**, 185.9 × 16.84 |
| empty `action` (hidden) box w | 358 | **288** | **448** |
| `action-label` (hidden under `action`) box w / ink x | 358 / 165.61 | **288** / **130.11** | **448** / **210.61** |
| `cmp / button-secondary` (hidden) | `16, 524` 200 × 40 | unchanged | unchanged |
| `button-secondary/bg` · `label` | 200 × 40 · 200 × 40 at y 0.8 | unchanged | unchanged |

**Off-canvas clones — 2 created / 2 deleted** (`TMP-NRL-320`, `TMP-NRL-480`, created after the writes
at x 6000 / 6600, y 100000, measured in a call separate from creation and from the writes, then
deleted):

| clone | nodes (desc.) | box out frame vis / all | box out parent vis / all | ink out frame | ink pairs vis / all | wraps | ink changed |
|---|---|---|---|---|---|---|---|
| No ride logged @320 | 22 | 0 / 0 | 0 / 2 | 0 | 0 / 1 | 0 | 0 (title ink h 20.04 → 20.05) |
| No ride logged @480 | 22 | 0 / 0 | 0 / 2 | 0 | 0 / 1 | 0 | 0 (same) |

- **Box out of parent (all) 2** on both clones, identical to the drawn frame: hidden header
  `subtitle` (16 high at title-block-local y 21 in the 30-high block → 7 px vertical overhang; its
  width follows `246 → 176 → 336`) and the hidden `button-secondary/label` (0.8 px below its 40-high
  button). Both hidden, paint nothing; 0 visible.
- **Ink pairs 1**, the hidden pair `title` ink × hidden `subtitle` ink; 0 visible pairs.
- **Wraps 0** at both widths: every visible text keeps its line count and ink height (`title`
  32.06, `sec-log` 16.02, empty `title` 20.05, `body` 16.84, hidden `action-label` 17.36); the only
  delta is the empty `title` ink bounds re-measuring 20.04 → 20.05 (+0.01 px) on both clones.
- **Icon and both centred texts stay on the frame axis:** ink centre 195.0 at 390, 159.5 at 320
  (116.66/185.9 odd widths), 240.0 at 480; `icon` centre 195 / 160 / 240 exactly.

**390 read-back.** Baseline snapshot diffed in a later call after the writes and again after clone
cleanup: **0 geometry / 0 ink / 0 text-visibility diffs**, 0 added nodes; frame `390 × 844` at
`0, 57416`, `flex = null`, 4 direct children; empty-state instance reads `title` / `body` / `action`
/ `icon` per-copy constraints (`leftright` / `leftright` / `leftright` / `center`), header and
`sec-log` `leftright`.

**Findings (left open, not created here).**

- **Hidden header `subtitle` box overhangs `title-block` vertically by 7 px** (local y 21, 16 high, in
  a 30-high block) at every width; its width follows `leftright` 246 → 176 → 336, hidden, paints
  nothing — same class as the other phone headers.
- **Header `title` ink 32.06 in the 30-high `title-block`** — pre-existing glyph overshoot, identical
  at 390 / 320 / 480.
- **Hidden `cmp / button-secondary` `label` box sits 0.8 below its 40-high button** — pre-existing
  (same family as the other `button-secondary` copies), hidden.
- **Empty `title` ink height 20.04 → 20.05 (+0.01 px)** on both clones; no layout or line change.
- **The frame keeps the pre-shell phone chrome** (`cmp / screen-header-phone`, no `bottom-bar-2`) —
  unchanged by this pass.
- **Masters untouched** (`screen-header-phone` `title`/`subtitle` `leftright`, rest `left`/`top`;
  `empty-state` all children `left`/`top`; `button-secondary` `bg`/`label` `left`/`top`); all 5
  empty-state writes are per-copy overrides.

**Trap this pass measured.**

- **`action-label` is a child of the hidden `action` board, not of `cmp / empty-state`:** a lookup on
  `empty-state.children` threw `missing action-label` after the first six writes had already applied
  (the plugin does not roll back a batch that throws part-way). Re-read the frame and wrote the last
  two (`action-label`, `icon`) against `action.children`; baseline diff confirmed 0 geometry/ink
  drift from the half-applied batch.

**Cleanup.** Clones `TMP-NRL-320`, `TMP-NRL-480` removed; page back to **170 roots**, **0 `TMP-`**,
**625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 23 nodes incl.
frame, 0 geometry / 0 ink / 0 text-visibility diffs, frame unchanged; no export files written to
`docs/penpot/exports`.

### DSN-11 · Export failed / Export / Exported / Exporting — laptop — frame-level + nested constraints + chart plot box, 1280 and 1024 measured — 2026-12-15

Card `t_ed3f7384`. File `V01.1`, page `Page 1`. Four root boards, all `frame.flex = null` with every
direct child `left`/`top` when opened — none already responsive, none skipped:
`DSN-11 · Export failed — laptop` (`438, 55536`, 1440 × 900, **150 → 157** nodes incl. frame, 10 direct,
11 interactions), `DSN-11 · Export — laptop` (`438, 56484`, 1440 × 900, **145 → 152**, 10, 11),
`DSN-11 · Exported — laptop` (`438, 57432`, 1440 × 900, **151 → 158**, 10, 10),
`DSN-11 · Exporting — laptop` (`438, 58380`, 1440 × 900, **146 → 153**, 10, 10). Page **170 roots**,
**0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay),
**0 dangling**; no export; no master edited.

**Mechanism.** The four frames stay layout-less and take constraints alone; the body is the ride-details
shell (same 264 px content column and chart as `L11 Summary details`) with a modal overlay:

- **Direct frame children (10 each)** — `cmp / screen-header`, `chart`, `facts`, `devices`, `snapshot`
  `leftright`/`top`; `cmp / nav-rail` `left`/`topbottom` (240 fixed, bottom inset 0);
  `action-export` `right`/`bottom` (insets 24 / 48); `scrim` `leftright`/`topbottom` (full-bleed surface);
  `cmp / dialog — form` and the frame-level `dialog-body` both **`center`/`top`** — the 406-wide card
  re-centres (`(W − 406) / 2` = 517 / 437 / 309) and the 358 body keeps the same centre and its 24 px
  card inset (541 / 461 / 333), exactly as on `DSN-06 · Duplicate ride — laptop`. Direct histogram:
  `leftright/top` 5, `left`/`topbottom` 1, `right`/`bottom` 1, `leftright`/`topbottom` 1, `center/top` 2.
- **Shell instance overrides (2)** — `cmp / screen-header/bottom-rule` `leftright`/`top`;
  `cmp / nav-rail/nav-edge` `left`/`topbottom`. Both masters are flex-built, so the header's own
  layout absorbs the resize (`title-block` 1036 → 876 → 620, `menu-slot` 1376 → 1216 → 960; `title`
  ink 120.54 × 32.06 stays one line).
- **Dialog** — the `cmp / dialog — form` master is already a flex column (`head` / `body` / `rule` /
  `actions` all `fill`, `head/title` has its own `leftright` + `close` `right`, action rows already
  `leftright`/`right`), so no dialog-internal write was needed; its 406 × 274 box stays fixed and only
  moves with `center`. The visible body text lives in the frame-level `dialog-body` (358 × 136, the
  card's body slot stays hidden) whose children stay 358 wide and therefore need no change.
- **Chart (L11 / DSN-06 `Merged ride` anatomy, identical numbers)** — one transparent **`plot`** board
  inside each `chart` at chart-local `64, 35`, **1032 × 458** (`fills = []`, `strokes = []`,
  `clipContent = false`), `leftright`/`top`, inserted at chart index 0: width `1032 → 872 → 616`.
  **25 shapes reparented into `plot`** (order kept): 9 `grid-*` `leftright`/`top`; 7 `block-fill-*`,
  6 `block-line-*`, `plan-profile`, `trace-power`, `trace-hr` `scale`/`top` (heights stay 432 / 126.36 /
  219.24 / 145.8 / 92.88; x and widths scale by plot width / 1032, so block widths still encode time).
  **6 transparent `xlabel-slot-*`** boards inside `plot` at plot-local x `-50 / 156 / 363 / 569.2 /
  775.6 / 982`, y 444, 100 × 14, `scale`/`top`, each holding one existing `xlabel-0:00 … 50:00` moved
  in at slot-local `26, 0` (48 × 14 box, `center`/`top`). `hrtick-60 … 200` (8) and `axis-hr-unit`
  stay in `chart` with `right`/`top` (inset 0). `tick-0 … 400` and `axis-power-unit` stay `left`.
- `facts`, `devices`, `snapshot` follow `leftright` (1152 → 992 → 736); all left-aligned one-liners
  (inks 455.86 / 444.86 / 501.88 → ≥ 234 px slack at 1024). `action-export` keeps its 200 × 40 box and
  moves by `right` (1216 → 1056 → 800) + `bottom` (y 812, inset 48).

**Writes** (identical per frame):

| frame | writes | nodes incl. frame | new boards | reparents |
|---|---|---|---|---|
| `DSN-11 · Export failed — laptop` | **54 constraint property writes on 52 pre-existing nodes** (50 horizontal + 4 vertical) + 7 new transparent boards | 157 (150 + 7) | `plot` + 6 × `xlabel-slot-*` | 31 (25 into `plot`, 6 labels into slots) |
| `DSN-11 · Export — laptop` | same | 152 (145 + 7) | same | same |
| `DSN-11 · Exported — laptop` | same | 158 (151 + 7) | same | same |
| `DSN-11 · Exporting — laptop` | same | 153 (146 + 7) | same | same |

The 54 writes on 52 pre-existing nodes = 14 on the 12 direct/shell nodes (10 horizontal + 4 vertical:
`nav-rail`, `nav-edge`, `action-export`, `scrim`) + 40 on the chart's pre-existing nodes (25 moved
shapes, 6 labels `center`, 9 furniture `right`). The 7 new boards carry their own constraints (`plot`
`leftright`, 6 slots `scale`). No drawn node resized; no master edited; 0 interactions added. Instance
roots per frame: 4 (`cmp / screen-header`, `cmp / nav-rail`, `cmp / dialog — form`, and `action-export`
= `cmp / button-secondary`).

**Drawn-size read-back.** Baseline snapshot of all **592** pre-existing nodes incl. frames before the
first write (stored in plugin `storage` under `t_ed3f7384_base`), diffed by id in later calls after the
writes and again after the clones were deleted: **0 geometry diffs, 0 ink diffs, 0 text/visibility
diffs, 0 missing** on all four frames; **7 added nodes** per frame (all transparent boards: `plot` at
chart-local `64, 35` 1032 × 458; six `xlabel-slot-*` at plot-local `-50 / 156 / 363 / 569.2 / 775.6 /
982`, 444, 100 × 14); **52 constraint-changed nodes** per frame. Frames stay at `438,
55536 / 56484 / 57432 / 58380`, **1440 × 900**, `flex = null`, 10 direct children.

**Shared layout numbers — identical on all four frames** (measured on the off-canvas clones; every
value below was read from each of the 8 clones and matched for all frames):

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` x, w | 324, 1036 | 324, **876** | 324, **620** |
| header `title` ink | 120.54 × 32.06 | unchanged (1 line) | unchanged (1 line) |
| header `menu-slot` x (40 × 40) | 1376 | **1216** | **960** |
| hidden header `subtitle` box w | 1036 | 1036 (see findings) | 1036 (see findings) |
| `cmp / nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `chart` | `264, 104` 1152 × 520 | **992** × 520 | **736** × 520 |
| `plot` (chart-local 64, 35) | 1032 × 458 | **872** × 458 | **616** × 458 |
| `grid-0 … grid-400` (plot-local) | 0, y, 1032 × 1 | **872 × 1** | **616 × 1** |
| `block-fill-1` / `block-fill-7` w | 206 / 83 | **174.06 / 70.13** | **122.96 / 49.54** |
| `block-fill-7` x (plot-local) | 949 | **801.87** | **566.46** |
| `plan-profile` (plot-local) | `0, 212.76` 1030.92 × 92.88 | **871.09** × 92.88 | **615.36** × 92.88 |
| `trace-power` / `trace-hr` | 1032 × 432 | **872 × 432** | **616 × 432** |
| `xlabel-slot-0` / `slot-5` (plot-local) | `-50` / `982`, 444, 100 × 14 | **`-42.25` / `829.75`** 84.5 × 14 | **`-29.84` / `586.16`** 59.69 × 14 |
| `xlabel-0:00` / `xlabel-50:00` label box (slot-local) | 26, 0, 48 × 14 | 18.25, 0, 48 × 14 | 5.84, 0, 48 × 14 |
| `xlabel-0:00` / `xlabel-50:00` ink x (frame) | 318.44 / 1347.71 | **318.44 / 1187.71** | **318.44 / 931.71** |
| `hrtick-60 … 200` x (chart-local, 48 × 14) | 1104 | **944** | **688** |
| `axis-hr-unit` x (chart-local, 110 × 14) | 1042 | **882** | **626** |
| `hrtick` / `axis-hr-unit` box right edge (frame) | 1416 | **1256** | **1000** |
| `facts` / `devices` / `snapshot` box w | 1152 / 1152 / 1152 | **992** | **736** |
| body ink widths (facts / devices / snapshot) | 455.86 / 444.86 / 501.88 | unchanged (1 line) | unchanged (1 line, 234.12 slack) |
| `action-export` x, y (200 × 40) | 1216, 812 | **1056**, 812 | **800**, 812 |
| `scrim` | `0, 0` 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `cmp / dialog — form` | `517, 313` 406 × 274 | **`437`**, 313 | **`309`**, 313 |
| `dialog-body` | `541, 363` 358 × 136 | **`461`**, 363 | **`333`**, 363 |
| dialog `head` title / close (dialog-local) | `24, 18` 320 × 24 / 338, 0 20 × 24 | unchanged | unchanged |
| dialog `body` / `actions` (dialog-local) | 24, 50 358 × 136 / 24, 202 358 × 48 | unchanged | unchanged |

At every width the content right edge is `frame − 24` (1416 / 1256 / 1000), the plot right edge is
`chart − 56` (chart-local 1096 / 936 / 680), the HR furniture box ends on the content edge, and the
dialog re-centres with its 358 body keeping the 24 px card inset (x = 541 / 461 / 333).

**Off-canvas clones — 8 created / 8 deleted** (`TMP-EF-1280`, `TMP-EF-1024`, `TMP-EX-1280`,
`TMP-EX-1024`, `TMP-ED-1280`, `TMP-ED-1024`, `TMP-EG-1280`, `TMP-EG-1024`, created after the final
write at x 6000 / 7600, y = the source frame's y, measured in a call separate from creation and from
the writes, then deleted):

| clone | nodes | box out frame vis / all | ink out frame | ink pairs vis / all | wraps |
|---|---|---|---|---|---|
| Export failed @1280 / @1024 | 157 | 0 / 1 | 0 | 0 / 4 | 0 |
| Export @1280 / @1024 | 152 | 0 / 1 | 0 | 0 / 3 | 0 |
| Exported @1280 / @1024 | 158 | 0 / 1 | 0 | 0 / 4 | 0 |
| Exporting @1280 / @1024 | 153 | 0 / 1 | 0 | 0 / 4 | 0 |

- **Box out of frame (all) 1** on every clone: the hidden header `subtitle` box (1036 wide at x 324 →
  ends 1360 > 1280 / 1024). Hidden, paints nothing; at 1440 the same box ends at 1360 inside the frame.
  It is the one known non-visible overflow; 0 visible boxes outside the frame.
- **Visible box out of parent is unchanged from the 1440 source** (same list at source and clone):
  transparent `xlabel-slot-0` / `-5` overhang `plot` by 50 px by design (they centre the 48-wide labels
  on the plot's left edge and its scaled right end); button `label` boxes sit 0.8 px below their
  40/48-high buttons (`action-export`, `btn-1`, `btn-2`, `btn-full`); on `Export — laptop` `opt-3`'s
  `Text` is 120 wide in a 119.33 option board; on `Exported — laptop` `file-where` sits 2 px below the
  136-high `dialog-body`. All pre-existing at the drawn size; the slot overhang is the documented chart
  mechanism.
- **Ink pairs all 4** (3 on `Export — laptop`), every pair has a hidden member (`slot-hint` × `contents`,
  hidden `Text` × `cause`, 2 × hidden void-row `label` × visible dialog `label`) and the same pairs
  exist on the 1440 source; **0 visible pairs**.
- **Wraps 0** at both widths: every visible text keeps its box and ink size (all text ink signatures
  identical to the 1440 baseline except the three nav-rail icon glyphs in the next bullet). Longest
  visible text ink is `snapshot` 501.88 in the 736-wide box; dialog title 320-wide box unchanged.
- **Clone-only icon glyph delta:** the three nav-rail icons `▮`, `◷`, `◈` re-measure differently in the
  clone (`18 / 12.96 / 19.96 × 30.58` at source → `15.08 / 15.08 / 16.88 × 26.86`), boxes stay
  24 × 24 at `26, 32 / 128 / 176`. No box moves and the source frames still read the baseline ink
  (0 ink diffs after cleanup); a clone glyph-measurement artifact, not a layout change.

**Cleanup.** All 8 `TMP-` clones removed; page back to **170 roots**, **0 `TMP-`**, **625 interactions**
(506 / 85 / 34), **0 dangling**; source frames re-read in a later call: 157 / 152 / 158 / 153 nodes
incl. frame, 7 added boards each, **0 geometry / 0 ink / 0 text-visibility diffs** against the
pre-write baseline on all four, frames unchanged at their drawn boxes (`flex = null`, 10 direct
children); no export files written to `docs/penpot/exports`.

**Findings (left open, not created here).**

- **Hidden header `subtitle` box keeps its 1036 width at every width** (it is inside the flex header's
  `title-block`; its box did not follow `leftright`) — hidden, paints nothing; at 1280 / 1024 it extends
  to frame x 1360 and therefore counts as a hidden box out of frame. Same as `L11 Summary details`.
- **`dialog-body` is a frame-level sibling, not a child of the dialog** — both use `center`/`top`
  (the `top` vertical keeps y 313 / 363 on the fixed 900-high laptop frames; the dialog does not
  recenter vertically). Same rule and open limitation as `DSN-06 · Duplicate ride — laptop`; a future
  height-fluid dialog needs a different anchor.
- **`dialog-body`'s own children remain absolute `left`/`top`** because its 358 × 136 box never resizes
  (it sits inside the fixed 406 dialog); their current widths are future work if the dialog cap changes.
- **Pre-existing overflows unchanged:** button `label` boxes 0.8 px below their buttons (all four
  frames), `opt-3/Text` 120 in 119.33 (`Export — laptop`), `file-where` 2 px below `dialog-body`
  (`Exported — laptop`).
- **Clone-only nav-rail icon glyph ink delta** (`▮`, `◷`, `◈` boxes 24 × 24, ink re-measured in the
  clone; source unaffected).
- **Masters untouched** (`screen-header`, `nav-rail`, `dialog`, `button-secondary`; the two shell
  hairline overrides and all chart/body constraints are per-frame or per-copy).

**Traps this pass measured.**

- **`chart.insertChild(0, plot)` after setting the new board's constraints resets them to `left`**:
  the `leftright` write made before `insertChild` read back `left` in the next call; the same write
  after `insertChild` stuck. Order that works: append → `resize` / `fills = []` / `clipContent` →
  `insertChild(0)` → constraints.
- **An x-label appended to `plot` instead of its slot lands at plot-local `26, 0`** (all six overlap
  at the plot origin); the fix is `slot.appendChild(label)` and re-write the label's `center`
  constraint **after** the reparent (a constraint set on the label before the move read back `left`
  after `appendChild` into the slot).

### DSN-11 · File — laptop — frame-level + nested constraints, 1280 and 1024 measured — 2026-12-15

Card `t_27336f8e`. File `V01.1`, page `Page 1`. One root board, `frame.flex = null` with every
direct child `left`/`top` when opened — not already responsive, not skipped: `DSN-11 · File —
laptop` (`438, 59328`, 1440 × 900, **139 nodes** incl. frame, 17 direct children, 5 interactions
in the hidden `cmp / nav-rail`). Page **170 roots**, **0 `TMP-`**, **625 interactions**
(506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited.

**Mechanism.** The frame stays layout-less and takes constraints alone; the body is a single
content column (`x 264 … frame − 24`, 1152 → **992 → 736**) of pref rows, section labels and notes:

- **Direct frame children (17, 16 nodes written)** — 13 `leftright`/`top`: `cmp / screen-header`,
  9 × `cmp / pref-row-wide`, 3 × `ss-note`; `cmp / nav-rail` `left`/`topbottom` (hidden, 240 fixed);
  the three `cmp / section-label` instances stay `left`/`top` (464-wide box at `x 264`, not
  column-spanning; see findings). Direct histogram: `leftright/top` 13, `left/topbottom` 1,
  `left/top` 3.
- **Shell instance overrides (2)** — `cmp / screen-header/bottom-rule` `leftright`/`top`;
  `cmp / nav-rail/nav-edge` `left`/`topbottom`. The header master is a flex row (`dir row`, left
  padding 264, right 24), so its own layout absorbs the resize: `title-block` 1136 → **976 → 720**
  (`fill`, leftMargin 16), `title` ink 120.54 × 32.06 stays one line. The hidden `menu-slot` and
  `subtitle` do not follow (see findings).
- **`pref-row-wide` ×9 (same write set on all nine rows)** — root `leftright`/`top`; inside each
  row the flex column's `void-row` is already `fill` and the row's `label-block` stays `fix` 300
  with its drawn 80 px leftMargin; the `value-block` gets `layoutChild.horizontalSizing` **`fix` →
  `fill`** (772 → **612 → 356** = row − 380, the 300 label block + 80 gap kept); the absolute
  `value` text (right-aligned) gets `leftright`/`top` (772 → **612 → 356**, its ink keeps its
  right edge at `frame − 24`: 1416 → **1256 → 1000**); the absolute `divider` gets `leftright`/`top`
  (1152 → **992 → 736**). `label-block` (300) keeps its drawn box; the hidden `chevron` stays at its
  drawn absolute offset (already outside the frame at 1440).
- **`ss-note` ×3** — `leftright`/`top`: 1152 × 18 / 18 / 16 → **992** → **736**; inks 570.03 /
  647.93 / 444.84 × 16.83 / 16.83 / 14.25 stay one line (736 box gives ≥ 88 px slack at 1024).
- **`section-label` ×3** — unchanged `left`/`top`: 464 × 20 at `x 264` (ends 728 < frame 1024; the
  master's `label` is already `leftright`, ink 42.91 / 99.84 / 65.17). A `leftright` write on the
  464 box would keep insets 264 / 712 and shrink it to **48 px at 1024**, wrapping
  `LAPS AND TARGETS`.

**Writes.** **68 constraint property writes on 34 pre-existing nodes** (34 horizontal + 34
vertical: header, `bottom-rule`, `nav-rail`, `nav-edge`, 9 row roots, 9 `value`, 9 `divider`,
3 `ss-note`) + **9 `layoutChild` writes** on 9 nodes (`value-block` `fix` → `fill`). No new node,
no reparent, no `resize`, no drawn node moved; node count stays **139** (17 direct).

**Drawn-size read-back.** Baseline snapshot of all 139 nodes incl. frame before the first write
(stored in plugin `storage` under `t_27336f8e_base`), diffed by id after the writes and again after
the clones were deleted: **0 geometry diffs, 0 ink diffs, 0 text / fill / stroke / visibility /
opacity diffs, 0 missing**; 34 constraint-changed nodes; frame stays at `438, 59328`, **1440 ×
900**, `flex = null`, 17 direct children.

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` x, w | 280, 1136 | 280, **976** | 280, **720** |
| header `title` ink | 120.54 × 32.06 | unchanged (1 line) | unchanged (1 line) |
| hidden header `menu-slot` x (40 × 40) / 3 dots x | 1376 / 1395 | **1376 / 1395** (out of frame, hidden) | **1376 / 1394** (out of frame, hidden) |
| hidden header `subtitle` box (x, w) | 280, 1036 (ends 1316) | 280, 1036 (out of frame, hidden) | 280, 1036 (out of frame, hidden) |
| `cmp / nav-rail` / `nav-edge` (hidden) | 240 × 900 / 1 × 900 | unchanged | unchanged |
| 9 × `cmp / pref-row-wide` (x, w) | `264`, 1152 × 56 | `264`, **992 × 56** | `264`, **736 × 56** |
| row `label-block` / `value-block` x (row-local), w | 0 / 380, 300 / 772 | 0 / 380, 300 / **612** | 0 / 380, 300 / **356** |
| row `value` box w / ink right edge (frame) | 772 / 1416 | **612** / **1256** | **356** / **1000** |
| longest `value` ink (`one resolved source per metric, both raw sources in the log`) | 318.07 | 318.07 (1 line) | 318.07 (1 line, 37.93 slack) |
| row `divider` | 1152 × 1 | **992 × 1** | **736 × 1** |
| 3 × `cmp / section-label` box (x, w) | `264`, 464 × 20 | unchanged (`264`, 464) | unchanged (`264`, 464) |
| `ss-note` box w | 1152 (h 18 / 18 / 16) | **992** | **736** |
| `ss-note` ink (w × h) | 570.03 / 647.93 / 444.84 × 16.83 / 16.83 / 14.25 | unchanged (1 line) | unchanged (1 line) |

At every width the content right edge is `frame − 24` (1416 / 1256 / 1000) and the rows' dividers
and value inks end on it; the 300 label column and 80 px gap are unchanged, every value stays one
line and right-flush.

**Off-canvas clones — 2 created / 2 deleted** (`TMP-FILE-1280`, `TMP-FILE-1024`, created after the
final write at x 6000 / 7600, y 59328, measured in a call separate from creation and from the
writes, then deleted):

| clone | nodes | box out frame vis / all | ink out frame | ink pairs vis | wraps | ink diffs |
|---|---|---|---|---|---|---|
| `TMP-FILE-1280` | 139 | 0 / 14 | 0 | 0 | 0 | 0 |
| `TMP-FILE-1024` | 139 | 0 / 14 | 0 | 0 | 0 | 0 |

- **0 visible boxes out of the frame** at both widths. All 14 non-effective boxes are hidden: the
  header `subtitle` (1036 wide, ends 1316), hidden `menu-slot` at x 1376 plus its 3 `dot` children
  (3 × 3 at x 1395 / 1394, inside the hidden parent), and the 9 hidden row `chevron`s at row-local
  x 1772 (24 × 56, already outside the 1440 frame at drawn size).
- **0 ink diffs, 0 wraps, 0 visible ink pairs**: every visible text keeps its drawn ink box at both
  widths (all 9 values, 3 notes, 3 section labels, header title); the widest row ink is 318.07 in
  the 356-wide value block at 1024.

**Findings — left open, not created here.**

- **Hidden children do not follow the resize** (same note as the §8 re-read): on this frame the
  header `subtitle` box keeps width 1036 and the header `menu-slot` (with its 3 dots) keeps x 1376,
  so at 1280 / 1024 they sit outside the frame; both the slot and the subtitle are hidden and paint
  nothing. The 9 row `chevron`s are hidden and sit at row-local x 1772 — already outside the frame
  at 1440. None is visible.
- **`cmp / nav-rail` is hidden on this frame** (pre-existing: the sheet is drawn with the header
  only, rail box left at 0…240). Its `left`/`topbottom` and `nav-edge` writes were applied per the
  shell rule; as a hidden child it stays at 240 × 900 on a resize.
- **3 × `cmp / section-label` stay a fixed 464-wide box** at `x 264` — not column-spanning and
  narrower than the content column; ends 728 at 1024 with the longest ink 99.84. Widening them to
  the column would be a layout change (and `leftright` on the drawn insets would shrink them to
  48 px at 1024), so they were left `left`/`top`.
- **Pre-existing geometry unchanged:** `label-block` / `value-block` are 56 high inside the
  55-high `void-row` (same family as L07's noted 56-in-55), header `title` ink 32.06 in its 32-high
  box, and `subtitle` / `menu-slot` hidden boxes carried at their drawn coordinates.
- **Masters untouched** (`cmp / screen-header`, `cmp / nav-rail`, `cmp / pref-row-wide`,
  `cmp / section-label`); the shell `bottom-rule` / `nav-edge` overrides and all row constraints are
  per-frame or per-copy writes.

**Cleanup.** Clones `TMP-FILE-1280`, `TMP-FILE-1024` removed; page back to **170 roots**, **0
`TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0
dangling**; source re-read in a later call: 139 nodes incl. frame, 0 geometry / 0 ink / 0
text-visibility diffs, `flex = null`, 17 direct children; no export files written to
`docs/penpot/exports`.

### DSN-02 · Locked — ride continues (phone) · Stale — laptop free ride · Reconnected — laptop ride · Stale — laptop ride — frame-level + nested constraints, 320/480 and 1280/1024 measured — 2026-12-15

Card `t_22abf429`. File `V01.1`, page `Page 1`. Four root boards, all `frame.flex = null` with every
direct child `left`/`top` when opened — none already responsive, none skipped. Page **170 roots**,
**0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0
dangling**; no export; no master edited. **25 new transparent boards** (`ride-column` 1, `plot` 2,
`xlabel-slot-*` 12, `session-cell-*` 10), page shapes 18,977 → **19,002**.

| frame | root x,y | drawn | nodes | direct | interactions |
|---|---|---|---|---|---|
| `DSN-02 · Locked — ride continues` (phone) | `0, 15104` | 390 × 844 | 34 → 34 | 6 | 1 (`button-primary` → `DSN-02 · Stale — phone workout`) |
| `DSN-02 · Stale — laptop free ride` | `438, 7716` | 1440 × 900 | 65 → **66** | 6 → **4** | 1 (`pause` → `DSN-14 · Paused — laptop`) |
| `DSN-02 · Reconnected — laptop ride` | `438, 6768` | 1440 × 900 | 169 → **181** | 10 | 1 (`pause` → `DSN-14 · Paused — laptop`) |
| `DSN-02 · Stale — laptop ride` | `438, 8664` | 1440 × 900 | 165 → **177** | 10 | 1 (`pause` → `DSN-14 · Paused — laptop`) |

**a · `DSN-02 · Locked — ride continues` (phone, 390 × 844).** Constraints only. 6 direct children:
`clock`, `date`, `card`, `notice-row · info` `leftright`/`top`; `button-primary` and `end-link`
`leftright`/`bottom` (bottom insets kept **88** / **50**; proven on a 390 × 1200 clone). Nested:
`card/card-title` and the 4 `row-*` boards `leftright`/`top`; each row's `value` `right`/`top`
(right inset 0, right-flush ink); `button-primary/button-label` `leftright`/`top`. Fixed left as
drawn: row `dot` (6 × 6), `label` / `sub` (170-wide boxes, longest inks 115.83 / 155.61). The
`notice-row · info` instance needs no internal write: its flex `text-block` is `fill`
(334 → **264 → 424**) and `label` / `cause` fill inside it, `state-hit` 44 × 44 / `state-dot` 8 × 8
keep their offsets. Direct histogram after: `leftright/top` 4, `leftright/bottom` 2.

**Writes a.** **18 constraint property writes on 16 pre-existing nodes** (16 horizontal + 2
vertical: `button-primary`, `end-link`); 0 new nodes, 0 reparents, no resize, no master edit.

| measure | 390 × 844 (drawn) | 320 × 844 | 480 × 844 | 390 × 1200 |
|---|---|---|---|---|
| frame | 390 × 844 | 320 × 844 | 480 × 844 | 390 × 1200 |
| `clock` box x, w | 0, 390 | 0, 320 | 0, 480 | 0, 390 |
| `clock` ink x / centre | 117.84 / 195.0 | 82.84 / 160.0 | 162.84 / 240.0 | 117.84 / 195.0 |
| `date` ink x / centre | 167.17 / 195.0 | 132.17 / 160.0 | 212.17 / 240.0 | 167.17 / 195.0 |
| `notice-row · info` x, w | 16, 358 | 16, **288** | 16, **448** | 16, 358 |
| notice `text-block` x, w (row-local 24) | 40, 334 | 40, **264** | 40, **424** | 40, 334 |
| notice `label` / `cause` ink (1 line) | 54.43 × 16.02 / 91.85 × 14.24 | unchanged | unchanged | unchanged |
| `card` x, w | 24, 342 | 24, **272** | 24, **432** | 24, 342 |
| `card-title` / `row-0…3` w | 302 | **232** | **392** | 302 |
| row `label` / `sub` box x (row-local), w | 16, 170 | 16, 170 | 16, 170 | 16, 170 |
| row `value` box frame x, w (right inset 0) | 234, 112 | **164**, 112 | **324**, 112 | 234, 112 |
| row `value` ink right edge (row 0 / row 3) | 346.0 / 346.0 | **276.0 / 276.0** | **436.0 / 436.0** | 346.0 / 346.0 |
| `button-primary` x, y, w, h (bottom inset 88) | 24, 700, 342, 56 | 24, 700, **272**, 56 | 24, 700, **432**, 56 | 24, **1056**, 342, 56 |
| `button-label` ink x / centre | 156.62 / 195.0 | 121.62 / 160.0 | 201.62 / 240.0 | 156.62 / 195.0 |
| `end-link` x, y, w (bottom inset 50) | 0, 776, 390 | 0, 776, **320** | 0, 776, **480** | 0, **1132**, 390 |
| `end-link` ink x / centre | 172.43 / 195.0 | 137.43 / 160.0 | 217.43 / 240.0 | 172.43 / 195.0 |

**a · Clones (3 created / 3 deleted: `TMP-LOCK-320`, `TMP-LOCK-480`, `TMP-LOCK-390H` at 6000 / 6400
/ 7000, y 15104):** 34 nodes each; box outside frame vis/all **0 / 0**; box outside parent **0**;
ink outside frame **0**; wraps **0**; ink diffs vs 390 **0**. One ink pair `clock × date` (48.4 px²)
is pre-existing at 390 and identical in all three clones (see findings). Height proof: at 390 × 1200
only `button-primary` (y 700 → 1056) and `end-link` (y 776 → 1132) move; insets stay 88 / 50,
everything else keeps its drawn y.

**b · `DSN-02 · Stale — laptop free ride` (1440 × 900).** Same anatomy as `L05 Free ride`: a
centred 592 instrument column at x 424 = `(1440 − 592) / 2`, a 1440 × 64 topbar, a 1440 × 88 bottom
bar, and a 358 × 44 `notice-row · warning` at the top right. Constraints cannot centre a fixed
block, so the L05 mechanism is applied in its post-`t_8c76b6c4` form: one new transparent
**`ride-column`** (`0, 120`, 1440 × 472, `fills = []`, `strokes = []`, `clipContent = false`, flex
**column**, `rowGap 28`, `alignItems center`, `horizontalPadding 24`, `verticalPadding 0`,
`leftright`/`top`) holds `stat-elapsed` (local `424, 0`), `stat-grid` (`424, 180`) and `sim-hint`
(`424, 428`) as **`fill`/`fix` with `maxWidth 592`** — at 1440 / 1280 / 1024 the blocks stay 592
centred (x 424 / 344 / 216), below 640 they shrink together with the 24 px margins.

- **direct (4 nodes, 4 writes on 3 pre-existing + `ride-column`)** — `cmp / ride-topbar` and
  `ride-column` `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; `notice-row · warning`
  `right`/`top` (right inset 24, row stays 358 wide, `text-block` 334 unchanged).
- **ride-topbar instance (3)** — `bottom-rule` `leftright`/`top`; `name-block/name` `leftright`/`top`
  (1116 → **956 → 700**); `cmp / scale-stepper` `right`/`top` (24 inset; hidden on this frame, moves
  1226 → **1066 → 810** with its 8 children).
- **stat-elapsed (2)** — `value`, `sub` `leftright`/`top`; `label` stays `left`.
- **stat-grid (12)** — the 4 cells `scale`/`top` (position + width, 16 px gap scales with them);
  each cell's `label` `leftright`/`top` and `avg` `right`/`top` (16 inset); `value`, `unit`,
  `stale-age` keep their drawn left offsets.
- **sim-hint (1)** — `top-rule` `leftright`/`top`.
- **bottom-bar (8)** — `top-border` `leftright`/`top`; `pause` stays `left` (`32, 20` 168 × 48);
  the 6 device items `right`/`top` with the drawn insets **634 / 558 / 536 / 447 / 425 / 229**
  (`device-dot-0 … device-2`); `cmp / segmented` `right`/`top` (inset 24).

**Writes b.** **30 constraint property writes on 29 pre-existing nodes** (29 horizontal + 1
vertical: `bottom-bar`) + 1 on the new `ride-column`; 1 new transparent board, 3 reparents, 3
`layoutChild` configs, 1 flex config; no resize, no master edit, frame stays `flex = null`.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (topbar-local) | `0, 63` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink | `84, 15.07` 202.71 × 32.06 | unchanged | unchanged |
| `exit` (topbar-local) | `24, 10` 44 × 44 | unchanged | unchanged |
| `cmp / scale-stepper` (hidden, topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `ride-column` (new) | `0, 120` 1440 × 472 | `0, 120` **1280** × 472 | `0, 120` **1024** × 472 |
| `stat-elapsed` | `424, 120` 592 × 152 | `344, 120` 592 × 152 | `216, 120` 592 × 152 |
| `stat-elapsed` `value` box w / ink x | 420 / 424, 154.31 × 88.1 | 420 / **344** | 420 / **216** |
| `stat-elapsed` `sub` box w / ink x | 592 / 424, 181.16 × 19.43 | 592 / **344** | 592 / **216** |
| `stat-grid` | `424, 300` 592 × 220 | `344, 300` 592 × 220 | `216, 300` 592 × 220 |
| 4 cells (local x, y / w) | `0, 0` / `304, 0` / `0, 112` / `304, 112`, 288 × 100 | unchanged (block stays 592) | unchanged |
| cell `label` / `avg` box w, max ink | 180 / 76, 112.1 / 69.08 × 16.83 | unchanged | unchanged |
| `sim-hint` / `top-rule` | `424, 548` 592 × 44 / 592 × 1 | `344, 548` | `216, 548` |
| `bottom-bar` | `0, 812` 1440 × 88 | `0, 812` **1280** × 88 | `0, 812` **1024** × 88 |
| `top-border` (bottom-bar-local) | `0, 0` 1440 × 1 | **1280 × 1** | **1024 × 1** |
| `pause` (bottom-bar-local) | `32, 20` 168 × 48 | unchanged | unchanged |
| device dots/labels x (bottom-bar-local) | 800 / 812 · 898 / 910 · 1009 / 1021 | **640 / 652 · 738 / 750 · 849 / 861** | **384 / 396 · 482 / 494 · 593 / 605** |
| `cmp / segmented` (bottom-bar-local) | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |
| `notice-row · warning` | `1058, 10` 358 × 44 | **898**, 10 | **642**, 10 |

At every width: instrument column centred with equal margins **424 / 344 / 216**, blocks 592 and
cells 288 so nothing inside reflows at 1280 / 1024; `device-2` → `segmented` gap **29** px
(1211→1240 / 1051→1080 / 795→824); `segmented` right edge `frame − 24`; `notice-row · warning`
right inset 24 (right edge 1416 / 1256 / 1000) with its `text-block` 334.

**b · Clones (2 created / 2 deleted: `TMP-FREE-1280`, `TMP-FREE-1024` at 6000 / 7600, y 7716):**
66 nodes each; box outside frame vis/all **0 / 0**; box outside parent vis/all **0 / 0**; ink
outside frame **0**; ink pairs **0**; wraps **0**; ink changed **0**.

**c · `DSN-02 · Reconnected — laptop ride` (1440 × 900)** and **d · `DSN-02 · Stale — laptop
ride` (1440 × 900)** — the ride shell of `L03 Ride` / `L09 Notice rail`: a fixed 360 stats column
at x 32, a right column `x 424 … frame − 32` (984 → **824 → 568**), a 1440 × 64 topbar, a 1440 × 88
bottom bar, and a 358 × 44 notice row pinned at the top right (c `notice-row · success`, d
`notice-row · warning` at `1058, 10` = right inset 24). Constraints carry the shell and the column
widths; transparent wrapper boards carry the three parts a constraint cannot express (plot box,
x-label slots, session cells):

- **direct (6 write nodes each)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`
  `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; `notice-row · success` / `· warning`
  `right`/`top`. `cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue` stay `left`/`top`
  (fixed 360 column). Direct histogram c and d: `leftright/top` 4, `left/top` 4,
  `leftright/bottom` 1, `right/top` 1.
- **ride-topbar instance (3 each)** — `bottom-rule` `leftright`/`top`; `name-block/name`
  `leftright`/`top` (1116 → **956 → 700**); `cmp / scale-stepper` `right`/`top` (24 inset; visible
  here) 1226 → **1066 → 810**; `exit` stays `24, 10` 44 × 44.
- **bottom-bar (3 each)** — `top-border` `leftright`/`top`; `device-chips` `right`/`top` (inset
  200) 860 → **700 → 444** (380 × 32, its 6 items ride along); `cmp / segmented` `right`/`top`
  (24 inset) 1240 → **1080 → 824**; `pause` stays `32, 20` 168 × 48.
- **graph `leftright`/`top`** — new transparent **`plot`** board at `fills = []`, `strokes = []`,
  `clipContent = false`, inserted at graph index 0, `leftright`/`top` with right inset **88**
  (984 → **824 → 568** graph, plot 832 → **672 → 416**): c at graph-local **`64, 51`, 832 × 422**
  (covers the data region y 51…447 including the gap markers, and the x-label row to y 473); d at
  **`64, 78`, 832 × 395**. Inside both: 9 `grid-*` `leftright`/`top`; the 17 data shapes `scale`/
  `top` (`block-fill-1…7`, `block-line-1…6`, `plan-profile`, `cursor`, `trace-power`, `trace-hr`);
  c additionally the 4 gap markers `gap-hole`, `gap-edge-l`, `gap-edge-r`, `gap-dot` `scale`/`top`
  (gap stays at 63.4 % of the plot: `gap-hole` x 959 → **868.42 → 723.5**, w 5 → **4.04 → 2.5**;
  `gap-dot` x 970 → **877.31 → 729**, w 6 → **4.85 → 3**). Six new transparent
  **`xlabel-slot-0…5`** inside `plot` at plot-local x `-83 / 83 / 250 / 416.2 / 582.6 / 749`,
  y c **408** / d **381**, 166 × 14, `scale`/`top`, each holding its `xlabel-*` at slot-local
  `67, 0` (32 × 14 box kept, `center`/`top`). Outside the plot: `rail` and `rail/rail-rule`
  `leftright`/`top`; the 8 `hrtick-60…200` and `axis-hr-unit` `right`/`top` (inset 8) 1328 →
  **1168 → 912**; `tick-0…400` and `axis-power-unit` stay `left`/`top`.
- **overview instance (15 each)** — `block-0…6`, `ov-label-0…6`, `position` `scale`/`top`.
- **session — 5 new transparent `session-cell-0…4` boards each** at session-local x
  `0 / 197 / 394 / 591 / 788`, y 0, **196 × 64**, `scale`/`top`; inside each the `-label` and
  `-value` `leftright`/`top` (196 → **164.13 → 113.14**) and the `-unit` (cells 1–4) `left`/`top`
  — the L09 wrapper rule, so the unit keeps its drawn offset after the value ink: gap
  **3.27 / 4.27 / 3.18 / 2.89 px** at every width. (Bare `scale` on the 14 texts, L03's first pass,
  overlaps `min` with `12:30` by 7.03 px at 1280 and 21.07 px at 1024; confirmed on a temporary
  read-only clone of `L03 Ride` at 1024, created and removed.)
- **notice-row instance** — right-anchored 358 × 44, `text-block` 334 stays; no internal write.

**Writes c / d.** c: **85 constraint property writes on 84 pre-existing nodes** (84 horizontal + 1
vertical: `bottom-bar`) **+ 24 on 12 new transparent boards** (`plot` 2, 6 × `xlabel-slot` 12,
5 × `session-cell` 10) = **109 constraint property writes on 96 nodes**; 12 new nodes, **50
reparents** (30 shapes into `plot`, 6 `xlabel-*` into slots, 14 texts into the 5 cells). d: **81 on
80 pre-existing nodes** (80 horizontal + 1 vertical) **+ 24 on 12 new boards** = **105 constraint
property writes on 92 nodes**; 12 new nodes, **46 reparents** (26 into `plot`, 6 labels, 14
texts). No resize, no frame flex layout, no master edit.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink | `84, 15.07` 202.71 × 32.06 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88 / 232 / 316 / 436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | c `64, 51` 832 × 422 · d `64, 78` 832 × 395 | **672 wide**, same y / h | **416 wide**, same y / h |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `block-fill-7` | 166 / 67 wide (h 98.84 / 139.44) | **134.08 / 54.12** | **83 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` | 832 × 90.9 | **672 × 90.9** | **416 × 90.9** |
| `trace-power` / `trace-hr` | 832 × 353 | **672 × 353** | **416 × 353** |
| c: `gap-hole` x / w · `gap-dot` x / w | `959` / 5 · `970` / 6 | **`868.42` / 4.04 · `877.31` / 4.85** | **`723.5` / 2.5 · `729` / 3** |
| `xlabel-slot-0` / `-5` frame x (local −83 / 749), w | `405` / `1237`, 166 × 14 | **`420.96` / `1092.96`, 134.08** | **`446.5` / `862.5`, 83** |
| `xlabel-0…5` ink x starts | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · 609.79 · 744.67 · 878.91 · 1013.31 · 1147.71 | 478.44 · 558.71 · 642.21 · 725.31 · 808.51 · 891.71 |
| `tick-0…400` | `424, y` 56 × 14 | unchanged | unchanged |
| `axis-power-unit` | c `-1024, 154` (pre-existing defect, see findings) · d `464, 154` 60 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` | `1328, y` 72 × 14 | **1168** | **912** |
| `rail` / `rail-rule` (graph-local) | 984 / 984 | **824 / 824** | **568 / 568** |
| `cmp / overview` | `424, 596` 984 × 64 | `424, 596` **824** × 64 | `424, 596` **568** × 64 |
| `block-0` / `block-2` / `block-6` | 196.8 / 59.04 / 78.72 | **164.8 / 49.44 / 65.92** | **113.6 / 34.08 / 45.44** |
| `ov-label-6` x (frame) / `position` x (local), w | `1329.28` / `1161`, 2 | **`1182.08` / `1041.16`, 1.67** | **`946.56` / `849.42`, 1.15** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `session-cell-0…4` x (session-local), w | `0 / 197 / 394 / 591 / 788`, 196 | **`0 / 164.97 / 329.93 / 494.9 / 659.87`, 164.13** | **`0 / 113.72 / 227.43 / 341.15 / 454.86`, 113.14** |
| `session-cell-4` frame x, w | `1212`, 196 | **`1083.87`, 164.13** | **`878.86`, 113.14** |
| `cell-4-value` ink x / `cell-4-unit` ink x | 1212 / 1273 | **1083.87 / 1144.87** | **878.86 / 939.86** |
| unit ink gap after value (cells 1–4) | 3.27 / 4.27 / 3.18 / 2.89 | same | same |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / **1280 × 1** | **1024** × 88 / **1024 × 1** |
| `pause` (bottom-bar-local) | `32, 20` 168 × 48 | unchanged | unchanged |
| `device-chips` (bottom-bar-local), w | `860`, 380 × 32 | **`700`**, 380 | **`444`**, 380 |
| `cmp / segmented` (bottom-bar-local) | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |
| c `notice-row · success` / d `notice-row · warning` | `1058, 10` 358 × 44 | **898**, 10 | **642**, 10 |

At every width: graph / overview / session right edge = `frame − 32` (1408 / 1248 / 992); hrtick
and `axis-hr-unit` right inset 8 (plot right 1368 / 1208 / 952 → hrtick x 1328 / 1168 / 912);
`segmented` right inset 24; `device-chips` right inset 200 with the drawn 0 px gap to `segmented`
(chips right 1240 / 1080 / 824); widest gap between x-label inks **58.52 px** at 1024 (chart law
48); session labels (max ink 64.39) and values (max 58.11) fit the 113.14-wide cell at 1024.

**c / d · Clones (4 created / 4 deleted: `TMP-RECON-1280`, `TMP-RECON-1024` at 6000 / 7600, y 6768;
`TMP-STALER-1280`, `TMP-STALER-1024` at 6000 / 7600, y 8664):**

| clone | nodes | box out frame vis / all | box out parent vis | ink out frame | ink pairs vis | wraps | ink changed |
|---|---|---|---|---|---|---|---|
| `TMP-RECON-1280` | 181 | 1 / 1 | 4 | 1 | 0 | 0 | 0 |
| `TMP-RECON-1024` | 181 | 1 / 1 | 5 | 1 | 0 | 0 | 0 |
| `TMP-STALER-1280` | 177 | 0 / 0 | 3 | 0 | 0 | 0 | 0 |
| `TMP-STALER-1024` | 177 | 0 / 0 | 4 | 0 | 0 | 0 | 0 |

- **`TMP-RECON`: box out of frame 1 and ink out of frame 1 at both widths = the pre-existing
  `graph/axis-power-unit`** (frame x −1024, ink 46.63 × 14.24 at `-1024, 153.78`); it is also out of
  its `graph` parent at the drawn size. See findings and card `t_35cd8d28`.
- **Box out of parent** is identical to the drawn 1440 frame on both: pre-existing
  `interval-queue/cmp / current/main-row/name-block/current-sub` (18-high box in the 40-high
  `name-block`, +2 px), the two **transparent** `xlabel-slot-0` / `-5` centred on the plot edges
  (overhang plot by 83 px at 1440 → 67.04 at 1280 → 41.5 at 1024; slot-5 right edge 1403 / 1227.04 /
  945.5 stays inside `graph` 1408 / 1248 / 992), and c's `axis-power-unit`. The 5th at 1024 is
  box-only: `session/session-cell-4/cell-4-unit` overhangs its 113.14 wrapper by 7.86 px, ink ends
  inside (same as L09).
- **0 visible ink pairs, 0 wraps, 0 ink changes** at 1280 and 1024 on both frames: every text keeps
  its drawn ink width and height; traces and `plan-profile` scale horizontally only (heights 353 /
  90.9 unchanged), block fills scale x/w only.

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (34 / 65 /
169 / 165 = 433 nodes incl. frames, stored in the plugin `storage` under `t_22abf429_base`), diffed
by id after the writes, after the clones were deleted and in a later call: **0 geometry diffs, 0 ink
diffs, 0 text / fill / stroke / visibility / opacity diffs, 0 missing** on all four; only constraint
values differ; **25 added nodes** (all transparent boards: `ride-column` 1, `plot` 2,
`xlabel-slot-*` 12, `session-cell-*` 10). Frames stay at their drawn boxes, `flex = null`; direct
children 6 / 4 / 10 / 10.

**Findings — left open, not fixed here (1440 boxes frozen; one follow-up card).**

- **`DSN-02 · Reconnected — laptop ride`: `axis-power-unit` ("Power (W)") is visible and sits
  1024 px left of the frame** at every width (graph-local −1448, 66; frame-local −1024, 154; ink
  46.63 × 14.24 at −1024, 153.78). Sibling `DSN-02 · Stale — laptop ride` has the same layer at
  graph-local `40, 66` (frame 464, 154) and L03 / L09 at `64, 58`. Pre-existing; box kept as drawn
  here; follow-up card **`t_35cd8d28`**.
- **`DSN-02 · Locked — ride continues`: pre-existing ink pair `clock × date`** — `clock` ink 88.1
  high in its 78-high box (overshoot 10.1), ink bottom 194.65 against `date` ink top 193.78 →
  0.87 × 55.66 = 48.4 px² at 390, 320, 480 and 390 × 1200 alike.
- **`Locked — ride continues`, row boxes overlap at 320 while ink clears** — `sub` box (row-local
  16…186) and `value` box (120…232) overlap 66 px; widest `sub` ink ends at 171.61 and the narrowest
  `value` ink starts at 198.95 → 27.34 px ink gap. Boxes stay drawn; `label`/`sub` fixed `left`
  (170) and `value` fixed `right` (112) is the family rule.
- **Bottom insets on the phone are kept as drawn (88 / 50)**, not the 16 px display inset — the
  frame has no bottom bar; the button and the end link sit at their drawn y and only move down on a
  taller frame (proven at 390 × 1200). `card` and the notice row stay top-anchored.
- **`plot` boxes differ per frame by design** — c 832 × 422 at `64, 51` (needs to cover the gap
  markers at graph-local y 51); d 832 × 395 at `64, 78`. Both transparent, `clipContent = false`,
  graph index 0; ticks, hrtick and axis labels stay siblings outside the plot.
- **Hidden `cmp / scale-stepper` on the free ride follows the resize** (1226 → 1066 → 810 with its 8
  children, `visible = false`, paints nothing); on both ride frames it is visible and lands on the
  24 px right inset at every width.
- **L03's bare `scale` session cells were not copied**: the 5 `session-cell-*` wrappers (L09 rule)
  keep the value/unit ink gap at every width; L03 and the DSN-10 ride frames still carry bare
  `scale` (recorded in L09's findings, untouched here).
- **Masters untouched** (`cmp / ride-topbar`, `cmp / notice-row`, `cmp / overview`, `cmp /
  segmented`, `cmp / stat-*`, `cmp / current`, `cmp / scale-stepper`); all writes are frame or
  per-copy overrides. `notice-row · warning` on the free ride keeps `state-hit` 44 × 44,
  `state-dot` 8 × 8 and its `text-block` 334 at drawn offsets.
- **No frame carries a flex layout** (`flex = null` on all four); the only new flex container is the
  transparent `ride-column` on `Stale — laptop free ride`.

**Cleanup.** All 9 clones (`TMP-LOCK-320`, `TMP-LOCK-480`, `TMP-LOCK-390H`, `TMP-FREE-1280`,
`TMP-FREE-1024`, `TMP-RECON-1280`, `TMP-RECON-1024`, `TMP-STALER-1280`, `TMP-STALER-1024`) and the
read-only L03 probe clone removed; page back to **170 roots**, **0 `TMP-`**, **625 interactions**
(506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; source re-read in later
calls: 34 / 66 / 181 / 177 nodes, 0 geometry / 0 ink / 0 text-fill-stroke-visibility-opacity diffs,
frames `flex = null`; the 4 interactions (`button-primary` → `DSN-02 · Stale — phone workout`, 3 ×
`pause` → `DSN-14 · Paused — laptop`) kept; no export files written to `docs/penpot/exports`.

### Defect fix — DSN-02 · Reconnected — laptop ride: `axis-power-unit` to the plot-left edge (frame-local 488, 154) — 2026-12-15

Follow-up to `t_22abf429` (card `t_35cd8d28`). Frame `DSN-02 · Reconnected — laptop ride` (root
`438, 6768`, 1440 × 900, file V01.1, page `Page 1`), 181 nodes, `flex = null` unchanged.

**Write (1 node, no new shape).** `graph/axis-power-unit` (`Power (W)`, text, box 60 × 14, fill
`#a7b1c0`, constraints `left` / `top` unchanged) moved with `setParentXY` from graph-local
`-1448, 66` to **graph-local `64, 66`** = frame-local `488, 154` (page `926, 6922`), keeping its
60 × 14 box. Still a direct child of `graph` (index 19, above the transparent `plot` board at
graph-local 64, 51 — not reparented into it). Ink 46.63 × 14.24 at frame-local `488, 153.78` (was
`-1024, 153.78`): at 1440 the frame had 1 visible box and 1 ink outside it, both this layer; now 0.

**Family context (left as drawn, not in this card).** 31 `axis-power-unit` layers in the page: 16
ride graphs carry it at graph-local `64, 58` (L03, L09, DSN-01 / 03 / 04 / 10 / 14 / 15), 6 chart
layers at `chart`-local `64, 8` (120 × 14 box; L11, DSN-06, DSN-11 ×4), 7 inside `cmp /
chart-panel` (3 masters + 4 DSN-04 copies, at 34, 45 or 16, 32), the sibling `DSN-02 · Stale —
laptop ride` at `40, 66` (frame-local 464, 154 — ink page 902, 8818), and this frame now at
`64, 66`. The sibling's `40, 66` and the 58 vs 66 `y` split across the ride family are recorded,
not touched.

**Read-back at 1440.** Baseline snapshot of the 181-node subtree before the write, diffed after:
**0 geometry / 0 ink / 0 text · fill · stroke · visibility · opacity diffs** on the other 180 nodes,
0 missing, 0 added; the only change is `axis-power-unit.x` −586 → 926 (`y` 6922, box 60 × 14),
frame stays `438, 6768` 1440 × 900, 181 nodes, `flex = null`. Its box bottom 80 clears the top
`tick-400` box (graph-local y 87) by 7 px and the tick column (x 0…56) is left of it; **0 ink pairs**
for the label against any of the 86 text layers at every width.

**Off-canvas clones, pre-fix and post-fix — 1280 × 900 and 1024 × 900** (`TMP-DSN02B-1280`,
`TMP-DSN02B-1024` before the write, `TMP-DSN02A-1280`, `TMP-DSN02A-1024` after; at `6000 / 6768` and
`7600 / 6768`, measured in the call that created them, deleted): frame-relative pre- vs post-fix
diff = **0 geometry / 0 ink / 0 prop diffs on the other 180 nodes** at both widths.

| width | label box frame-local | label ink frame-local | visible box out of frame | ink out of frame | ink pairs | other nodes geometry diffs |
|---|---|---|---|---|---|---|
| 1440 | 488, 154 (60 × 14) | 488, 153.78 (46.63 × 14.24) | 0 (was 1) | 0 (was 1) | 0 | 0 |
| 1280 | 488.00, 154 (60 × 14) | 488.00, 153.78 | 0 (was 1) | 0 (was 1) | 0 | 0 |
| 1024 | 488.00, 154 (60 × 14) | 488.00, 153.78 | 0 (was 1) | 0 (was 1) | 0 | 0 |

The `left` constraint holds the label at frame-local 488 = graph-local 64 at every width. Ink in the
clones is offset-corrected (drawn box + drawn ink offset) because `textBounds` of text inside
component instances (`cmp / overview`, `session` cells) still reports drawn coordinates after a
frame resize; the plain text layers are read directly.

**Page state after cleanup.** 170 roots, 0 `TMP-`, 19,002 shapes, 625 interactions (506
navigate-to / 85 open-overlay / 34 close-overlay), 0 dangling; sibling `DSN-02 · Stale — laptop
ride` unchanged (`axis-power-unit` still graph-local 40, 66); re-read in a later call; no master
edit, no new node, no export.

### DSN-03 · Notice dialog — phone · Rail — laptop ride · Rail — three notices · Setpoint — laptop ride — frame-level + nested constraints, 320/480 and 1280/1024 measured — 2026-12-15

Card `t_30ef20ef`. File `V01.1`, page `Page 1`. Four root boards, all `frame.flex = null` with every
direct child `left`/`top` when opened — none already responsive, none skipped. Page **170 roots**,
**0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0
dangling**; page shapes 19,002 → **19,038** (**36 new transparent boards**: 12 per laptop ride
frame — `plot` 1, `xlabel-slot-*` 6, `session-cell-*` 5); no export; no master edited. Total
**330 constraint property writes on 323 nodes** (294 on 287 pre-existing nodes + 36 on the 36 new
boards) plus **2 `layoutChild.horizontalSizing` fills** on the phone.

| frame | root x,y | drawn | nodes | direct | interactions |
|---|---|---|---|---|---|
| `DSN-03 · Notice dialog — phone` | `0, 16840` | 390 × 844 | 105 → 105 | 3 | 2 (`slot-primary`, `action-primary` → `DSN-14 · Paused — phone`) |
| `DSN-03 · Rail — laptop ride` | `438, 10560` | 1440 × 900 | 165 → **177** | 9 | 1 (`pause` → `DSN-14 · Paused — laptop`) |
| `DSN-03 · Rail — three notices` | `438, 11508` | 1440 × 900 | 166 → **178** | 9 | 1 (`pause` → `DSN-14 · Paused — laptop`) |
| `DSN-03 · Setpoint — laptop ride` | `438, 12456` | 1440 × 900 | 190 → **202** | 9 | 1 (`pause` → `DSN-14 · Paused — laptop`) |

**a · `DSN-03 · Notice dialog — phone` (390 × 844).** Constraints only. The frame stays
layout-less; its three direct children are constrained: `background-04` and `scrim` `leftright` +
`topbottom`, the dialog instance `leftright` + `top`. `background-04` is already a flex column
(gap 16, padding 16) whose `header` / `gauge` / `progress-bar` are `layoutChild.horizontalSizing =
fill`; `stats` and `spacer` were `fix` and are now **`fill`** (drawn boxes stay 358 at 390).
`bottom-bar` is the column's absolute child (`layoutChild.absolute = true`, y 756) and follows
through its constraints `leftright` + `bottom`; inside the `bottom-bar-3` instance the `bar` surface
is `leftright` + `topbottom` (`bar-edge` was already `leftright`), so the bar and its hairline
follow 320/480 while the two visible `fill` slots (primary/next, 8 px gap) shrink evenly. The dialog
instance stays a flex column; its `head` / `notice-body` / `actions` / `countdown-caption` /
`countdown-track` were already fill and shrank 326 → 256 / 416 with the instance; the track's `fill`
rectangle was `left` → `leftright`.

Per-child constraints written:

| block | children and constraints |
|---|---|
| `DSN-03 · Notice dialog — phone` (direct) | `background-04` `leftright`/`topbottom`; `scrim` `leftright`/`topbottom`; `cmp / notice-dialog` `leftright`/`top` |
| `background-04` (flex column) | `header`, `gauge`, `progress-bar` unchanged `fill`; `stats`, `spacer` `layoutChild.horizontalSizing` `fix` → `fill`; `bottom-bar` `leftright`/`bottom` (absolute child); `bar` inside `bottom-bar-3` `leftright`/`topbottom` |
| `header` | `block-name`, `block-sub` stay `left`; `cmp / segmented` `right` (0 right inset) |
| `gauge` | `gauge-graphic` **`center`** (the 358 × 280 arc group stays a true circle, no horizontal squash); `value-watt`, `unit-watt`, `delta-to-target` `leftright` (centred text keeps centre); `cmp / notice-badge` `right` (8 px inset) |
| `progress-bar` | 7 `seg` rectangles **`scale`**; `ss-overlay` `leftright`; 4 `ss-mark` rectangles **`scale`** (marks stay on their segments) |
| `stats` | 11 right-column children **`right`** (`caption-avg`, `average` ×3, right `unit` ×4, right `current` ×2 — x ≥ 150); 5 `label` rows `leftright`; left column `left` (`caption-now`, `current` ×3, left `unit` ×3) |
| `spacer` | `target-label`, `target-value` `leftright` (right-aligned, keep 16 px right inset); `cmp / scale-stepper` stays `left` |
| `cmp / notice-dialog` (instance) | `leftright`/`top`; `countdown-track/fill` `leftright`; flex children already `fill` (incl. `action-primary`, 326 → 256 / 416) |

**Writes a.** **46 constraint property writes on 42 pre-existing nodes** (4 nodes carry both
properties: `background-04`, `scrim`, `bottom-bar`, `bar`) **+ 2 `layoutChild` fills** (`stats`,
`spacer`); 0 new nodes, 0 reparents, no resize, no master edit.

**390 read-back.** Baseline snapshot of all 105 nodes before the write, diffed in a later call after
the clones were deleted: **0 geometry diffs, 0 ink diffs, 0 text / fill / stroke / visibility /
opacity diffs**; only the 42 nodes' constraint values and the two `layoutChild` fills differ. Frame
stays `390 × 844` at `0, 16840`, `flex = null`, 3 direct children (`leftright/topbottom` 2,
`leftright/top` 1).

**Off-canvas clones — 320 × 844, 480 × 844 and height proof 390 × 1200, measured in calls separate
from the write and from creation, then deleted:**

| block | 390 × 844 (drawn) | 320 × 844 | 480 × 844 | 390 × 1200 |
|---|---|---|---|---|
| frame | 390 × 844 | 320 × 844 | 480 × 844 | 390 × 1200 |
| `background-04` / `scrim` | 390 × 844 | 320 × 844 | 480 × 844 | 390 × 1200 |
| `header` | `16, 16` 358 × 48 | `16, 16` **288** × 48 | `16, 16` **448** × 48 | `16, 16` 358 × 48 |
| `cmp / segmented` frame x (header-local) | `198` (182) | **`128`** (112) | **`288`** (272) | `198` (182) |
| `gauge` | `16, 80` 358 × 280 | `16, 80` **288** × 280 | `16, 80` **448** × 280 | `16, 80` 358 × 280 |
| `gauge-graphic` gauge-local x, w | `0`, 358 | **`−35`**, 358 (arcs frame 59.99…260.01) | **`45`**, 358 (arcs 139.99…340.01) | `0`, 358 |
| `value-watt` ink x / centre | 144.33…245.67 (195) | 108.83…210.17 (**160**) | 189.33…290.67 (**240**) | 144.33…245.67 (195) |
| `cmp / notice-badge` gauge-local x, w | 306, 44 | **236**, 44 (8 inset) | **396**, 44 (8 inset) | 306, 44 |
| `progress-bar` | `16, 376` 358 × 12 | `16, 376` **288** × 12 | `16, 376` **448** × 12 | `16, 376` 358 × 12 |
| `seg` widths (7) | 69 / 69 / 21 / 69 / 21 / 69 / 28 | **55.51 / 55.51 / 16.89 / 55.51 / 16.89 / 55.51 / 22.53** (ends 288) | **86.35 / 86.35 / 26.28 / 86.35 / 26.28 / 86.35 / 35.04** (ends 448) | drawn |
| `ss-overlay` / `ss-mark` (4) | 358; marks 0 / 71 / 165 / 259, 69 wide | 288; marks **0 / 57.12 / 132.74 / 208.36**, 55.51 wide | 448; marks **0 / 88.85 / 206.48 / 324.11**, 86.35 wide | drawn |
| `stats` | `16, 404` 358 × 274 | `16, 404` **288** × 274 | `16, 404` **448** × 274 | `16, 404` 358 × 274 |
| right-column ink (frame): avg caption / right `unit` x | 315.66…335.99 / 312 | **245.66…265.99 / 242** (−70) | **405.66…426 / 402** (+90) | drawn |
| `label` box w (5 rows) | 320 | **250** | **410** | 320 |
| left column ink: `current 218` / `unit W` | 16…52.91 / 58.90…69.11 | unchanged | unchanged | unchanged |
| `spacer` | `16, 694` 358 × 62 | `16, 694` **288** × 62 | `16, 694` **448** × 62 | `16, 694` 358 × 62 |
| `target-value` ink x / right edge (16 inset) | 312.98 / 374 | **242.98 / 304** | **402.98 / 464** | 312.98 / 374 |
| `bottom-bar` | `0, 756` 390 × 88 | `0, 756` **320** × 88 | `0, 756` **480** × 88 | `0, **1112**` 390 × 88 |
| `bar` / `bar-edge` w | 390 / 390 | **320 / 320** | **480 / 480** | 390 / 390 |
| `slot-primary` / `slot-next` x…edge | 24…195 / 203…374 (171 each) | **24…160 / 168…304** (136 each) | **24…240 / 248…464** (216 each) | 24…195 / 203…374 |
| `cmp / notice-dialog` | `16, 288` 358 × 228 | `16, 288` **288** × 228 | `16, 288` **448** × 228 | `16, 288` 358 × 228 |
| dialog inner (`head` / `actions` / body box) | 326 | **256** | **416** | 326 |
| dialog `notice-body` ink (2 lines at drawn) | 316.55 × 37.42 | **257.43 × 55.42, 3 lines** (1.43 px metric overshoot past its 256 box, 14.57 inside dialog edge) | 400.69 × 37.42, 2 lines | 316.55 × 37.42 |
| dialog `action-primary` / `countdown-track/fill` w | 326 / 326 | **256 / 256** | **416 / 416** | 326 / 326 |

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink pairs vis | wraps |
|---|---|---|---|---|---|---|
| source 390 | 105 | 0 / 0 | 3 / 5 | 0 | 3 | 0 |
| `TMP-DSN03-DLG-320` | 105 | 1 / 4 | 4 / 7 | 0 | 3 | body 2 → 3 lines |
| `TMP-DSN03-DLG-480` | 105 | 0 / 0 | 3 / 5 | 0 | 3 | 0 |
| `TMP-DSN03-DLG-390H` | 105 | 0 / 0 | 3 / 5 | 0 | 3 | 0 |

- **Box out of frame at 320 = the transparent `gauge-graphic` group only** (358-wide box centred at
  gauge-local −35, overhanging the gauge/frame 35/19 px); the painted arcs stay inside the frame
  (59.99…260.01). The 4 in `all` are the group, its hidden `base-background`, and the hidden
  `void-sim` + `void-sim/label` (invisible Sim slot, which overhangs the 256-wide actions at 320);
  `gauge-graphic` is a group, not a painted surface.
- **Box out of parent (3 at 390/480/390H, +1 at 320)**: pre-existing at every width —
  `notice-badge/notice-icon/mark` text **L1.50** (the `!` glyph box at −1.5), `spacer/target-label`
  text **T4.00** and `spacer/cmp / scale-stepper` board **T4.00** (both at y −4 in the 62-high
  spacer) — plus the centred `gauge-graphic` group **L35/R35** at 320.
- **3 visible ink pairs at every width, all pre-existing at 390**: `gauge/value-watt × unit-watt`
  20.42 × 17.08 = 348.8 px² and `gauge/unit-watt × delta-to-target` 20.42 × 6.95 = 141.9 px²
  (type overshoot in the 68/20/16-high boxes), and `stats/label × notice-dialog/countdown-caption`
  40.73 × 13.24 = 539.3 px² (a background label showing through under the dialog overlay) — the
  same at 320, 480 and 390 × 1200. **0 ink out of frame; 0 new ink pairs.**
- `scale-stepper/glyph-minus` `−` reads 30.58 high in the clones instead of 36.90 (same 5.80 width,
  centred) — the known fallback-glyph metric (L09), not a wrap.
- **Height proof 390 × 1200:** only `bottom-bar` (y 756 → **1112**), `bar` and `bar-edge` move down
  (390 × 88); header/gauge/progress/stats/spacer/dialog keep their drawn y; `background-04` and
  `scrim` are 390 × 1200. The bar stays flush as drawn (no 16 px inset on this screen; the phone
  inset rule belongs to the bar-2 screens).

**b · `DSN-03 · Rail — laptop ride` · c · `DSN-03 · Rail — three notices` · d · `DSN-03 · Setpoint — laptop ride` (1440 × 900).** All three share the ride shell of `L03 Ride` / `L09 Notice
rail` / DSN-02's ride frames: a fixed 360 stats column at x 32, a right column `x 424 … frame − 32`
(984 → **824 → 568**), a 1440 × 64 topbar, a 1440 × 88 bottom bar, and a notice rail inside the
graph band (variant rows below). Constraints carry the shell and the column widths; transparent
wrapper boards carry the three parts a constraint cannot express (plot box, x-label slots, session
cells):

- **direct (5 nodes, 6 writes each)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`
  `leftright`/`top`; `bottom-bar` `leftright`/`bottom`. `cmp / stat-power`, `stat-target`,
  `stat-trio`, `interval-queue` stay `left`/`top` (fixed 360 column, never resizes). Direct
  histogram all three: `leftright/top` 4, `left/top` 4, `leftright/bottom` 1.
- **ride-topbar instance (3 each)** — `bottom-rule` `leftright`/`top`; `name-block/name`
  `leftright`/`top` (1116 → **956 → 700**); `cmp / scale-stepper` `right`/`top` (24 inset)
  1226 → **1066 → 810**; `exit` stays `24, 10` 44 × 44.
- **bottom-bar (3 each)** — `top-border` `leftright`/`top`; `device-chips` `right`/`top` (inset
  216) 920 → **760 → 504** (304 × 32, its 6 children ride along); `cmp / segmented` `right`/`top`
  (24 inset) 1240 → **1080 → 824**; `pause` stays `32, 20` 168 × 48.
- **graph `leftright`/`top`** — new transparent **`plot`** board at `fills = []`, `strokes = []`,
  `clipContent = false`, inserted at graph index 0, `leftright`/`top` with right inset **88**
  (984 → **824 → 568** graph; plot 832 → **672 → 416**): all three at graph-local **`64, 78`,
  832 × 379** (covers the data region y 78…431 and the x-label row to y 457). Inside: 9 `grid-*`
  `leftright`/`top`; the 17 data shapes `scale`/`top` (`block-fill-1…7`, `block-line-1…6`,
  `plan-profile`, `cursor`, `trace-power`, `trace-hr`). Six new transparent **`xlabel-slot-0…5`**
  inside `plot` at plot-local x `−83 / 83 / 250 / 416.2 / 582.6 / 749`, y **365**, 166 × 14,
  `scale`/`top`, each holding its `xlabel-*` at slot-local `67, 0` (32 × 14 box kept,
  `center`/`top`). Outside the plot: `tick-0…400` and `axis-power-unit` stay `left`/`top`; the 8
  `hrtick-60…200` and `axis-hr-unit` `right`/`top` (inset 8) 904 → **744 → 488**; `rail` and
  `rail/rail-rule` `leftright`/`top`.
- **overview instance (15 each)** — `block-0…6`, `ov-label-0…6`, `position` `scale`/`top`.
- **session — 5 new transparent `session-cell-0…4` boards each** at session-local x
  `0 / 197 / 394 / 591 / 788`, y 0, **196 × 64**, `scale`/`top`; inside each the `-label` and
  `-value` `leftright`/`top` (196 → **164.13 → 113.14**) and the `-unit` (cells 1–4) `left`/`top`
  — the L09 wrapper rule, so the unit keeps its drawn offset after the value ink (drawn offsets
  42 / 43 / 29 / 61; cell-4 unit ink gap after the value **2.89 px** at every width).

**Rail variant rows (the only per-frame difference).**

| variant | element | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|---|
| b `Rail — laptop ride` · c `Rail — three notices` | `rail` / `rail-rule` (graph-local 0) | 984 × 48 / 984 × 1 | **824 × 48 / 824 × 1** | **568 × 48 / 568 × 1** |
| b · c | `notice-row · warning` frame x, w (left 12, right inset 232) | `436`, 740 × 44 | `436`, **580 × 44** | `436`, **324 × 44** |
| b · c | its `text-block` (row-local 24, 5) | 716 × 34 | **556 × 34** | **300 × 34** |
| b · c | `label` / `cause` ink (one line) | 54.43 × 16.02 / 91.85 × 14.24 | unchanged | unchanged (fits 300) |
| c only | `rail-count` frame x, 70 × 16 (`right`, inset 12) | `1326` | **`1166`** | **`910`** |
| c only | `rail-count` ink x / width | 1364.79 / 31.21 × 14.24 | **1204.79** | **948.79** |
| c only | gap `notice-row` right edge → `rail-count` x | 150 (1176 → 1326) | 150 | 150 |
| d `Setpoint — laptop ride` | `rail` / `rail-rule` | 984 × 56 / 984 × 1 | **824 × 56** | **568 × 56** |
| d | `notice-row · warning` frame x, w (left 12, right inset 372) | `436`, 600 × 44 | `436`, **440 × 44** | `436`, **184 × 44** |
| d | its `text-block` | 576 × 34 | **416 × 34** | **160 × 34** (label/cause one line) |
| d | `countdown` frame x, 120 × 26 (`right`, inset 244) | `1044` | **`884`** | **`628`** (caption/track/fill drawn) |
| d | `rail-phase` / `rail-lifecycle` / `rail-tone` frame x, 220 wide (`right`, inset 12) | `1176` | **`1016`** | **`760`** |
| d | those inks (one line) | 86.32 / 111.35 / 44.99 wide | unchanged | unchanged |
| d | gaps: row right → countdown x · countdown right → phase x | 8 (1036 → 1044) · 12 (1164 → 1176) | 8 · 12 | 8 · 12 |

**Writes b / c / d.** b: **93 constraint property writes — 81 on 80 pre-existing nodes** (80
horizontal + 1 vertical: `bottom-bar`) **+ 12 on 12 new transparent boards** (each 1 horizontal;
vertical stays default `top`); 12 new nodes, **46 reparents** (26 shapes into `plot`, 6 `xlabel-*`
into slots, 14 texts into the 5 cells). c: **94 = 82 on 81 pre-existing nodes** (81 horizontal + 1
vertical) **+ 12 new**; 12 new nodes, 46 reparents. d: **97 = 85 on 84 pre-existing nodes** (84
horizontal + 1 vertical) **+ 12 new**; 12 new nodes, 46 reparents. No resize, no frame flex layout,
no master edit.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink | `84, 15.07` 202.71 × 32.06 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88 / 232 / 316 / 436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | `64, 78` 832 × 379 | **672 × 379** | **416 × 379** |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `block-fill-7` | 166 / 67 wide (h 98.84 / 139.44) | **134.08 / 54.12** | **83 / 33.5** |
| `block-line-1…6` w | 1 | **0.81** | **0.5** |
| `plan-profile` | `0, 173.85` 832 × 90.9 | **672 × 90.9** | **416 × 90.9** |
| `trace-power` / `trace-hr` | 832 × 353 | **672 × 353** | **416 × 353** |
| `xlabel-slot-0` / `-5` (plot-local), w | `−83` / `749`, 166 × 14 | **`−67.04` / `604.96`**, 134.08 | **`−41.5` / `374.5`**, 83 |
| `xlabel-0…5` ink x starts | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · 609.79 · 744.67 · 878.91 · 1013.31 · 1147.71 | 478.44 · 558.71 · 642.21 · 725.31 · 808.51 · 891.71 |
| `tick-0…400` / `axis-power-unit` | `0, y` 56 × 14 / `64, 58` 60 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` | `904, y` 72 × 14 | **744** | **488** |
| `rail` / `rail-rule` | 984 / 984 | **824 / 824** | **568 / 568** |
| `cmp / overview` | `424, 596` 984 × 64 | `424, 596` **824** × 64 | `424, 596` **568** × 64 |
| `block-0` / `block-2` / `block-6` | 196.8 / 59.04 / 78.72 | **164.8 / 49.44 / 65.92** | **113.6 / 34.08 / 45.44** |
| `ov-label-6` x (frame) / `position` x (local), w | `1329.28` / `1161`, 2 | **`1182.08` / `1041.16`, 1.67** | **`946.56` / `849.42`, 1.15** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `session-cell-0…4` (session-local x), w | `0 / 197 / 394 / 591 / 788`, 196 | **`0 / 164.97 / 329.93 / 494.9 / 659.87`, 164.13** | **`0 / 113.72 / 227.43 / 341.15 / 454.86`, 113.14** |
| `session-cell-4` frame x, w | `1212`, 196 | **`1083.87`, 164.13** | **`878.86`, 113.14** |
| `cell-4-value` ink x / `cell-4-unit` ink x | 1212 / 1273 | **1083.87 / 1144.87** | **878.86 / 939.86** |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / **1280 × 1** | **1024** × 88 / **1024 × 1** |
| `pause` (bottom-bar-local) | `32, 20` 168 × 48 | unchanged | unchanged |
| `device-chips` (bottom-bar-local), 304 × 32 | `920` | **`760`** (inset 216) | **`504`** |
| `cmp / segmented` (bottom-bar-local) | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |

At every width: graph / overview / session right edge = `frame − 32` (1408 / 1248 / 992); hrtick
and `axis-hr-unit` right inset 8 (plot right 1368 / 1208 / 952 → hrtick x 904 / 744 / 488);
`segmented` right inset 24; `device-chips` right inset 216 with the drawn **16 px** gap to
`segmented` (chips right 1224 / 1064 / 808 → segmented 1240 / 1080 / 824); widest gap between
x-label inks **58.52 px** at 1024 (chart law 48); session labels (max ink 64.39) and values (max
58.11) fit the 113.14-wide cell at 1024.

**Drawn-size read-back.** Baseline snapshot of all four subtrees before the first write (105 / 165 /
166 / 190 = 626 nodes incl. frames, stored in the plugin `storage` under `t_30ef20ef_base`), diffed
by id after the writes, after the clones were deleted and in a later call: **0 geometry diffs, 0 ink
diffs, 0 text / fill / stroke / visibility / opacity diffs, 0 missing** on all four; only constraint
values and the 2 layoutChild fills differ; **36 added nodes**, all transparent boards. Frames stay
at their drawn boxes, `flex = null`; direct children 3 / 9 / 9 / 9.

**b / c / d · Clones (6 created / 6 deleted: `TMP-DSN03-RAIL-1280`, `TMP-DSN03-RAIL-1024` at
6000 / 7600, y 10560; `TMP-DSN03-THREE-1280`, `TMP-DSN03-THREE-1024` at 6000 / 7600, y 11508;
`TMP-DSN03-SET-1280`, `TMP-DSN03-SET-1024` at 6000 / 7600, y 12456):**

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink pairs vis | wraps |
|---|---|---|---|---|---|---|
| `TMP-DSN03-RAIL-1280` | 177 | 0 / 0 | 4 / 4 | 0 | 1 | 0 |
| `TMP-DSN03-RAIL-1024` | 177 | 0 / 0 | 5 / 5 | 0 | 1 | 0 |
| `TMP-DSN03-THREE-1280` | 178 | 0 / 0 | 4 / 4 | 0 | 1 | 0 |
| `TMP-DSN03-THREE-1024` | 178 | 0 / 0 | 5 / 5 | 0 | 1 | 0 |
| `TMP-DSN03-SET-1280` | 202 | 0 / 0 | 2 / 3 | 0 | 2 | 0 |
| `TMP-DSN03-SET-1024` | 202 | 0 / 0 | 3 / 4 | 0 | 2 | 0 |

- **Box out of parent** — b · c: pre-existing `interval-queue/cmp / current/main-row/name-block/
  current-sub` text (18-high box at y 24 in the 40-high `name-block`, **B2.00**), the two
  **transparent** `xlabel-slot-0` / `-5` overhanging the plot by 83 → **67.04 → 41.5** at 1280 /
  1024 (slot-5 right edge frame 1403 / 1227.04 / 945.5 stays inside `graph` 1408 / 1248 / 992),
  and `rail/notice-row · warning` board **B2.00** (44-high row at y 6 in the 48-high rail,
  pre-existing). At 1024 the 5th is box-only: `session/session-cell-4/cell-4-unit` overhangs its
  113.14 wrapper by **7.86 px**, ink ends inside (same as L09). d: visible only the two transparent
  slots (2 / 3); its hidden `cmp / current` subtree adds the pre-existing `current-sub` B2 to
  `all` (3 / 4).
- **0 visible ink pairs new; 0 wraps; 0 ink width changes on real text** at 1280 and 1024: every
  text keeps its drawn ink width and height; traces and `plan-profile` scale horizontally only
  (heights 353 / 90.9 unchanged), block fills scale x/w only. The one pair in b · c is pre-existing
  `graph/hrtick-200 × axis-hr-unit` **16.39 × 1.24 = 20.3 px²** (identical at 1440). d has the same
  pair plus pre-existing `cmp / stat-power/value × delta` (drawn 0.17 px high = 15.5 px² at 1440);
  at the clones the `−` in `−38 W vs target` reads 30.75 high instead of 25.49 → 4.55 px = 414.2
  px², the same clone fallback-glyph metric (`scale-stepper/glyph-minus` `−` 36.90 → 30.58 high,
  same 5.80 width, every laptop clone) — not a reflow or a new pair; the `stat-power` column is
  fixed 360 at x 32 and did not resize.

**Findings — left open, not fixed here (drawn boxes frozen).**

- **`Notice dialog — phone`: 3 visible ink pairs at 390, identical at 320/480/390 × 1200** —
  `gauge/value-watt × unit-watt` 348.8 px², `gauge/unit-watt × delta-to-target` 141.9 px² (type
  overshoot inside their boxes), `stats/label × notice-dialog/countdown-caption` 539.3 px² (screen
  label dimmed behind the dialog overlay). Pre-existing, no new pair.
- **`Notice dialog — phone` at 320: `block-name` ink ends 128.99, `cmp / segmented` starts at frame
  x 128** → **0.99 × 16.02 px** contact. Header content needs 112.99 + 176 = **288.99** in the 288
  column; zero-gap floor frame width **321** (at 480 gap 159.01; at 390, 69.01). Same family
  finding as `11 Notice dialog`; type and control sizes fixed, left as drawn.
- **`Notice dialog — phone` body reflows 2 → 3 lines at 320** (ink 257.43 × 55.42 in its 256-wide
  box, 1.43 px metric overshoot, ends 14.57 px inside the dialog edge; 2 lines at 390 and 480);
  dialog height 228 holds it, 0 other wraps.
- **`Notice dialog — phone` `gauge-graphic`** is a 358-wide circle group kept true by `center`;
  at 320 its **box** is centred at gauge-local −35 (overhangs gauge/frame), painted arcs stay
  59.99…260.01 inside the frame — box only, no visible overflow.
- **`Notice dialog — phone` bottom bar stays flush at y 756** as drawn (inset 0; this screen's bar
  carries no 16 px phone inset); the 390 × 1200 proof moves it to y 1112 and keeps the drawn
  relationship (bar 390 × 88 at the bottom edge).
- **`Setpoint — laptop ride` rail:** `countdown` is a fixed 120 × 26 board `right` (inset 244) and
  keeps its caption/track/fill drawn offsets (no internal write); the row/text-block narrows to
  160 at 1024 and still holds `cause` ink 91.85 one line; gaps 8 (row → countdown) and 12
  (countdown → phase cluster) hold at every width.
- **Hidden children left as drawn**: `Notice dialog — phone` 9 (`base-background`, `count-badge`,
  `count-badge-label`, `cleared-token`, `cleared-num`, `slot-prev`, `slot-prev-label`, `void-sim`,
  `void-sim/label`), `Setpoint` 5 (`cmp / current`, `row-0-num`, `row-0-name`, `row-0-target`,
  `row-0-duration`); visibility unchanged. Laptop frames b · c have 0 hidden.
- **Masters untouched** (`cmp / ride-topbar`, `cmp / notice-row`, `cmp / overview`, `cmp /
  segmented`, `cmp / stat-*`, `cmp / current`, `cmp / scale-stepper`, `cmp / notice-dialog`, `cmp /
  notice-badge`, `bottom-bar-3`); all writes are frame or per-copy overrides.
- **No frame carries a flex layout** (`flex = null` on all four); the only new flex container is
  the pre-existing `background-04` flex column on the phone. All 36 new boards are transparent
  (`fills = []`, `strokes = []`, `clipContent = false`).

**Cleanup.** All 9 clones (`TMP-DSN03-DLG-320`, `TMP-DSN03-DLG-480`, `TMP-DSN03-DLG-390H`,
`TMP-DSN03-RAIL-1280`, `TMP-DSN03-RAIL-1024`, `TMP-DSN03-THREE-1280`, `TMP-DSN03-THREE-1024`,
`TMP-DSN03-SET-1280`, `TMP-DSN03-SET-1024`) removed; page back to **170 roots**, **0 `TMP-`**,
**19,038 shapes**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0
dangling**; source re-read in later calls: 105 / 177 / 178 / 202 nodes, **0 geometry / 0 ink / 0
text-fill-stroke-visibility-opacity diffs**, frames `flex = null` at their drawn boxes, direct
children 3 / 9 / 9 / 9; the 5 interactions (2 × `slot-primary`/`action-primary` → `DSN-14 ·
Paused — phone`, 3 × `pause` → `DSN-14 · Paused — laptop`) kept; no export files written to
`docs/penpot/exports`.

### DSN-05 · Blocks sheet — phone · Zones — phone — frame-level + nested constraints + table column container and mini-plot box, 320/480 and height-proof measured — 2026-12-15

Card `t_68e93f80`. File `V01.1`, page `Page 1`; roots `DSN-05 · Blocks sheet — phone` (`0, 9768`,
**390 × 844**, **98 nodes incl. frame** = 96 pre-existing + 2 new transparent boards; 2 direct
children), `DSN-05 · Zones — phone` (`0, 10636`, **390 × 844**, **73 nodes incl. frame**, 10 direct
children); both `flex = null` and **neither already responsive** (every direct child `left`/`top`
when opened; nothing skipped). Page **170 roots**, **0 `TMP-`**, **625 interactions** (506
navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited. Every
write read back in a later call; the clones were created after the final writes, measured in calls
separate from creation and from the write, and deleted before the closing read-back.

**Mechanism — Blocks sheet — phone (hand-built sheet over a ghost backdrop, 96 pre-existing nodes,
54 text layers, 0 hidden).** Not a `cmp / sheet-shell` frame (no component; `sheet` is a hand-built
390 × 600 board). Frame stays layout-less:

- **frame direct (2 nodes, 4 writes)** — `backdrop` `leftright` + `topbottom`; `sheet` `leftright` +
  `bottom` (full-width sheet pinned to the frame bottom, height 600 fixed).
- **backdrop (6 nodes, 7 writes)** — `scrim` `leftright` + `topbottom`; the five ghost placeholder
  rectangles (`ghost-header`, `ghost-grid`, `ghost-bar`, `ghost-graph`, `ghost-zones`) `leftright`/`top`
  with their drawn insets kept (the 300-wide `ghost-header` keeps its 74 right inset → 230 / 410; the
  four 358-wide ghosts → **288 / 448**). Decorative only, under the 0.6 scrim.
- **sheet chrome (8 nodes, 8 writes)** — `grabber` and `home-indicator` **`center`** (36 wide,
  x 177 → **142 / 222**); `close` **`right`** (right inset 16; box 336 → **266 / 426**); `subtitle`,
  `footnote`, `close-btn`, `close-btn-label`, `block4-card` **`leftright`/`top`** (16 px insets).
  `title` stays drawn `left` (220 box ends 236 inside the 304 content edge at 320; ink 50.96).
- **table — new transparent `blocks-table` board** at sheet-local `16, 76`, **358 × 288**
  (`fills = []`, `strokes = []`, `clipContent = false`, `leftright`/`top`): the 51 table children
  (`th-BLOCK…th-HR`, `thead-rule`, 6 rows × (`row-name-*`, `row-dur-*`, `row-tgt-*`, `row-avg-*`,
  `row-cad-*`, `row-hr-*`, `row-rule-*`), `row-sub`, `fade-rail`) were reparented with page boxes kept
  (local = old sheet-local − `16, 76`). Inside: `thead-rule` + `row-rule-0…5` **`leftright`** (7
  writes) and the 43 cells (`th-*`, `row-name-*`, the 5 value columns, `row-sub`) **`scale`** (43
  writes) — the L12/Audit-log table-column rule: header and rows share the one 358 container, so
  every column edge stays aligned at both widths (factor × 0.8045 at 320, × 1.2514 at 480; numeric
  cells are right-aligned in their boxes and stay right-aligned: `th-DUR` ink ends 188 = box right,
  HR ink ends 374 = box right, after scaling 304 / 464).
- **`fade-rail` left as a sheet child** (`left`/`top`, sheet-local 13, 240 = frame 13, 484, fixed
  3 × 28): the 3-px marker sits 3 px left of the 16 px content inset; inside `blocks-table` (x 16) its
  box overhangs the wrapper by 3 px (visible), back in `sheet` it is inside the parent at every
  width.
- **`block4-card` (358 × 132, `leftright`/`top`, 12 px insets)** — `headline`, `mini-target`,
  `mini-base`, `card-facts` **`leftright`/`top`**; `mini-end` **`right`** (right inset 12;
  312 → 242 / 402); `kicker`, `target-legend`, `mini-start` keep drawn `left` (boxes end 252 / 132 /
  88 at 320, all inside the card's 264 content width). New transparent **`mini-plot`** board at
  card-local `12, 64`, **334 × 34** (`leftright`/`top`; the plot rectangle, same 12 px insets as
  `mini-target` / `mini-base`), the 20 `mini-bar-*` moved in (card-local x − 12, y − 64) and each
  **`scale`/`top`**: bar heights stay drawn (34 → 28), bar widths and the 16.7 pitch scale with the
  plot (w 11 → **8.69 / 13.96**; pitch 16.7 → **13.19 / 20.9**; `mini-bar-0` x 28, `mini-bar-19`
  x 345.3 → **278.8 / 430.8**, right edge 287.49 in the 292 plot edge at 320).

**Writes · Blocks sheet.** **98 constraint property writes on 94 nodes** — 96 on 92 pre-existing
nodes (94 changed values on 91 nodes: **91 horizontal + 3 vertical** on `backdrop` / `sheet` /
`scrim`; plus 2 no-op `left`/`top` re-writes on `fade-rail`) + 2 horizontal on the 2 new boards;
**72 reparents** (51 into `blocks-table`, 20 into `mini-plot`, 1 `fade-rail` back to `sheet`). 0
nodes resized, frame `flex = null`, no master edit.

| measure (Blocks sheet) | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame / `backdrop` / `scrim` | 390 × 844 | **320 × 844** | **480 × 844** |
| `sheet` | `0, 244` 390 × 600 | **`0, 244`, 320 × 600** | **`0, 244`, 480 × 600** |
| `ghost-header` box w (16, right 74) | 300 | **230** | **410** |
| `ghost-grid` / `-bar` / `-graph` / `-zones` box w | 358 at x 16 | **288** | **448** |
| `grabber` x / `home-indicator` x | 177 | **142** | **222** |
| `title` box | `16, 272` 220 × 24 | unchanged 220 | unchanged 220 |
| `subtitle` box w | `16, 296` 320 × 16 | **250 × 16** | **410 × 16** |
| `close` box x (38 wide, right inset 16) | 336 | **266** | **426** |
| `blocks-table` | `16, 320` 358 × 288 | **288 × 288** | **448 × 288** |
| `thead-rule` / `row-rule-0…5` | 358 × 1 | **288 × 1** | **448 × 1** |
| `th-BLOCK` box (x, w) | 16, 120 | 16, **96.54** | 16, **150.17** |
| `th-DUR` / `th-TARGET` / `th-AVGW` / `th-CAD` / `th-HR` (x, w) | 140/48 · 192/56 · 252/52 · 308/34 · 346/28 | **115.75/38.61 · 157.59/45.05 · 205.85/41.83 · 250.91/27.35 · 281.47/22.53** (ends 304) | **171.17/60.07 · 236.25/70.08 · 311.33/65.07 · 381.41/42.55 · 428.96/35.04** (ends 464) |
| widest ink per col in 320 box (slack) | — | BLOCK 32.05/96.54 · DUR 20.66/38.61 (17.95) · TARGET 37.11/45.05 (**7.94**) · AVG 29.7/41.83 (12.13) · CAD 19.34/27.35 (8.01) · HR 16.39/22.53 (**6.14**) | boxes grow, inks unchanged |
| row name box (16, w) / max ink | 130 / 55.41 | **104.58** / unchanged | **162.68** |
| `row-sub` box | `16, 500` 140 × 14 | **112.63 × 14** | **175.2 × 14** |
| `row-rule` / `fade-rail` | 358 × 1 / `13, 484` 3 × 28 | 288 × 1 / **unchanged 13, 484, 3 × 28** | 448 × 1 / same |
| `block4-card` | `16, 616` 358 × 132 | **288 × 132** | **448 × 132** |
| `headline` box | `28, 640` 320 × 20 | **250 × 20** (ink 152.99) | **410 × 20** |
| `mini-target` / `mini-base` / `card-facts` box w | 334 at x 28 | **264** | **424** |
| `mini-plot` | `28, 680` 334 × 34 | **264 × 34** | **424 × 34** |
| `mini-bar-0` / `mini-bar-19` box (x, w) | 28, 11 / 345.3, 11 | **28, 8.69 / 278.8, 8.69** (h 34 / 28 kept) | **28, 13.96 / 430.8, 13.96** |
| `mini-end` box x (50 wide, right inset 12) | 312 | **242** | **402** |
| `footnote` / `close-btn` / `close-btn-label` box w | 358 at x 16 | **288** | **448** |

Height proof `TMP-D5B-390H` (390 × 1200): `sheet` **`0, 600`** 390 × 600 (bottom pinned at 1200;
`backdrop` / `scrim` 390 × 1200, ghosts keep y); sheet content follows the top: `grabber` y 616,
`blocks-table` `16, 676`, `block4-card` y 972, `footnote` y 1112, `close-btn` y 1128, label y 1144,
`home-indicator` y 1184…1188 (12 px inside the sheet bottom, as drawn).

**Mechanism — Zones — phone (73 nodes, 28 text layers, 2 own-hidden header children).**

- **direct (10 nodes, 11 writes)** — `cmp / screen-header-phone`, `zones-total`, 7 × `cmp /
  zone-row` (`16, 96…408`, 358 × 44) **`leftright`/`top`**; `cmp / bottom-bar-2` (`0, 756`, 390 × 88)
  **`leftright` + `bottom`**. Header instance: `title-block` is already `fill`/`fix` in the flex
  header row (`back-block` 44 + 16 + `title-block` + 8 + `action-slot` 44), so 246 → **176 / 336**
  without a nested write; `back-block`'s own `navigate-to → 05 Summary` kept.
- **bottom bar (1 nested node, 2 writes)** — `bar` (the absolute 390 × 88 surface inside the
  instance) overridden **`leftright` + `topbottom`**; `bar-edge` is already `leftright`; the flex row
  (`justifyContent: end`, padding 16; `slot-secondary` fill max 132, 26 gap, `slot-primary` fix 200)
  follows the instance width by itself: 320 → secondary **62 at 16**, primary 200 at 104…304; 480 →
  secondary 132 at 106, primary 200 at 264…464; labels already `leftright`, `Back` ink 37.86 centred.
- **row copies (7 × 6 nodes, 42 per-copy writes; master untouched)** — each `cmp / zone-row`'s
  children as overrides: `chip` stays drawn **`left`/`top`** (4 × 14 at row x 0); `name`, `share-bg`,
  `share`, `time`, `pct` **`scale`/`top`**; `divider` **`leftright`** (358 → 288 / 448 × 1). The four
  measured tracks scale together like the table rule (factor × 0.8045 / × 1.2514): `name` box
  130 → 104.58 / 162.68 (x 12 → 9.65 / 15.02 row-local); `share-bg` 96 → 77.23 / 120.13 at x 148 →
  119.06 / 185.21; the `share` fill scales with its bg (Z1 10 → 8.04 / 12.51; Z4 12 → 9.65 / 15.02;
  Z7 4 → 3.22 / 5.01); `time` box 56 → 45.05 / 70.08; `pct` box 52 → 41.83 / 65.07, right edge at
  the row right (358 → **288 / 448**); the `pct` ink stays right-aligned flush to the row right edge
  (frame 304 / 464; drawn 374). No pure `right` on `pct`: the scaled 41.83 box holds its 26.92 ink,
  and scaling keeps the bar readable (a `leftright` bar would shrink 96 → 26 at 320).

**Writes · Zones.** **55 constraint property writes on 53 nodes** (53 horizontal + 2 vertical:
`cmp / bottom-bar-2`, `bar`); 0 new boards, 0 reparents, no `resize`, frame `flex = null`, no master
edit (all 7 rows are per-copy overrides).

| measure (Zones) | 390 × 844 (drawn) | 320 × 844 | 480 × 844 |
|---|---|---|---|
| frame | 390 × 844 | **320 × 844** | **480 × 844** |
| `cmp / screen-header-phone` | `16, 16` 358 × 48 | **288 × 48** | **448 × 48** |
| header `title-block` box w (frame x 76) | 246 | **176** | **336** |
| `zones-total` box (ink 66.04) | `16, 72` 358 × 16 | **288 × 16** | **448 × 16** |
| 7 × `cmp / zone-row` | `16, 96…408` 358 × 44 | **288 × 44** (y kept) | **448 × 44** (y kept) |
| row `chip` frame box | `16, y+15` 4 × 14 | **unchanged 4 × 14 at 16** | unchanged |
| row `name` box (row-local x, w) | 12, 130 | **9.65, 104.58** | **15.02, 162.68** |
| row `share-bg` box (row-local x, w) | 148, 96 | **119.06, 77.23** | **185.21, 120.13** |
| row `share` w (Z1 / Z4 / Z7) | 10 / 12 / 4 | **8.04 / 9.65 / 3.22** | **12.51 / 15.02 / 5.01** |
| row `time` box (row-local x, w) | 246, 56 | **197.9, 45.05** | **307.84, 70.08** |
| row `pct` box (row-local x, w) / ink right | 306, 52 / 374 | **246.17, 41.83 / 304** | **382.93, 65.07 / 464** |
| row `divider` | 358 × 1 | **288 × 1** | **448 × 1** |
| `cmp / bottom-bar-2` / `bar` / `bar-edge` | `0, 756` 390 × 88 / 390 × 88 / 390 × 1 | **320 × 88 at y 756 / 320 × 1** | **480 × 88 at y 756 / 480 × 1** |
| `slot-secondary` / `slot-primary` | `16, 772` 132 × 56 / `174, 772` 200 × 56 | **`16, 772` 62 × 56 / `104, 772` 200 × 56** | **`106, 772` 132 × 56 / `264, 772` 200 × 56** |

Height proof `TMP-D5Z-320H` (320 × 927): `cmp / bottom-bar-2` / `bar` **`0, 839`** 320 × 88 (839 + 88
= 927), `bar-edge` `0, 839` 320 × 1, `slot-secondary` `16, 855` 62 × 56, `slot-primary` `104, 855`
200 × 56 (bottom inset 16 to 927); header `16, 16`, `zones-total` `16, 72`, rows `16, 96…408` keep
their y.

**Row ink checks at 320 (no wrap, no pair):** widest `name` ink `Z7 Neuromuscular` 100.19 in 104.58
(4.39 slack, 1 line; ink ends 125.84, **9.22 px** to `share-bg` box 135.06); `time` ink 29.05
right-aligned (ends 258.95, **17.61 px** after bg end 212.29); `pct` ink max 26.92 right-aligned
(ends 304, **18.13 px** after time ink end 258.95). At 480: name ink ends 131.21 → bg 201.21 (70.0);
bg ends 321.34 → time ink 364.87 (43.53); time ends 393.92 → pct ink 437.08 (43.16). **0 ink pairs,
0 wraps, 0 ink-width changes** at both widths.

**Drawn-size read-back.** Baseline snapshot of both subtrees before the first write (96 + 73 = 169
descendant nodes: box, `textBounds` ink, characters, visibility, constraints, fills/strokes/opacity),
diffed by id in later calls after the writes and again after clone cleanup: Blocks **0 geometry / 0
text / 0 visibility / 0 fill-stroke-opacity diffs, 0 missing**; **91 pre-existing nodes** carry
changed constraint values; +2 transparent boards (`blocks-table`, `mini-plot`); 1 ink diff
(`card-facts`, see findings). Zones: **0 geometry / 0 ink / 0 text / 0 visibility / 0
fill-stroke-opacity diffs, 0 missing**, 53 nodes with changed constraints. Frames stay at
`390.00001 × 843.99996` at `0, 9768` / `0, 10636`, `flex = null`, direct children 2 / 10 (direct
histograms: Blocks 1 `leftright/topbottom`, 1 `leftright/bottom`; Zones 9 `leftright/top`, 1
`leftright/bottom`).

**Off-canvas clones — 320 × 844 / 480 × 844, plus 390 × 1200 (Blocks) and 320 × 927 (Zones),
created after the final writes at x 6000 / 6600 / 7200 with the source y, measured in calls separate
from creation and from the write, then deleted** (`TMP-D5B-320/480/390H`, `TMP-D5Z-320/480/320H`):

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink out parent | ink pairs | wraps / ink-width changes |
|---|---|---|---|---|---|---|---|
| Blocks @320 | 99 | 0 / 0 | 0 / 0 | 0 | 0 | 1 | 0 / 0 |
| Blocks @480 | 99 | 0 / 0 | 0 / 0 | 0 | 0 | 1 | 0 / 0 |
| Blocks @390×1200 | 99 | 0 / 0 | 0 / 0 | 0 | 0 | 1 | 0 / 0 |
| Zones @320 | 74 | 0 / 0 | 0 / 1 | 0 | 1 | 0 | 0 / 0 |
| Zones @480 | 74 | 0 / 0 | 0 / 1 | 0 | 1 | 0 | 0 / 0 |
| Zones @320×927 | 74 | 0 / 0 | 0 / 1 | 0 | 1 | 0 | 0 / 0 |

- **Blocks**: the single ink pair is the pre-existing `mini-start × card-facts` contact (below);
  `boxOutParent` 0 at every width (the `fade-rail` marker was returned to `sheet` for this reason —
  inside `blocks-table` it read box-out-of-parent 3 px). Every text keeps its drawn ink width and
  line count at 320 / 480 / 390H; only `scale` boxes move/shrink.
- **Zones**: box-out-of-parent (all) 1 and ink-out-of-parent 1 are both pre-existing and identical
  at drawn size — hidden header `subtitle` (16-high box at title-block-local y 21 in the 30-high
  block, overhang 7 px, paints nothing) and `title` ink 32.06 in the 30-high `title-block`; visible
  box-out-of-parent 0, ink-out-of-frame 0, 0 pairs at every width.

**Findings (left open, not created here).**

- **Blocks sheet `card-facts` ink metric re-measured after its constraint write** — the layer `AVG
  185 W · −35 W · HR 152 bpm · CAD 79` (the only U+2212 in the frame) read ink `28, 10495.06`,
  182.33 × 18.68 before the write and `28, 10491.97`, 182.33 × **22.55** after it: width unchanged,
  height +3.87, ink top 3.09 px higher, box unchanged (`28, 728` 334 × 16, `verticalAlign: center`,
  `growType: fixed`, 1 line). Same class as the L09 `scale-stepper/glyph-minus` / Setpoint `delta`
  clone metric (`−` fallback metrics), not a reflow or wrap; recorded because the ink box grew. Side
  effect in the overlap count: `mini-start × card-facts` = **78.21 px²** (17.38 × 4.5, both layers
  inside the card, ink-only contact as drawn) where the baseline ink gives 24.51 px² (17.38 × 1.41);
  no other pair at any width.
- **Blocks sheet is flush with the frame bottom as drawn** (`sheet` at `0, 244`, 600 high → bottom
  844; no 16 px inset between sheet and display edge, home indicator 12 px inside the sheet). The
  390 × 1200 proof moves the sheet to y 600 and keeps the 600 height and the 12 px home-indicator
  inset; no `bottom` inset added because the drawn phone sheet has none.
- **Blocks table columns scale proportionally** (same class as L12 / Audit log): cell boxes shrink
  × 0.8045 at 320 while fonts stay fixed — tightest slacks `th-TARGET` 37.11 in 45.05 (7.94),
  `th-HR` 16.39 in 22.53 (6.14); no wrap at 320/480; the box-scaling wrap floor for `th-TARGET` is
  about frame width **270** (`56·f ≥ 37.11`), 320 is the tested floor.
- **Blocks cell-box overlaps are pre-existing** (`row-name-*` box 130 wide ends 146 over `row-dur-*`
  box at 140; `row-sub` 140 box overlaps `row-dur-3` box by 16 px): transparent text boxes with no
  ink contact (name ink max ends 71.41 vs dur ink starts 163.42; after scaling 4.83 / 12.85 px box
  overlap at 320, ink gap ≥ 36 px). Kept as drawn; 0 ink pairs from them.
- **Blocks `title` box stays drawn `left` 220 wide** while `close` is right-anchored (box 266 at
  320, 30 px gap to title box 236; ink 50.96 fits); `subtitle`, `footnote`, `close-btn-label` and
  `card-facts` are the `leftright` text boxes, `kicker` / `target-legend` / `mini-start` stay drawn
  `left` (ink max 106.35 / 59.78 / 17.38, boxes end well inside 264).
- **Blocks ghost backdrop is decorative**: the five ghost rectangles narrow with the sheet
  (`leftright`, `ghost-header` 230 at 320) under the 0.6 scrim; they do not mirror the Zones screen
  (they are placeholders, not an instance of it).
- **Zones row `name` scale slack 4.39 px at 320** (`Z7 Neuromuscular` ink 100.19 in the 104.58 box;
  box-scaling wrap floor about frame width **308**). Rows stay 1 line at 320/480; `pct`/`time`
  boxes keep drawn ink (right-aligned, ends flush at the row right edge 304 / 464).
- **Zones bottom bar is flush at the frame bottom as drawn** (`0, 756` 390 × 88, bottom 844; no
  16 px phone inset, same finding class as `Notice dialog — phone`). 320 × 927 proof: bar y 839,
  slots y 855…911 (16 px above the bottom edge), bar-edge y 839.
- **Zones `share` fills scale with the row** (0.8045 / 1.2514): the smallest bar (Z7 2 %, drawn
  4 px) reads 3.22 px at 320 and stays ≥ 1 px; `share-bg` 96 → 77.23 / 120.13; below 320 not
  measured.
- **Pre-existing overshoots identical at every width**: header `title` ink 32.06 in its 30-high
  `title-block`; hidden header `subtitle` box overhang 7 px; Blocks `growType fixed` text boxes vs
  ink overshoots of the 10–15 px captions (`kicker` ink 14.68 in 14, `target-legend` / `mini-start`
  / `mini-end` 12.94 in 12, `headline` 20.04 in 20, `close` 20.38 in 20) — all inside their parent
  board (ink-out-of-parent 0).
- **Masters untouched.** `cmp / zone-row` (7 children all `left`/`top`), `cmp / bottom-bar-2`
  (`bar`, `slot-secondary`, `slot-primary` `left`/`top`), `cmp / screen-header-phone` (`back-block`,
  `title-block`, `action-slot` `left`/`top`) read back pristine; the zone-row constraints are
  per-copy overrides on the 7 instances of this frame. No frame carries a flex layout; the 2 new
  boards are transparent (`fills = []`, `strokes = []`, `clipContent = false`).

**Cleanup.** All 6 clones (`TMP-D5B-320`, `TMP-D5B-480`, `TMP-D5B-390H`, `TMP-D5Z-320`,
`TMP-D5Z-480`, `TMP-D5Z-320H`) removed; page back to **170 roots**, **0 `TMP-`**, **19,040 shapes**
(19,038 + the 2 new transparent boards), **625 interactions** (506 navigate-to / 85 open-overlay /
34 close-overlay), **0 dangling**; source re-read in later calls: 98 / 73 descendants, 0 geometry /
0 text-fill-visibility-opacity diffs (Blocks 1 ink metric diff `card-facts`), frames unchanged,
direct children 2 / 10; interactions kept (Blocks `close` and `close-btn` 2 × close-overlay, Zones
`back-block` navigate-to → `05 Summary`); no export files written to `docs/penpot/exports`.

### DSN-14 · Paused — laptop · Resuming — laptop — frame-level + nested constraints + plot box and session cells, 1280/1024 and 1100 height measured — 2026-12-15

Card `t_9e1efa1c`. File `V01.1`, page `Page 1`. Both root frames read `flex = null` with every direct
child `left`/`top` when opened — **neither already responsive**, nothing skipped. Page **170 roots**,
**0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0
dangling**; no export; no master edited. **24 new transparent boards** (12 per frame: `plot` 1,
`xlabel-slot-*` 6, `session-cell-*` 5), page shapes 19,040 → **19,064**.

| frame | root x,y | drawn | nodes | direct | interactions |
|---|---|---|---|---|---|
| `DSN-14 · Paused — laptop` | `438, 17196` | 1440 × 900 | 204 → **216** | 12 | 2 (`btn-1` → `L04 Summary` End workout, `btn-2` → `DSN-14 · Resuming — laptop` Continue) |
| `DSN-14 · Resuming — laptop` | `438, 18144` | 1440 × 900 | 211 → **223** | 12 | 1 (`cmp / dialog — form` → `L03 Ride`) |

**Mechanism.** Both frames are the `L03 Ride` shell frozen behind the pause overlay: a fixed 360
stats column at x 32 (`cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue`), the right
column `x 424 … frame − 32` (`graph`, `cmp / overview`, `session`), a 1440 × 64 `cmp /
ride-topbar`, a 1440 × 88 `bottom-bar`, plus the overlay pair `scrim` + `cmp / dialog — form` and
the frame-level `dialog-body` (the DSN-06 / DSN-11 form-dialog rule). The two ride bodies are
identical node for node and got the same writes; they differ only in the dialog action slot
(`Paused`: `row-split` visible; `Resuming`: `row-split` hidden, `row-single` visible) and in
`dialog-body` (`Paused` 3 texts; `Resuming` adds `count-track` with 5 segments and `count-caption`).
Constraints only, frame stays layout-less:

- **direct (8 write nodes)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`
  `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; `scrim` `leftright`/`topbottom`;
  `cmp / dialog — form` and `dialog-body` **`center`/`top`** — the 406-wide card re-centres
  (`(W − 406) / 2` = 517 / 437 / 309) and the 358 body keeps the same centre and the 24 px card
  inset (541 / 461 / 333). `cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue` stay
  `left`/`top` (fixed 360 column).
- **ride-topbar instance (3)** — `bottom-rule` `leftright`/`top`; `name-block/name` `leftright`/`top`
  (1116 → **956 → 700**); `cmp / scale-stepper` `right`/`top` (24 inset) 1226 → **1066 → 810**;
  `exit` stays `24, 10` 44 × 44.
- **bottom-bar (3)** — `top-border` `leftright`/`top`; `device-chips` `right`/`top` (drawn inset 216
  = 24 + 176 `segmented` + 16 gap; 304 × 32) 920 → **760 → 504**; `cmp / segmented` `right`/`top`
  (24 inset) 1240 → **1080 → 824**; `pause` (`32, 20` 168 × 48) and `next-block` (`400, 20`
  144 × 48) stay `left`.
- **graph** — new transparent **`plot`** board at graph-local `64, 78`, **832 × 379** (`fills = []`,
  `strokes = []`, `clipContent = false`), inserted at graph index 0, `leftright`/`top` right inset
  **88** (graph 984 → **824 → 568**, plot 832 → **672 → 416**). Inside: 9 `grid-*`
  `leftright`/`top`; 17 data shapes `scale`/`top` (`block-fill-1…7`, `block-line-1…6`,
  `plan-profile`, `cursor`, `trace-power`, `trace-hr`) — 26 shapes reparented; six new transparent
  **`xlabel-slot-0…5`** at plot-local x `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y `365`, 166 × 14,
  `scale`/`top`, each holding its `xlabel-*` at slot-local `67, 0` (32 × 14 box kept,
  `center`/`top`). Outside the plot: `rail` and `rail/rail-rule` `leftright`/`top`; the 8
  `hrtick-60…200` and `axis-hr-unit` `right`/`top` (inset 8) 1328 → **1168 → 912**; `tick-0…400`
  and `axis-power-unit` stay `left`/`top` (`axis-power-unit` at graph-local `64, 58`, not the
  DSN-02 c defect). `window-switch` already carried `right`/`top` in the baseline.
- **overview instance (15)** — `block-0…6`, `ov-label-0…6`, `position` `scale`/`top`.
- **session — five new transparent `session-cell-0…4`** at session-local x
  `0 / 197 / 394 / 591 / 788`, y 0, **196 × 64**, `scale`/`top`; inside each the `-label` and
  `-value` `leftright`/`top` (196 → **164.13 → 113.14**) and the `-unit` (cells 1–4) `left`/`top` at
  its drawn wrapper-local x 42 / 43 / 29 / 61 (the L09 wrapper rule — the unit keeps its offset
  after the value ink: gap 3.27 / 4.27 / 3.18 / 2.89 px at every width; 14 texts reparented).
- **dialog** — `cmp / dialog — form` is a flex-column library instance (`head/title`, `body`,
  `rule`, `actions`; body slot hidden) and stays **406 × 274**; `dialog-body` stays **358 × 136**
  centred (`541 / 461 / 333`), children untouched (`elapsed-label` 0,0 358 × 14; `elapsed-value`
  0,16 358 × 48; `interval-line` 0,70 358 × 18; Resuming adds `count-track` 0,92 358 × 6 and
  `count-caption` 0,106 358 × 14) because the wrapper never resizes.

**Writes (each frame).** **150 constraint property writes on 94 nodes** — 82 pre-existing nodes +
the 12 new boards: 42 on the 40 pre-existing frame/nested nodes (40 horizontal + 2 vertical:
`bottom` on `bottom-bar`, `topbottom` on `scrim`), 78 on the plot group (`plot` 2, 9 grids 18, 17
data shapes 34, 6 slots 12, 6 labels 12), 30 on the session group (5 boards 10, 10 texts 20) —
**108 changed values, 42 no-op `top` re-writes**; **46 reparents** (26 into `plot`, 6 labels into
slots, 14 texts into cells). 0 nodes resized, frame `flex = null`, no master edit.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280** | **1024** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink (`Sweet Spot · 40 min`) | `84, 15.07` 202.71 × 32.06 | unchanged | unchanged |
| `exit` (topbar-local) | `24, 10` 44 × 44 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88 / 232 / 316 / 436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | `64, 78` 832 × 379 | `64, 78` **672** × 379 | `64, 78` **416** × 379 |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `block-fill-7` w | 166 / 67 | **134.08 / 54.12** | **83 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` | 832 × 90.9 | **672** × 90.9 | **416** × 90.9 |
| `trace-power` / `trace-hr` | 832 × 353 | **672 × 353** | **416 × 353** |
| `xlabel-slot-0` / `-5` frame x, w | `405` / `1237`, 166 × 14 | **`420.96` / `1092.96`, 134.08** | **`446.5` / `862.5`, 83** |
| `xlabel-0…5` ink x starts | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · 609.79 · 744.67 · 878.91 · 1013.31 · 1147.71 | 478.44 · 558.71 · 642.21 · 725.31 · 808.51 · 891.71 |
| `tick-0…400` / `axis-power-unit` | `424, y` 56 × 14 / `488, 146` 60 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` | `1328, y` 72 × 14 | **1168** | **912** |
| `rail` / `rail-rule` (graph-local) | 984 / 984 | **824** | **568** |
| `window-switch` / `window-span` | `1176, 96` 216 × 32 / `488, 98` 320 × 16 | **1016** / 488 | **760** / 488 |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` / `block-6` | 196.8 / 59.04 / 78.72 | **164.8 / 49.44 / 65.92** | **113.6 / 34.08 / 45.44** |
| `ov-label-6` x (frame) / `position` x (local), w | `1329.28` / `1161`, 2 | **`1182.08` / `1041.16`, 1.67** | **`946.56` / `849.42`, 1.15** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `session-cell-0…4` x (session-local), w | `0 / 197 / 394 / 591 / 788`, 196 | **`0 / 164.97 / 329.93 / 494.9 / 659.87`, 164.13** | **`0 / 113.72 / 227.43 / 341.15 / 454.86`, 113.14** |
| `session-cell-4` frame x, w | `1212`, 196 | **`1083.87`, 164.13** | **`878.86`, 113.14** |
| `cell-4-value` ink x / `cell-4-unit` ink x | 1212 / 1273 | **1083.87 / 1144.87** | **878.86 / 939.86** |
| unit ink gap after value (cells 1–4) | 3.27 / 4.27 / 3.18 / 2.89 | same | same |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / **1280 × 1** | **1024** × 88 / **1024 × 1** |
| `pause` / `next-block` (bottom-bar-local) | `32, 20` 168 × 48 / `400, 20` 144 × 48 | unchanged | unchanged |
| `device-chips` (drawn right inset 216), w | `920`, 304 × 32 | **`760`**, 304 | **`504`**, 304 |
| `cmp / segmented` (24 inset) | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |
| `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `cmp / dialog — form` (`center`/`top`) | `517, 313` 406 × 274 | **`437`**, 313 406 × 274 | **`309`**, 313 406 × 274 |
| `dialog-body` (`center`/`top`) | `541, 363` 358 × 136 | **`461`**, 363 358 × 136 | **`333`**, 363 358 × 136 |

At every width: graph / overview / session right edge = `frame − 32` (1408 / 1248 / 992); plot right
inset 88; hrtick and `axis-hr-unit` right inset 8 (plot right 1368 / 1208 / 952 → hrtick x 1328 /
1168 / 912); `scale-stepper` and `segmented` right inset 24; `device-chips` right inset 216 with the
drawn 16 px gap to `segmented` (chips right 1224 / 1064 / 808); widest gap between x-label inks
**58.52 px** at 1024 (chart law 48); session labels (max ink 64.39) and values (max 58.11) fit the
113.14-wide cell at 1024. `next-block` box 400…544 and `device-chips` box 504…808 overlap 40 px at
1024 by design (fixed left control, right-anchored group); `Next` ink is 457.06…486.94 and the first
chip dot sits at 504 — **17.06 px ink gap**, same pre-existing class as L03.

**Height proof** (`TMP-D14P-1100H`, `TMP-D14R-1100H`, 1440 × 1100): `bottom-bar` y 812 → **1012**,
`top-border` y 1012, `pause`/`next-block` y 1032, `device-chips` y 1040, `segmented` y 1036 (bottom
inset 0 as drawn — full-screen laptop bar, the L03 record); `scrim` 1440 × 1100; every other box
keeps its drawn y (topbar 0, stats 88 / 232 / 316 / 436, graph 88, overview 596, session 684, dialog
313, `dialog-body` 363).

**Off-canvas clones — 1280 × 900 and 1024 × 900, plus the 1440 × 1100 height proof, created after
the final writes at x 6000 / 7600 / 9200 with the source y, measured in calls separate from creation
and from the write, then deleted** (`TMP-D14P-1280/1024/1100H`, `TMP-D14R-1280/1024/1100H`):

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink out parent | ink pairs (BB / OO / cross) | wraps / ink-width changes |
|---|---|---|---|---|---|---|---|
| Paused @1280 | 216 | 0 / 0 | 5 / 9 | 0 | 10 | 1 / 1 / 5 | 0 / 0 |
| Paused @1024 | 216 | 0 / 0 | 6 / 10 | 0 | 10 | 1 / 1 / 7 | 0 / 0 |
| Paused @1440×1100 | 216 | 0 / 0 | 5 / 9 | 0 | 10 | 1 / 1 / 2 | 0 / 0 |
| Resuming @1280 | 223 | 0 / 0 | 3 / 9 | 0 | 10 | 1 / 1 / 5 | 0 / 0 |
| Resuming @1024 | 223 | 0 / 0 | 4 / 10 | 0 | 10 | 1 / 1 / 7 | 0 / 0 |
| Resuming @1440×1100 | 223 | 0 / 0 | 3 / 9 | 0 | 10 | 1 / 1 / 0 | 0 / 0 |

- **Box out of parent vis 5 / 3 at 1440 = the drawn state**: `interval-queue/cmp / current/main-row/
  name-block/current-sub` (18-high box in the 40-high `name-block`, +2 px), the two **transparent**
  `xlabel-slot-0` / `-5` centred on the plot edges (overhang the plot by 83 px at 1440 → 67.04 at
  1280 → 41.5 at 1024; slot-5 right edge 1403 / 1227.04 / 945.5 stays inside `graph` 1408 / 1248 /
  992), and Paused's two dialog button `label` boxes (y 0.8 offset, 48 in a 48-high button). The
  other 4 (all) are hidden dialog layers (`void-fmt/opt-3/Text` 120 in 119.33, the 3 hidden
  `void-row-*` labels). At 1024 the extra visible box overhang is `session-cell-4/cell-4-unit`
  (7.86 px, box-only, below).
- **Ink out of parent 10 at every width** = 6 `xlabel-*` (14.24 ink in the 14-high slot, 0.24
  overshoot, clip-free transparent slots), `scale-stepper/label` (14.25 in 12), `current-sub`,
  `dialog/title` (24.04 in 24), `dialog-body/elapsed-label` (16.02 in 14) — identical at 1440, drawn
  and clones, 0 new; **ink out of frame 0** on all six.
- **Cross pairs are occluded**: Paused carries 2 at 1440 (`xlabel-1 × End workout` 280.83,
  `xlabel-2 × Continue` 336.73 — drawn state, behind the card) and 5 / 7 / 2 at 1280 / 1024 / 1100H;
  Resuming 0 at 1440 and 5 / 7 / 0. Every cross overlap rect lies **fully inside the 406 × 274
  `cmp / dialog — form` box** (`#1f2630`, `fillOpacity 1`, shape opacity default) — checked per
  pair, 0 of them outside — because the opaque card sits over the frozen ride while the frame
  narrows (graph ticks / stat texts / interval header behind × title / elapsed / interval-line /
  button label / count-caption in front).
- **Trace geometry scales horizontally only**: `plan-profile` 90.9 high and `trace-power` /
  `trace-hr` 353 high unchanged; `block-fill-1…7` scale x / w only.

**Findings (left open, not created here).**

- **Two ink pairs at every width are pre-existing**: body × body `graph/hrtick-200 ×
  graph/axis-hr-unit` **20.33 px²** (1.24 px vertical overlap of 14.24-high inks in the 72-wide HR
  gutter: `bpm` ink bottom 160.02 against `200` ink top 158.78); overlay × overlay
  `dialog-body/elapsed-label × elapsed-value` **190.75 px²** (14.24 ink in the 14-high label box over
  the value ink top). Both identical at 1440 and every clone.
- **`cell-4-unit` box overhangs `session-cell-4` by 7.86 px at 1024** (box 60 wide at wrapper-local
  61 in the 113.14-wide wrapper; ink 21.07 wide ends inside) — the L09 / DSN-02 wrapper class,
  box-only. `cell-4-value` ink (58.11) and labels (max 64.39) stay inside the 113.14 cell.
- **`bottom-bar` sits flush at the frame bottom as drawn** (`0, 812`, 88 high → 900; no inset — the
  L03 laptop ride rule). The 1100H proof moves it to y 1012 and keeps the 88 height.
- **Clone metric on `cmp / scale-stepper/glyph-minus`** (the U+2212): ink 30.58 high in the 1440
  source, **36.90** in all six clones (width unchanged, box 44 × 44 unchanged, `verticalAlign
  center`); source re-read untouched at 30.58 before and after the pass. Same class as the L09
  `glyph-minus` / Setpoint `delta` clone metric, not a reflow.
- **`plot` z-order / coverage** — the 26 moved shapes were appended in their drawn order (fills,
  grids, block-lines, plan-profile, cursor, traces) into `plot` at graph index 0, so fills stay under
  grids and traces stay on top; the 6 xlabel slots are transparent, `clipContent = false`, and
  `rail` (y 0…48) stays a `graph` child above the plot (`y 78`).
- **Masters untouched** (`cmp / ride-topbar`, `cmp / overview`, `cmp / dialog — form`, `cmp /
  segmented`, `cmp / scale-stepper`, `cmp / stat-*` read back pristine: `bottom-rule`,
  `scale-stepper`, `name`, all 15 overview children still `left`/`top` in the masters); the
  instance-child writes are per-copy overrides on these two frames. No frame carries a flex layout;
  the 24 new boards are transparent (`fills = []`, `strokes = []`, `clipContent = false`).

**Drawn-size read-back.** Baseline snapshot of both subtrees before the first write (204 / 211 nodes
incl. frames, stored in the plugin `storage` under `t_9e1efa1c_base`), diffed by id in later calls
after the writes and again after clone cleanup: **0 geometry / 0 ink / 0 text / 0 visibility / 0
fill-stroke-opacity diffs, 0 missing** on both; 82 pre-existing nodes carry changed constraint
values per frame; +12 transparent boards per frame; frames stay at `1440 × 900` at `438, 17196` /
`438, 18144`, `flex = null`, direct children 12 (histogram: `leftright/top` 4, `left/top` 4,
`leftright/bottom` 1, `leftright/topbottom` 1, `center/top` 2).

**Cleanup.** All 6 clones (`TMP-D14P-1280`, `TMP-D14P-1024`, `TMP-D14P-1100H`, `TMP-D14R-1280`,
`TMP-D14R-1024`, `TMP-D14R-1100H`) removed; page back to **170 roots**, **0 `TMP-`**, **19,064
shapes** (19,040 + the 24 new transparent boards), **625 interactions** (506 navigate-to / 85
open-overlay / 34 close-overlay), **0 dangling**; source re-read in later calls: 216 / 223 nodes, 0
geometry / 0 ink / 0 text-fill-stroke-visibility-opacity diffs, frames unchanged, direct children
12; interactions kept (Paused 2: `btn-1` → `L04 Summary`, `btn-2` → `DSN-14 · Resuming — laptop`;
Resuming 1: `cmp / dialog — form` → `L03 Ride`); no export files written to `docs/penpot/exports`.

### menu / Overflow — phone · Overflow — laptop — frame-level constraints (scrim full-bleed, card right-anchored), 320/480 and 1280/1024 measured — 2026-12-15

Card `t_95857408`. File `V01.1`, page `Page 1`. Both root frames opened `flex = null` with every direct
child `left`/`top` — **neither already responsive**, nothing skipped. Page **170 roots**, **0 `TMP-`**,
**625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export;
no master edited; no node added or resized. Every write read back in a later call; the clones were
created after the final write, measured in calls separate from creation and from the write, and deleted
before the closing read-back.

| frame | root x,y | drawn | nodes | direct | interactions |
|---|---|---|---|---|---|
| `menu / Overflow — phone` | `0, 67060` | 390 × 844 | 9 | 2 | 4 (`scrim` close-overlay; `item-export` → `DSN-11 · Export — phone`, `item-sync` → `12 Sync`, `item-diagnostics` → `DSN-09 · Diagnostics — phone`) |
| `menu / Overflow — laptop` | `438, 72236` | 1440 × 900 | 9 | 2 | 4 (`scrim` close-overlay; `item-export` → `DSN-11 · Export — laptop`, `item-sync` → `L10 Sync`, `item-diagnostics` → `DSN-09 · Diagnostics — laptop`) |

**Mechanism.** The overlay is two shapes: a full-bleed `scrim` (rectangle `#000000`, opacity 0.6) and
the 190 × 136 `menu-card` board (`#161b22`, r8), right-aligned under the device's `⋯` slot — drawn at
`184, 66` on the 390-wide phone (16 px right inset) and at `1226, 60` on the 1440-wide laptop (24 px
right inset). Constraints only, frame stays layout-less:

- **direct (2 nodes, 4 writes per frame)** — `scrim` **`leftright` + `topbottom`** (full-bleed surface,
  covers any width and height); `menu-card` **`right` + `top`** (right inset kept: phone 16 → x 114 at
  320 and 274 at 480; laptop 24 → x 1066 at 1280 and 810 at 1024; the card keeps its drawn 190 × 136
  box — the card is anchored under the right-edge slot, it does not stretch).
- **card internals — left as drawn** (`item-export` / `item-sync` / `item-diagnostics` 174 × 40 at
  `8, 8 / 48 / 88`, their `item-label` 150 × 40 at `12, 0`, all `left`/`top`): the card never resizes,
  so its rows and labels move with the card and need no constraint change. Label ink is one line at
  every width: `Export ride · FIT` 88.35 × 17.36, `Sync` 26.79 × 17.36, `Diagnostics` 64.73 × 17.36
  (ink offset `0, 11.52` in the 40-high label box, `va: center`), 0 wraps, 0 ink-width changes.

**Writes (each frame).** **4 constraint property writes on 2 nodes** — 3 changed values (`scrim`
`left→leftright` + `top→topbottom`, `menu-card` `left→right`) + 1 no-op (`menu-card` `top` re-write);
**0 reparents, 0 new boards, 0 resizes**, 54 nested nodes across both frames untouched, `flex = null`.

| measure | phone 390 × 844 (drawn) | 320 × 844 | 480 × 844 | 390 × 1200 (H proof) |
|---|---|---|---|---|
| frame / `scrim` | 390 × 844 | **320 × 844** | **480 × 844** | **390 × 1200** |
| `menu-card` box | `184, 66` 190 × 136 | **`114, 66`** 190 × 136 | **`274, 66`** 190 × 136 | **`184, 66`** 190 × 136 |
| right inset (W − cardX − 190) | 16 | **16** | **16** | **16** |
| `item-export` / `-sync` / `-diagnostics` x | 192 / y 74 · 114 · 154 | **122** / y 74 · 114 · 154 | **282** / y 74 · 114 · 154 | **192** / y 74 · 114 · 154 |

| measure | laptop 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 | 1440 × 1100 (H proof) |
|---|---|---|---|---|
| frame / `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** | **1440 × 1100** |
| `menu-card` box | `1226, 60` 190 × 136 | **`1066, 60`** 190 × 136 | **`810, 60`** 190 × 136 | **`1226, 60.01`** 190 × 136 |
| right inset (W − cardX − 190) | 24 | **24** | **24** | **24** |
| `item-export` / `-sync` / `-diagnostics` x | 1234 / y 68 · 108 · 148 | **1074** / same y | **818** / same y | **1234** / y 68.01 · 108.01 · 148.01 |

**Off-canvas clones — 320 × 844 / 480 × 844 / 390 × 1200 and 1280 × 900 / 1024 × 900 / 1440 × 1100,
created after the final writes at x 6000 / 7600 / 9200 and 12000 / 13600 / 15200 with the source y,
measured in a call separate from creation and from the write, then deleted**
(`TMP-MENU-P-320/480/390H`, `TMP-MENU-L-1280/1024/1440H`):

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink pairs | wraps / ink-width changes |
|---|---|---|---|---|---|---|
| phone @320 | 9 | 0 / 0 | 0 / 0 | 0 | 0 | 0 / 0 |
| phone @480 | 9 | 0 / 0 | 0 / 0 | 0 | 0 | 0 / 0 |
| phone @390×1200 | 9 | 0 / 0 | 0 / 0 | 0 | 0 | 0 / 0 |
| laptop @1280 | 9 | 0 / 0 | 0 / 0 | 0 | 0 | 0 / 0 |
| laptop @1024 | 9 | 0 / 0 | 0 / 0 | 0 | 0 | 0 / 0 |
| laptop @1440×1100 | 9 | 0 / 0 | 0 / 0 | 0 | 0 | 0 / 0 |

- **0 ink pairs** at every width: the three labels sit in 40-high rows 40 px apart (ink 17.36 high),
  no overlap of text with text; both shapes are full-bleed scrim + card, no cross pair.
- **`menu-card` y reads 60.01 (rows 68.01 / 108.01 / 148.01) in the 1440 × 1100 height proof only** —
  0.01 px resize rounding on the vertical axis of the clone; exact 60 on 1280 × 1024 and on both
  sources. `top` constraint kept the drawn y at every height (scrim grew 900 → 1100).

**Drawn-size read-back.** Baseline snapshot of both 9-node subtrees before the first write (stored in
the plugin `storage` under `t_95857408_base`), diffed by id in a later call after clone cleanup:
**0 geometry / 0 ink / 0 text / 0 visibility / 0 fill-stroke-opacity diffs, 0 added, 0 missing** on
both frames; the only changed fields are the constraints (`scrim` `left/top → leftright/topbottom`,
`menu-card` `left/top → right/top`). Frames stay at `390 × 844` at `0, 67060` and `1440 × 900` at
`438, 72236`, `flex = null`, direct children 2.

**Cleanup.** All 6 clones removed; page back to **170 roots**, **0 `TMP-`**, **19,064 shapes**, **625
interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; interactions
kept on both sources (4 each, listed above); no export files written to `docs/penpot/exports`.

### DSN-12 · Library error — laptop — frame-level + nested constraints, 1280/1024 and 1100 height measured — 2026-12-15

Card `t_dd03d0d5`. File `V01.1`, page `Page 1`. One root board, `DSN-12 · Library error — laptop`
(`438, 2928`, **1440 × 900**, **277 nodes** incl frame, **13 direct children**)
opened `frame.flex = null` with every direct child `left`/`top` — **not already responsive**, not
skipped. Page **170 roots**, **0 `TMP-`**, **625 interactions** (506 navigate-to / 85 open-overlay /
34 close-overlay), **0 dangling**; no export; no master edited.

The frame carries 13 direct children and 1 interaction: `menu-slot` `open-overlay` →
`menu / Overflow — laptop`.

**Mechanism.** The frame stays layout-less and takes constraints alone. The body is the library
screen over a full-bleed scrim with a centred dialog: rail 240 fixed, content column
`x 264 … frame − 24` (1152 → **992 → 736**), dialog fixed `406 × 194` centred on both axes.

- **Direct frame children (13 nodes, 26 writes)** — 10 `leftright`/`top`: `header`, `lib-label`,
  `lib-rule`, `row-own`, `heading-30`, `rule-30`, `row-30`, `heading-60`, `rule-60`, `row-60`;
  `nav-rail` `left`/`topbottom`; `scrim` `leftright`/`topbottom`; `dialog` `center`/`center`.
  Direct histogram: `leftright/top` 10, `left/topbottom` 1, `leftright/topbottom` 1,
  `center/center` 1.
- **Shell instance overrides (2 nodes)** — `header` is a `cmp / screen-header` instance (its own
  flex row absorbs the width: `title-block` 1080 → **920 → 664** at `leftMargin 16`, `menu-slot`
  x 1376 → **1216 → 960** at the 24 px right inset, `title`/`subtitle` inks 98.79 / 63.89 wide and
  unchanged) and its `bottom-rule` takes `leftright`/`top` (master still `left`/`top`).
  `nav-rail` is a `cmp / nav-rail` instance (its own flex column absorbs height: box 240 × 900 →
  240 × 1100, `spacer` 468 → 668, `rail-foot` y 724 → **924**, bottom inset 54) and its `nav-edge`
  takes `left`/`topbottom` (1 × 900 → **1 × 1100** on the height proof).
- **Rows (3 rows × 4 children)** — each row `leftright`/`top`; inside each row `name` / `desc` /
  `meta` `leftright`/`top` with the drawn right inset `468` (24 gap + 420 preview + 24 right inset
  baked in: 660 → **500 → 244** box, left 24), `preview` `right`/`top` (keeps its drawn 420 × 68,
  right inset 24: frame x 972 → **812 → 556**, row-local 708 → **548 → 292**). The text → preview
  gap stays 24 at every width (708 − 684, 548 − 524, 292 − 268). The preview internals (16 / 102 /
  82 nodes on `row-own` / `row-30` / `row-60`) stay `left`/`top` inside the fixed 420 × 68 box —
  nothing stretched or scaled.
- **Dialog** — fixed 406 × 194 centred: x 517 → **437 → 309** at 1280 / 1024, y 353 at 900 height
  (**453** at 1100 height); its internals (`title` / `count` / `rule` / `action` at 24, 18 / 52 /
  106 / 122, width 358) stay left as drawn because the card never resizes.
- **`header/back`, `nav-rail/active-bg`, header `subtitle`** stay hidden exactly as drawn;
  `nav-rail/nav-item-*`, `nav-rail/spacer`, `nav-rail/rail-foot` are flex-driven and need no
  constraint write.

**Writes.** **54 constraint property writes on 27 nodes** (13 direct × 2 + 14 nested × 2: `header/
bottom-rule`, `nav-rail/nav-edge`, 3 × (`name`, `desc`, `meta`, `preview`)) — **29 changed values**
(15 direct + 14 nested), 25 no-ops on values already set (the `top` halves of the /top nodes and the
`left` of `nav-edge`). 0 reparents, 0 new boards, 0 resizes, 0 layoutChild writes; node count stays
**277** (13 direct).

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` x, w | 280, 1080 | 280, **920** | 280, **664** |
| header `title` / `subtitle` ink | 280, 6.07 · 98.79 × 32.06 / 280, 39.78 · 63.89 × 16.84 | unchanged (1 line) | unchanged (1 line) |
| header `menu-slot` x (40 × 40) | 1376 | **1216** | **960** |
| `nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| `lib-label` / `lib-rule` box (x,w) | 264, 1152 | 264, **992** | 264, **736** |
| `heading-30` / `rule-30` box (x,w) | 264, 1152 | 264, **992** | 264, **736** |
| `heading-60` / `rule-60` box (x,w) | 264, 1152 | 264, **992** | 264, **736** |
| 3 rows `row-own` / `row-30` / `row-60` | 264, y 120 / 272 / 424, 1152 × 108 | 264, same y, **992 × 108** | 264, same y, **736 × 108** |
| row `name` / `desc` / `meta` box (x,w) | 288, 660 | 288, **500** | 288, **244** |
| row `preview` box (frame x, y) | 972, y+20, 420 × 68 | **812**, same y | **556**, same y |
| preview right inset in row | 24 | **24** | **24** |
| `scrim` | 1440 × 900 | **1280 × 900** | **1024 × 900** |
| `dialog` box (x, y) | 517, 353, 406 × 194 | **437**, 353 | **309**, 353 |
| dialog `title`/`count`/`rule`/`action` x (358 wide) | 541 | **461** | **333** |

Row inks stay one line at every width, box widths 660 → 500 → 244: names max **137.88**
(`Over-Under 3 × 12`), desc max **219.5** (`Short shorts that hold you near VO2max.`), meta max
**73.71** (`60 min · Z3–Z4`) — ink heights 24.04 / 16.84 / 16.02 unchanged; at 1024 the desc box
runs 288…532 and its ink ends 507.5 (**24.5 px slack**), the name ink 425.88 and the meta ink 361.71.
Heading / label inks stay at x 264 (`lib-label` 82.18, `heading-30` 55.79, `heading-60` 55.79 wide).

**Height proof (`TMP-12L-1100H`, 1440 × 1100).** `nav-rail` 240 × **1100**, `nav-edge` 1 × **1100**,
`spacer` 216 × **668** at y 256, `rail-foot` y 724 → **924** (bottom inset 54 unchanged); `scrim`
1440 × **1100**; `dialog` y 353 → **453** and its four children y 371/405/459/475 → **471 / 505 /
559 / 575**; all content columns keep the drawn 1152 width and y's.

**Off-canvas clones — 3 created / 3 deleted** (`TMP-12L-1280` at 6000, 2928, `TMP-12L-1024` at 7600,
2928, `TMP-12L-1100H` at 9200, 2928; created after the final write, measured in a call separate from
creation and from the write, then deleted):

| clone | nodes | box out frame vis / all | box out parent vis / all (children) | ink out frame | ink out parent | ink pairs | wraps / ink-width changes |
|---|---|---|---|---|---|---|---|
| `TMP-12L-1280` | 277 | 0 / 0 | 0 / 0 | 0 | 3 (drawn) | 0 | 0 / 3 (clone metric) |
| `TMP-12L-1024` | 277 | 0 / 0 | 0 / 0 | 0 | 3 (drawn) | 0 | 0 / 3 (clone metric) |
| `TMP-12L-1100H` | 277 | 0 / 0 | 0 / 0 | 0 | 3 (drawn) | 0 | 0 / 3 (clone metric) |

- **0 visible boxes out of frame / out of a child parent** at every clone (the raw parent check's
  one hit is the clone root itself against the page's `Root Frame` board, not a child).
- **3 ink-out-of-parent hits are drawn-state** on all four reads (source + clones):
  `/nav-rail/rail-foot/device-row-1…3/rail-device-1…3` — 14.25-high ink inside the 14-high
  `device-row` box (`Trainer · Kickr`, ink 63.04 × 14.25 in a 178 × 14 box); identical on the 1440
  source, 0 new.
- **The 3 ink-width diffs are a clone glyph metric**: the nav-rail item glyphs `▮` / `◷` / `◈`
  (24 × 24 text boxes at `nav-item-1` / `-3` / `-4`) read 15.08 / 15.08 / 16.88 × 26.86 inside every
  clone (source 18 / 12.96 / 19.96 × 30.58) — the same values on the pure-height `1100H` clone, so
  it is the clone renderer, not a reflow; source re-read untouched at 30.58 high.
- **0 ink pairs, 0 wraps** at every clone and the source; every visible text keeps its drawn ink box
  except the three clone glyph metrics.

**Drawn-size read-back.** Baseline snapshot of all 277 nodes incl frame before the first write
(stored in plugin `storage` under `t_dd03d0d5_base`), diffed by id after the writes and again after
clone cleanup: **0 geometry / 0 ink / 0 text / 0 fill / 0 visibility diffs, 0 added, 0 missing** on
both; 27 nodes carry changed constraint values; frame stays at `438, 2928`, **1440 × 900**,
`flex = null`, 13 direct children.

**Findings — left open, not created here.**

- **`rail-device-1…3` ink overhangs its 14-high parent by 0.25 px** (glyph ink 14.25 in the
  `device-row` box; pre-existing, identical at 1440 and all clones).
- **Nav-rail glyph icons are a clone-metric family** — the `▮` / `◷` / `◈` ink boxes change only in
  the clones (incl. the pure height clone), boxes stay 24 × 24, source unchanged; same class as the
  L09 / DSN-14 `glyph-minus` clone metric.
- **Dialog internals and row previews stay left as drawn** — the dialog card never resizes
  (fixed 406 × 194, centred), the preview boxes never resize (fixed 420 × 68, right-anchored);
  their children are layout-less inside them and move with the card/box.
- **Masters untouched** (`cmp / screen-header`, `cmp / nav-rail` read back: `bottom-rule` and
  `nav-edge` still `left`/`top` in the masters); the two shell overrides and all row constraints are
  per-copy writes on this frame.

**Cleanup.** All 3 clones (`TMP-12L-1280`, `TMP-12L-1024`, `TMP-12L-1100H`) removed; page back to
**170 roots**, **0 `TMP-`**, **19,065 shapes**, **625 interactions** (506 / 85 / 34), **0 dangling**;
source re-read in a later call: 277 nodes, 0 geometry / 0 ink / 0 text / 0 fill / 0 visibility diffs,
`flex = null`, 13 direct children; interaction kept (`menu-slot` → `menu / Overflow — laptop`); no
export files written to `docs/penpot/exports`.

### DSN-13 · Trusted devices — laptop — frame-level + nested constraints, 1280/1024 and 1100 height measured — 2026-12-15

Card `t_0bdf1372`. File `V01.1`, page `Page 1`. One root board, `DSN-13 · Trusted devices — laptop`
(`438, 51376`, 1440 × 900, `flex = null`, **111 nodes incl. frame / 110 descendants**, **21 direct
children**, 0 interactions on the frame). Page **170 roots**, **625 interactions** (506 navigate-to /
85 open-overlay / 34 close-overlay), **19,065 shapes**, **0 dangling**; 0 `TMP-` left, no export, no
master edit.

**Mechanism.** The frame stays layout-less and takes constraints alone: rail 240 fixed, content
column `x 264 … frame − 24` (1152 → **992 → 736**), header instance full width, two trailing `Unpair`
labels right-anchored at the drawn 24 px inset. The 5 `pref-row-wide` flex rows get capped `fill`
`value-block`s (`fill` alone on the 3 full rows, `fill` + `maxWidth 720` + `rightMargin 132` on the
two `Unpair` rows so the 32 gap + 100 label slot keeps its drawn 132 px) and `leftright` on the
absolute `value` / `divider`.

- **Direct frame children (21 nodes, 42 writes)** — 18 `leftright`/`top`: `cmp / screen-header`, the 3
  `cmp / section-label`, the 3 `section-rule`, the 5 `cmp / pref-row-wide`, the 6 `trust-line` texts
  (`trust-line-0` … `trust-line-4` incl. the second `trust-line-4` at y 622); `cmp / nav-rail`
  `left`/`topbottom`; `unpair-Pixel`, `unpair-Tab` `right`/`top`. Direct histogram: `leftright/top`
  18, `left`/`topbottom` 1, `right`/`top` 2.
- **Shell instance overrides (2 nodes)** — `header` (`cmp / screen-header`) is a flex row that absorbs
  width (`title-block` 1036 → **876 → 620**, `menu-slot` x 1376 → **1216 → 960**, `title` /
  `subtitle` inks 160.56 × 32.06 / 273.69 × 16.84 unchanged) and its `bottom-rule` takes
  `leftright`/`top`. `nav-rail` is a flex column that absorbs height (240 × 900 → 240 × **1100** on
  the height proof, `spacer` 468 → **668** at y 256, `rail-foot` y 724 → **924**, bottom inset 54) and
  its `nav-edge` takes `left`/`topbottom` (1 × 900 → **1 × 1100**).
- **Rows (5 rows × 2 nested nodes = 10 constraint writes + 9 `layoutChild` writes on 5
  `value-block`s)** — each row `leftright`/`top` (`void-row` stays `fill`, `label-block` 300 `fix`);
  `value-block` `horizontalSizing` `fix` → **`fill`** on all 5, `maxWidth` **720** and `rightMargin`
  **132** on the two `Unpair` rows (`y 168`, `y 224`), and the absolute `value` text + `divider` go
  `left`/`top` → **`leftright`/`top`**. Widths: `value-block` **852 → 692 → 436** on the 3 full rows
  and **720 → 560 → 304** on the 2 `Unpair` rows. `value` inks keep their drawn right inset:
  24 on full rows, **156** on `Unpair` rows (= 132 reserve + 24 block inset), leaving the same
  **95.13 px** ink gap to `unpair-Pixel` / `unpair-Tab` (ink right inset 24, 36.87 wide) at every
  width. `divider` 1152 × 1 → **992 / 736 × 1**.
- **`trust-line`s** — boxes 1152 → **992 → 736** wide (5 × 20 high, the y-622 one 18 high); ink x 264,
  widths 565.98 / 512.43 / 549.98 / 489.85 / 429.98 / 769.73 × 16.84.

**Writes.** **66 constraint property writes on 33 nodes** (21 direct × 2 + 14 nested × 2: `header/
bottom-rule`, `nav-rail/nav-edge`, 5 × (`value`, `divider`)) — **33 changed values** (21 direct + 2
shell + 10 row), 33 no-ops; plus **9 `layoutChild` sizing writes on 5 `value-block` nodes** (5
`horizontalSizing` `fill`, 2 `maxWidth` 720, 2 `rightMargin` 132). 0 reparents, 0 new boards, 0
resizes; node count stays **111** (21 direct). Distinct nodes touched: **38**.

| measure | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `screen-header` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280 × 64 / 1280 × 1** | **1024 × 64 / 1024 × 1** |
| header `title-block` (x, w) | 324, 1036 | 324, **876** | 324, **620** |
| header `menu-slot` x (40 × 40) | 1376 | **1216** | **960** |
| `nav-rail` / `nav-edge` | 240 × 900 / 1 × 900 | unchanged | unchanged |
| 3 `section-label` box (x, y, w) | 264, 80 / 312 / 432, 1152 | 264, same y, **992** | 264, same y, **736** |
| 3 `section-rule` box (x, y, w) | 264, 104 / 336 / 456, 1152 | 264, same y, **992** | 264, same y, **736** |
| 5 `cmp / pref-row-wide` (x, y, w) | 264, 112 / 168 / 224 / 344 / 670, 1152 × 56 | 264, same y, **992 × 56** | 264, same y, **736 × 56** |
| 3 full-row `value-block` (row-local x, w) | 300, 852 | 300, **692** | 300, **436** |
| 2 `Unpair`-row `value-block` (row-local x, w) | 300, 720 | 300, **560** | 300, **304** |
| `value` ink right inset (row right − ink) | 24 / 156 | **24 / 156** | **24 / 156** |
| `value` ink gap to `Unpair` ink | — / 95.13 | 95.13 | 95.13 |
| `unpair-Pixel` / `unpair-Tab` box (x, 100 × 56) | 1316 | **1156** | **900** |
| `unpair` ink right inset | 24 | 24 | 24 |
| row `divider` (x, row+55, w × 1) | 264, 1152 | 264, **992** | 264, **736** |
| 6 `trust-line` boxes (x, w, h) | 264, 1152 × 20 / 18 | 264, **992** | 264, **736** |

**Height proof (`TMP-13L-1100H`, 1440 × 1100).** `nav-rail` 240 × **1100**, `nav-edge` 1 × **1100**,
`spacer` 216 × **668** at y 256, `rail-foot` y 724 → **924** (bottom inset 54 unchanged); header and
all content keep the drawn 1440 widths and y's.

**Off-canvas clones — 3 created / 3 deleted** (`TMP-13L-1280` at 6000, 51376, `TMP-13L-1024` at
7600, 51376, `TMP-13L-1100H` at 9200, 51376; created after the final write, measured in calls
separate from creation and from the write, then deleted):

| clone | nodes (incl. frame) | box out frame vis / all | box out parent vis / all (children) | ink out frame | ink out parent | ink pairs | wraps / ink-width changes |
|---|---|---|---|---|---|---|---|
| `TMP-13L-1280` | 111 | 0 / 0 | 10 / 10 (pre-existing) | 0 | 0 | 0 | 0 real / 3 glyph metrics |
| `TMP-13L-1024` | 111 | 0 / 0 | 10 / 10 (pre-existing) | 0 | 0 | 0 | 1 real / 3 glyph metrics |
| `TMP-13L-1100H` | 111 | 0 / 0 | 10 / 10 (pre-existing) | 0 | 0 | 0 | 0 real / 3 glyph metrics |

- **Box out of parent 10 at every clone is drawn-state**: on all 5 rows `label-block` / `value-block`
  (56 high) sit inside the 55-high `void-row`; identical 10 hits on the 1440 source.
- **0 ink out of frame, 0 ink out of parent, 0 visible ink pairs** at every clone and the source.
- **1 real wrap at 1024**: the y-622 `trust-line-4` (“Replication copies the whole store …”) wraps to
  two lines, ink 769.73 × 16.84 → **735.93 × 32.84** in the 736 × 18 box (ink extends 14.84 below its
  box, frame-relative y 622.78 … 655.62; next row starts 670, 14.38 gap; 0 ink pairs, 0 ink outside
  the frame). Copy is not reworded per breakpoint.
- **3 glyph-metric diffs are the clone renderer**: nav-rail glyphs `▮` / `◷` / `◈` at `nav-item-1/3/4`
  read 15.08 / 15.08 / 16.88 × 26.86 in every clone (incl. pure-height) vs 18 / 12.96 / 19.96 × 30.58
  on the source; boxes stay 24 × 24. Same class as DSN-12 / L09 / DSN-14.

**Drawn-size read-back.** Baseline snapshot of all 111 nodes incl. frame before the first write
(stored in plugin `storage` under `t_0bdf1372_base`), diffed by id after the writes, after the
`rightMargin` correction and again after clone cleanup: **0 geometry / 0 ink / 0 text / 0 fill /
0 visibility diffs, 0 added, 0 missing** on all three; 33 nodes carry changed constraint values and
5 `value-block`s carry the new `layoutChild` sizings; frame stays at `438, 51376`, **1440 × 900**,
`flex = null`, 21 direct children.

**Findings — left open, not created here.**

- **`trust-line-4` (y 622, box 1152 × 18) wraps to 2 lines at 1024** — ink 735.93 × 32.84 in the
  736 × 18 box (769.73 × 16.84 at 1440 / 1280); the drawn box is 18 high while its five siblings are
  20 high. Ink stays 14.38 px above the next row, 0 ink pairs, 0 ink outside frame. Shortening the
  copy globally is an operator decision.
- **10 visible box-overhang hits are pre-existing**: `label-block` and `value-block` are 56 high
  inside the 55-high `void-row` on all 5 rows (drawn state, identical at 1440 and every clone).
- **`rail-device-1…3` ink overhangs its 14-high parent by 0.25 px** (glyph ink 14.25; pre-existing,
  identical at 1440 and all clones; inside the 0.51 px tolerance used for the clone checks).
- **Nav-rail glyph icons `▮` / `◷` / `◈` are a clone-metric family** (ink boxes shrink only in clones
  incl. the pure height clone; boxes stay 24 × 24; source unchanged).
- **`value` / `unpair` inks are right-aligned inside fixed-width boxes** — the `value` block and the
  two frame-level `Unpair` labels never resize; their children move with them.
- **Masters untouched** — only per-copy constraint and `layoutChild` overrides on this frame; no
  component master was edited (no master lookup shape at root, no library component write).

**Cleanup.** All 3 clones (`TMP-13L-1280`, `TMP-13L-1024`, `TMP-13L-1100H`) removed; page back to
**170 roots**, **0 `TMP-`**, **19,065 shapes**, **625 interactions** (506 / 85 / 34), **0 dangling**;
source re-read in a later call: 111 nodes, 0 geometry / 0 ink / 0 text / 0 fill / 0 visibility diffs,
`flex = null`, 21 direct children; no export files written to `docs/penpot/exports`.

### DSN-15 · Scale at min — laptop — frame-level + nested constraints + plot box and session cells, 1280/1024 and 1100 height measured — 2026-12-15

Card `t_26e6eb45`. File `V01.1`, page `Page 1`; root `DSN-15 · Scale at min — laptop` at
`3400, 63000`, **1440 × 900**, `flex = null`, 9 direct children all `left`/`top` on open —
**not already responsive**, nothing skipped. 166 → **178 nodes incl frame** (88 text layers,
0 hidden; the frame carries 0 interactions), **7 component-instance roots** (`cmp / ride-topbar`,
`cmp / stat-power`, `cmp / stat-target`, `cmp / stat-trio`, `interval-queue/cmp / current`,
`cmp / overview`, `bottom-bar/cmp / segmented`); **12 new transparent boards** (`plot` 1,
`xlabel-slot-0…5` 6, `session-cell-0…4` 5). Page **170 roots**, **0 `TMP-`**, **625 interactions**
(506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; no export; no master edited.

**Mechanism.** The L03 Ride shell by constraints, frame stays layout-less: a fixed 360 stats column
at x 32 (`cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue`), the right column
`x 424 … frame − 32` (`graph`, `cmp / overview`, `session`), a 1440 × 64 `cmp / ride-topbar` and a
1440 × 88 `bottom-bar`.

- **direct (5 write nodes)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`
  `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; the 4 stats blocks stay `left`/`top`.
- **ride-topbar instance (3)** — `bottom-rule` `leftright`/`top`; `name-block/name` `leftright`/`top`
  (box 1116 → **956 → 700**); `cmp / scale-stepper` `right`/`top` (24 inset) 1226 → **1066 → 810**;
  `exit` stays `24, 10` 44 × 44.
- **bottom-bar (3)** — `top-border` `leftright`/`top`; `device-chips` `right`/`top` (drawn inset 216
  = 24 + 176 `segmented` + 16 gap; 304 × 32) 920 → **760 → 504**; `cmp / segmented` `right`/`top`
  (24 inset) 1240 → **1080 → 824**; `pause` (`32, 20` 168 × 48) and `next-block` (`400, 20`
  144 × 48) stay `left`.
- **graph** — new transparent **`plot`** board at graph-local `64, 78`, **832 × 379** (`fills = []`,
  `strokes = []`, `clipContent = false`), inserted at graph index 0, `leftright`/`top` right inset
  **88** (graph 984 → **824 → 568**, plot 832 → **672 → 416**). Inside: 9 `grid-*`
  `leftright`/`top`; 17 data shapes `scale`/`top` (`block-fill-1…7`, `block-line-1…6`,
  `plan-profile`, `cursor`, `trace-power`, `trace-hr`) — 26 shapes reparented, page coords kept by
  `appendChild` (0 position fixes). Six new transparent **`xlabel-slot-0…5`** at plot-local x
  `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y `365`, 166 × 14, `scale`/`top`, each holding its
  `xlabel-*` at slot-local `67, 0` (32 × 14 box kept, `center`/`top`; 6 reparents). Outside the
  plot: `rail` and `rail/rail-rule` `leftright`/`top`; the 8 `hrtick-60…200` and `axis-hr-unit`
  `right`/`top` (inset 8) graph-local 904 → **744 → 488** (frame x 1328 → **1168 → 912**);
  `window-switch` already `right` in the baseline (752 → 592 → 336); `window-span` (`64`, 320),
  `tick-0…400`, `axis-power-unit` (`64, 58`, frame `488, 146`) stay `left`/`top`.
- **overview instance (15)** — `block-0…6`, `ov-label-0…6`, `position` `scale`/`top`.
- **session — five new transparent `session-cell-0…4`** at session-local x
  `0 / 197 / 394 / 591 / 788`, y 0, **196 × 64**, `scale`/`top`; inside each the `-label` and
  `-value` `leftright`/`top` (196 → **164.13 → 113.14**) and the `-unit` (cells 1–4) `left`/`top`
  at wrapper-local x 42 / 43 / 29 / 61 (14 texts reparented).

**Writes.** **92 changed constraint values on 91 nodes** (79 pre-existing + 12 new boards) —
6 direct on 5 nodes (4 `leftright` + `bottom-bar` `leftright`/`bottom`, the frame's only vertical
change), 3 topbar, 3 bottom-bar, 11 graph-outside-plot, 39 plot group (`plot` 1, 9 grids 9,
17 data 17, 6 slots 6, 6 labels 6), 15 session (5 boards 5, 10 texts 10), 15 overview; plus no-op
`top` vertical re-writes on the pre-existing nodes and 4 no-op `left` re-writes on the units;
**46 reparents**; 0 pre-existing boxes resized, frame `flex = null`, no master edit. One plugin
note: the `plot` board's own `leftright` write was dropped in its creation call (read back `left`)
and stuck in the next call — the same same-call drop as the documented shell-instance constraint.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280** | **1024** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink (`Sweet Spot · 40 min`) | `84, 15.07` 202.71 × 32.06 (topbar-local) | unchanged | unchanged |
| `exit` (topbar-local) | `24, 10` 44 × 44 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88 / 232 / 316 / 436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | `64, 78` 832 × 379 | `64, 78` **672** × 379 | `64, 78` **416** × 379 |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-1` / `block-fill-7` w | 166 / 67 | **134.08 / 54.12** | **83 / 33.5** |
| `block-line-1…6` / `cursor` w | 1 | **0.81** | **0.5** |
| `plan-profile` | 832 × 90.9 | **672** × 90.9 | **416** × 90.9 |
| `trace-power` / `trace-hr` | 832 × 353 | **672 × 353** | **416 × 353** |
| `xlabel-slot-0` / `-5` frame x, w | `405` / `1237`, 166 × 14 | **`420.96` / `1092.96`, 134.08** | **`446.5` / `862.5`, 83** |
| `xlabel-0…5` ink x starts (frame) | 478.44 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 478.44 · 609.79 · 744.17 · 878.91 · 1013.31 · 1147.71 | 478.44 · 558.71 · 642.21 · 725.31 · 808.51 · 891.71 |
| `tick-0…400` / `axis-power-unit` | `424, y` 56 × 14 / `488, 146` 60 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` | frame x `1328` (graph-local 904), 72 × 14 | **1168** (744) | **912** (488) |
| `rail` / `rail-rule` (graph-local) | 984 / 984 | **824** | **568** |
| `window-switch` / `window-span` (graph-local) | `752` 216 × 32 / `64` 320 × 16 | **592** / `64` | **336** / `64` |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` / `block-6` | 196.8 / 59.04 / 78.72 | **164.8 / 49.4 / 65.92** | **113.6 / 34.08 / 45.44** |
| `ov-label-6` frame x / `position` local x, w | `1329.28` / `737`, 2 | **`1182.08` / `617.16`, 1.67** | **`946.56` / `425.42`, 1.15** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `session-cell-0…4` x (session-local), w | `0 / 197 / 394 / 591 / 788`, 196 | **`0 / 164.97 / 329.93 / 494.9 / 659.87`, 164.13** | **`0 / 113.72 / 227.43 / 341.15 / 454.86`, 113.14** |
| `cell-4-value` ink x / `cell-4-unit` ink x (frame) | 1212 / 1273 | **1083.87 / 1144.87** | **878.86 / 939.86** |
| `cell-4-unit` ink right x (frame) | 1294.07 | **1165.94** | **960.93** |
| unit ink gap after value (cells 1–4) | 3.27 / 4.27 / 3.18 / 2.89 | same | same |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / **1280 × 1** | **1024** × 88 / **1024 × 1** |
| `pause` / `next-block` (bottom-bar-local) | `32, 20` 168 × 48 / `400, 20` 144 × 48 | unchanged | unchanged |
| `device-chips` (drawn right inset 216), w | `920`, 304 × 32 | **`760`**, 304 | **`504`**, 304 |
| `cmp / segmented` (24 inset) | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |

At every width: graph / overview / session right edge = `frame − 32` (1408 / 1248 / 992); plot right
inset 88; hrtick and `axis-hr-unit` right inset 8 (plot right 1368 / 1208 / 952 → hrtick 1328 /
1168 / 912); `scale-stepper` and `segmented` right inset 24; `device-chips` right inset 216 with the
drawn 16 px gap to `segmented` (chips right 1224 / 1064 / 808); `pause` / `next-block` stay at
32 / 400. x-label inks stay one line (ink 19.12 / 24.58 × 14.24 at every width); gaps between
adjacent inks at 1024 are 61.15 / 58.92 / 58.52 / 58.62 / 58.62 (min **58.52** > chart law 48).
Session labels (max ink 64.39) and values (max ink 58.11) fit the 113.14-wide cell at 1024;
`cell-4-unit` ink 21.07 ends at 960.93 inside the cell's 992 edge.

**Height proof** (`TMP-15-1100H`, 1440 × 1100): `bottom-bar` y 812 → **1012**
(`top-border`, `pause` / `next-block`, `device-chips`, `segmented` move with it); full-screen laptop
bar sits flush at the frame bottom as drawn (the L03 record, bottom inset 0); every other box keeps
its drawn y (topbar 0, stats 88 / 232 / 316 / 436, graph 88, overview 596, session 684, rail y 0).

**Off-canvas clones — 3 created / 3 deleted** (`TMP-15-1280` at 6000, 63000, `TMP-15-1024` at
7600, 63000, `TMP-15-1100H` at 9200, 63000; created after the final writes, measured in a call
separate from creation and the write, then deleted):

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink out parent | ink pairs | wraps / ink changes |
|---|---|---|---|---|---|---|---|
| `TMP-15-1280` | 178 | 0 / 0 | 3 / 3 | 0 | 2 | 1 (20.3 px²) | 0 / 0 |
| `TMP-15-1024` | 178 | 0 / 0 | 4 / 4 | 0 | 2 | 1 (20.29 px²) | 0 / 0 |
| `TMP-15-1100H` | 178 | 0 / 0 | 3 / 3 | 0 | 2 | 1 (20.29 px²) | 0 / 0 |

- **Box out of parent 3 at 1440 / 1280 / 1100H is the drawn state**: `interval-queue/cmp / current/
  main-row/name-block` (200 × 18 at y 24 in the 252 × 40 row, 2 px), and the two **transparent**
  `xlabel-slot-0` / `-5` centred on the plot edges (166 wide, overhang the plot by 83 px at 1440 →
  67.04 at 1280 → 41.5 at 1024; slot-5 right edge 1403 / 1227.04 / 945.5 stays inside `graph`
  1408 / 1248 / 992; `clipContent = false`). At 1024 the extra visible hit is
  `session-cell-4/cell-4-unit` (60-wide box at wrapper-local 61 in the 113.14-wide cell, 7.86 px
  box-only; ink ends inside, above).
- **Ink out of parent 2 at every width** = `cmp / scale-stepper/label` (ink 14.25 high in the
  12-high label box, overhangs the stepper top by 1 px) and `cmp / current/main-row/name-block/
  current-sub` (ink 15.54); both identical at 1440 and every clone, 0 new. **Ink out of frame 0**
  on all four.
- **The one ink pair at every width is pre-existing**: body × body `graph/hrtick-200 ×
  graph/axis-hr-unit` **20.3 px²** (the 1.24 px vertical overlap of the 14.24-high `bpm` and `200`
  inks in the 72-wide HR gutter; identical at 1440).
- **0 wraps, 0 ink-width/height changes at every width** (no glyph-metric diff either — unlike
  DSN-14's `glyph-minus`, the stepper texts measure identical on these clones).
- **Trace geometry scales horizontally only**: `plan-profile` 90.9 high and `trace-power` /
  `trace-hr` 353 high unchanged; `block-fill-1…7` scale x / w only.

**Findings (left open, not created here).**

- **`bottom-bar` sits flush at the frame bottom as drawn** (`0, 812`, 88 high → 900; no inset — the
  L03 laptop ride rule). The 1100H proof moves it to y 1012 and keeps the 88 height.
- **`cell-4-unit` box overhangs `session-cell-4` by 7.86 px at 1024** (box 60 wide at wrapper-local
  61 in the 113.14-wide wrapper; ink 21.07 wide ends at 960.93 inside the 992 edge) — the L09 /
  DSN-02 / DSN-14 wrapper class, box-only.
- **3 box-only / 2 ink-out parent + 1 ink pair are pre-existing**, listed above; identical on the
  1440 source and every clone.
- **`plot` z-order.** The 26 moved shapes were appended in their drawn order (fills, grids,
  block-lines, plan-profile, cursor, traces) into `plot` at graph index 0, so fills stay under
  grids and traces stay on top; `rail` (y 0…48) stays a `graph` child above the plot (y 78).
- **Masters untouched** — `cmp / ride-topbar`, `cmp / overview`, `cmp / segmented`, `cmp /
  scale-stepper`, `cmp / stat-*`, `cmp / current` read back pristine (their masters still carry
  `left`/`top`); all writes are per-copy overrides on this frame. No frame carries a flex layout;
  the 12 new boards are transparent (`fills = []`, `strokes = []`, `clipContent = false`).

**Drawn-size read-back.** Baseline snapshot of all 166 nodes incl frame before the first write
(stored in plugin `storage` under `t_26e6eb45_base`), diffed by id in later calls after the writes
and again after clone cleanup: **0 geometry / 0 ink / 0 text / 0 visibility diffs, 0 missing**;
+12 transparent boards; 79 pre-existing nodes carry changed constraint values; frame stays at
`3400, 63000`, **1440 × 900**, `flex = null`, 9 direct children (histogram: `leftright/top` 4,
`left/top` 4, `leftright/bottom` 1).

**Cleanup.** All 3 clones (`TMP-15-1280`, `TMP-15-1024`, `TMP-15-1100H`) removed; page back to
**170 roots**, **0 `TMP-`**, **19,076 shapes** (root walk incl the 12 new boards), **625
interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 178 nodes, 0
geometry / 0 ink / 0 text / 0 visibility diffs, frame 1440 × 900, `flex = null`, 9 direct children;
no export files written to `docs/penpot/exports`.

### `L03 Ride — 10 min` — frame-level + nested constraints + plot box and session cells, 1280/1024 and 1100 height measured — 2026-12-15

Card `t_22f87dac`. File `V01.1`, page `Page 1`; root `L03 Ride — 10 min` at `438, 20040`,
**1440 × 900**, `flex = null`, 9 direct children all `left`/`top` on open — **not already
responsive**, nothing skipped. 158 → **170 nodes incl frame** (88 text layers, 0 hidden; the frame
carries 1 interaction, `bottom-bar/pause` → `DSN-14 · Paused — laptop`), **7 component-instance
roots** (`cmp / ride-topbar`, `cmp / stat-power`, `cmp / stat-target`, `cmp / stat-trio`,
`interval-queue/cmp / current`, `cmp / overview`, `bottom-bar/cmp / segmented`); **12 new
transparent boards** (`plot` 1, `xlabel-slot-0…5` 6, `session-cell-0…4` 5). Page **170 roots**,
**0 `TMP-`**, **19,088 shapes**, **625 interactions** (506 navigate-to / 85 open-overlay / 34
close-overlay), **0 dangling**; no export; no master edited.

**Mechanism.** The L03 Ride shell by constraints, frame stays layout-less: a fixed 360 stats column
at x 32 (`cmp / stat-power`, `stat-target`, `stat-trio`, `interval-queue`), the right column
`x 424 … frame − 32` (`graph`, `cmp / overview`, `session`), a 1440 × 64 `cmp / ride-topbar` and a
1440 × 88 `bottom-bar`.

- **direct (5 nodes, 6 writes)** — `cmp / ride-topbar`, `graph`, `cmp / overview`, `session`
  `leftright`/`top`; `bottom-bar` `leftright`/`bottom`; the 4 stats blocks stay `left`/`top`.
- **ride-topbar instance (3)** — `bottom-rule` `leftright`/`top`; `name-block/name` `leftright`/`top`
  (box 1116 → **956 → 700**); `cmp / scale-stepper` `right`/`top` (24 inset) 1226 → **1066 → 810**;
  `exit` stays `24, 10` 44 × 44.
- **bottom-bar (3)** — `top-border` `leftright`/`top`; `device-chips` `right`/`top` (drawn inset 216
  = 24 + 176 `segmented` + 16 gap; 304 × 32) 920 → **760 → 504**; `cmp / segmented` `right`/`top`
  (24 inset) 1240 → **1080 → 824**; `pause` (`32, 20` 168 × 48) and `next-block` (`400, 20`
  144 × 48) stay `left`.
- **graph** — new transparent **`plot`** board at graph-local `64, 78`, **832 × 379** (`fills = []`,
  `strokes = []`, `clipContent = false`), inserted at graph index 0, `leftright`/`top` right inset
  **88** (graph 984 → **824 → 568**, plot 832 → **672 → 416**). Inside: 9 `grid-*` `leftright`/`top`;
  9 data shapes `scale`/`top` (`block-fill-4…6`, `block-line-4…5`, `plan-profile`, `cursor`,
  `trace-power`, `trace-hr`) — 18 shapes reparented, page coords kept by `appendChild` (0 position
  fixes). Six new transparent **`xlabel-slot-0…5`** at plot-local x
  `-83 / 83 / 250 / 416.2 / 582.6 / 749`, y `365`, 166 × 14, `scale`/`top`, each holding its
  `xlabel-*` at slot-local `67, 0` (32 × 14 box kept, `center`/`top`; 6 reparents). Outside the
  plot: `rail` and `rail/rail-rule` `leftright`/`top`; the 8 `hrtick-60…200` and `axis-hr-unit`
  `right`/`top` (inset 8) graph-local 904 → **744 → 488** (frame x 1328 → **1168 → 912**);
  `window-switch` already `right` in the baseline (752 → 592 → 336); `window-span` (`64`, 320),
  `tick-0…400`, `axis-power-unit` (`64, 58`) stay `left`/`top`.
- **overview instance (15)** — `block-0…6`, `ov-label-0…6`, `position` `scale`/`top`.
- **session — five new transparent `session-cell-0…4`** at session-local x
  `0 / 197 / 394 / 591 / 788`, y 0, **196 × 64**, `scale`/`top`; inside each the `-label` and
  `-value` `leftright`/`top` (196 → **164.13 → 113.14**) and the `-unit` (cells 1–4) `left`/`top`
  at wrapper-local x `42 / 43 / 29 / 61` (14 texts reparented).

**Writes.** **72 changed constraint values on 71 pre-existing nodes** (6 direct on 5 nodes: 4
`leftright` + `bottom-bar` `leftright`/`bottom`, the frame's only vertical change; 3 topbar; 3
bottom-bar; 11 graph-outside-plot; 24 plot group = 9 grids + 9 data + 6 labels; 15 overview; 10
session texts label+value) **plus 12 new constraint-bearing boards** (plot `leftright`, 6 slots
`scale`, 5 cells `scale`) = **84 constraint values on 83 nodes**; plus 4 no-op `left` re-writes on
the units; **38 reparents** (18 into plot, 6 into slots, 14 into session cells); 0 pre-existing
boxes resized, frame `flex = null`, no master edit. One plugin note: the `plot` board's own
`leftright` write was dropped in its creation call (read back `left`) and stuck in the next call —
the same same-call drop as the documented shell-instance constraint; the six slot and five cell
`scale` writes stuck in their creation calls.

| block | 1440 × 900 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / ride-topbar` / `bottom-rule` | 1440 × 64 / 1440 × 1 | **1280** | **1024** |
| `name-block` / `name` box w | 1116 / 1116 | **956 / 956** | **700 / 700** |
| `name` ink (`Sweet Spot · 40 min`) | `84, 15.07` 202.71 × 32.06 (topbar-local) | unchanged | unchanged |
| `exit` (topbar-local) | `24, 10` 44 × 44 | unchanged | unchanged |
| `cmp / scale-stepper` (topbar-local) | `1226, 4` 190 × 56 | **1066**, 4 | **810**, 4 |
| `cmp / stat-*` + `interval-queue` | `32, 88 / 232 / 316 / 436` 360 wide | unchanged | unchanged |
| `graph` | `424, 88` 984 × 484 | `424, 88` **824** × 484 | `424, 88` **568** × 484 |
| `plot` (graph-local) | `64, 78` 832 × 379 | `64, 78` **672** × 379 | `64, 78` **416** × 379 |
| `grid-0…400` (plot-local) | `0, y` 832 × 1 | **672 × 1** | **416 × 1** |
| `block-fill-4` / `-5` / `-6` w | 457.6 / 249.6 / 124.8 | **369.6 / 201.6 / 100.8** | **228.8 / 124.8 / 62.4** |
| `block-line-4…5` / `cursor` w | 1 | **0.81** | **0.5** |
| `cursor` x (plot-local) | 831 | **671.19** | **415.5** |
| `plan-profile` | `0, 173.85` 832 × 60.01 | **672** × 60.01 | **416** × 60.01 |
| `trace-power` px / w / h | `0.5`, 831 × 81.03 | **`0.4`, 671.19 × 81.03** | **`0.25`, 415.5 × 81.03** |
| `trace-hr` px / w / h | `0`, 829.5 × 30.85 | **`0`, 669.98 × 30.85** | **`0`, 414.75 × 30.85** |
| `xlabel-slot-0` / `-5` frame x, w | `405` / `1237`, 166 × 14 | **`420.96` / `1092.96`, 134.08** | **`446.5` / `862.5`, 83** |
| `xlabel-0…5` ink x starts (frame) | 475.71 · 641.71 · 808.71 · 974.91 · 1141.31 · 1307.71 | 475.71 · 609.79 · 744.67 · 878.91 · 1013.31 · 1147.71 | 475.71 · 558.71 · 642.21 · 725.31 · 808.51 · 891.71 |
| `tick-0…400` / `axis-power-unit` | `424, y` 56 × 14 / `488, 146` 60 × 14 | unchanged | unchanged |
| `hrtick-60…200` / `axis-hr-unit` | frame x `1328` (graph-local 904), 72 × 14 | **1168** (744) | **912** (488) |
| `rail` / `rail-rule` (graph-local) | 984 / 984 | **824** | **568** |
| `window-switch` / `window-span` (graph-local) | `752` 216 × 32 / `64` 320 × 16 | **592** / `64` | **336** / `64` |
| `cmp / overview` | `424, 596` 984 × 64 | **824** × 64 | **568** × 64 |
| `block-0` / `block-2` / `block-6` | 196.8 / 59.04 / 78.72 | **164.8 / 49.44 / 65.92** | **113.6 / 34.08 / 45.44** |
| `ov-label-6` frame x / `position` local x, w | `1329.28` / `737`, 2 | **`1182.08` / `617.16`, 1.67** | **`946.56` / `425.42`, 1.15** |
| `session` | `424, 684` 984 × 104 | **824** × 104 | **568** × 104 |
| `session-cell-0…4` x (session-local), w | `0 / 197 / 394 / 591 / 788`, 196 | **`0 / 164.97 / 329.93 / 494.9 / 659.87`, 164.13** | **`0 / 113.72 / 227.43 / 341.15 / 454.86`, 113.14** |
| `cell-4-value` ink x / `cell-4-unit` ink x (frame) | 1212 / 1273 | **1083.87 / 1144.87** | **878.86 / 939.86** |
| `cell-4-unit` ink right x (frame) | 1294.07 | **1165.94** | **960.93** |
| unit ink gap after value (cells 1–4) | 3.27 / 4.27 / 3.18 / 2.89 | same | same |
| `bottom-bar` / `top-border` | `0, 812` 1440 × 88 / 1440 × 1 | **1280** × 88 / **1280 × 1** | **1024** × 88 / **1024 × 1** |
| `pause` / `next-block` (bottom-bar-local) | `32, 20` 168 × 48 / `400, 20` 144 × 48 | unchanged | unchanged |
| `device-chips` (drawn right inset 216), w | `920`, 304 × 32 | **`760`**, 304 | **`504`**, 304 |
| `cmp / segmented` (24 inset) | `1240, 24` 176 × 40 | **1080**, 24 | **824**, 24 |

At every width: graph / overview / session right edge = `frame − 32` (1408 / 1248 / 992); plot right
inset 88; hrtick and `axis-hr-unit` right inset 8 (plot right 1368 / 1208 / 952 → hrtick 1328 /
1168 / 912); `scale-stepper` and `segmented` right inset 24; `device-chips` right inset 216 with the
drawn 16 px gap to `segmented` (chips right 1224 / 1064 / 808); `pause` / `next-block` stay at
32 / 400. x-label inks stay one line (ink 24.58 × 14.24 at every width); gaps between adjacent inks
at 1024 are 58.42 / 58.92 / 58.52 / 58.62 / 58.62 (min **58.42** > chart law 48). Session labels
(max ink 64.39) and values (max ink 58.11) fit the 113.14-wide cell at 1024; `cell-4-unit` ink
21.07 ends at 960.93 inside the cell's 992 edge.

**Height proof** (`TMP-L03T-1100H`, 1440 × 1100): only the **18-node bottom-bar subtree** follows —
`bottom-bar` y 812 → **1012**, `top-border`, `pause` + `label`, the 6 device items, `next-block` +
`label`, `segmented` + `opt-erg` / `opt-sim` + their two `Text` all y +200; every other box keeps
its drawn y (topbar 0, stats 88 / 232 / 316 / 436, graph 88, overview 596, session 684, rail y 0).
Full-screen laptop bar sits flush at the frame bottom as drawn (the L03 record, bottom inset 0).

**Off-canvas clones — 3 created / 3 deleted** (`TMP-L03T-1280` at 6000, 20040, `TMP-L03T-1024` at
7600, 20040, `TMP-L03T-1100H` at 9200, 20040; created after the final writes, measured in a call
separate from creation and the write, then deleted):

| clone | nodes | box out frame vis / all | box out parent vis / all | ink out frame | ink out parent | ink pairs | wraps / ink changes |
|---|---|---|---|---|---|---|---|
| `TMP-L03T-1280` | 170 | 1 / 1 | 4 / 4 | 0 | 2 | 1 (20.33 px²) | 0 / 0 |
| `TMP-L03T-1024` | 170 | 1 / 1 | 5 / 5 | 0 | 2 | 1 (20.33 px²) | 0 / 0 |
| `TMP-L03T-1100H` | 170 | 1 / 1 | 4 / 4 | 0 | 2 | 1 (20.33 px²) | 0 / 0 |

- **Box out of frame 1 at every width incl 1440 is pre-existing**: `graph/rail/window-switch/b`
  (the `10 min` active pill) sits at window-switch-local **(−2972, 2)**, 100 × 28 — page x −1358
  at 1440, 100 px left of the graph's own page x. The `live-02-window` build recorded the pill as
  `1180, 14098` and wrote that page value into a nested child; it is invisible at every width
  (`graph.clipContent = true`), the `10 min` label still reads `#f2f5f9` as the active option, and
  it was **not moved here** (1440 boxes frozen). Open defect.
- **Box out of parent 4 (5 at 1024)**: pre-existing `interval-queue/cmp / current/main-row/
  name-block/current-sub` (18-high box at y 24 in the 40-high row, 2 px), the **transparent**
  `xlabel-slot-0` / `-5` centred on the plot edges (166 wide, overhang the plot by 83 px at 1440 →
  67.04 at 1280 → 41.5 at 1024; slot-5 right edge 1403 / 1227.04 / 945.5 stays inside `graph`
  1408 / 1248 / 992; `clipContent = false`), the same off-frame `window-switch/b` (2972 px), and at
  1024 `session-cell-4/cell-4-unit` (60-wide box at wrapper-local 61 in the 113.14-wide cell,
  **7.86 px**, box-only; ink ends inside, above) — the L09 / DSN-02 / DSN-14 / DSN-15 wrapper class.
- **Ink out of parent 2 at every width** = `cmp / scale-stepper/label` (ink 14.25 high in the
  12-high label box, overhangs the stepper top by 1 px) and `cmp / current/main-row/name-block/
  current-sub` (ink 15.54); both identical at 1440 and every clone, 0 new. **Ink out of frame 0**
  on all four.
- **The one ink pair at every width is pre-existing**: body × body `graph/hrtick-200 ×
  graph/axis-hr-unit` **20.33 px²** (the 1.24 px vertical overlap of the 14.24-high `bpm` and `200`
  inks in the 72-wide HR gutter; identical at 1440).
- **0 wraps, 0 ink-width/height changes at every width.**
- **Trace geometry scales horizontally only**: `plan-profile` 60.01 high and `trace-power` 81.03 /
  `trace-hr` 30.85 high unchanged; `block-fill-4…6` scale x / w only; `block-line-4…5` and `cursor`
  scale x / w 1 → 0.81 → 0.5.

**Iteration finding — the session uses the DSN-15 cell wrappers, not L03 Ride's all-`scale` texts.**
The first pass copied the L03 Ride recipe (`scale` on all 14 session texts). On the 1280 clone that
produced four **new** value × unit ink pairs — `cell-1…4`: 59.89 / 45.81 / 25.83 / 118.28 px² — and
at 1024: 213.21 / 171.81 / 152.82 / 354.57 px²: the value ink stays 38.73 / 58.11 wide while its
box x scales with the session width, so the unit box x (and its left-aligned ink) moves into the
value ink. Rebuilt as the DSN-15 recipe: five transparent `session-cell-*` wrappers holding
label + value `leftright` and the unit `left` at wrapper-local 42 / 43 / 29 / 61 — the drawn ink gap
stays 3.27 / 4.27 / 3.18 / 2.89 at every width and the ink pairs return to the single pre-existing
HR pair. (`L03 Ride` itself still carries the all-`scale` session from `t_23bbd31d` and would show
the same overlap at 1280 / 1024 — not touched by this card.)

**Findings (left open, not created here).**

- **`window-switch/b` (the `10 min` active pill) is off-canvas at (−2972, 2)** — written
  page-absolute during the `live-02-window` build, invisible at every width; see above.
- **`bottom-bar` sits flush at the frame bottom as drawn** (`0, 812`, 88 high → 900; no inset — the
  L03 laptop ride rule). The 1100H proof moves it to y 1012 and keeps the 88 height.
- **`cell-4-unit` box overhangs `session-cell-4` by 7.86 px at 1024** (box 60 wide at wrapper-local
  61 in the 113.14-wide wrapper; ink 21.07 wide ends at 960.93 inside the 992 edge) — box-only
  wrapper class shared with DSN-15.
- **`L03 Ride`'s session all-`scale` recipe overlaps value and unit ink at 1280 / 1024** — see the
  iteration finding; its own pass recorded no ink pair, but a throwaway 1280 clone of `L03 Ride`
  measured the same four pairs at the same areas (118.28 / 25.83 / 45.81 / 59.89 px²), then removed.
- **3 box-only / 2 ink-out parent + 1 ink pair are pre-existing**, listed above; identical on the
  1440 source and every clone.
- **`plot` z-order.** The 18 moved shapes were appended in their drawn order (fills 4–6, grids,
  block-lines 4–5, plan-profile, cursor, traces) into `plot` at graph index 0, so fills stay under
  grids and traces stay on top; `rail` (y 0…48) stays a `graph` child above the plot (y 78).
- **Masters untouched** — `cmp / ride-topbar`, `cmp / overview`, `cmp / segmented`, `cmp /
  scale-stepper`, `cmp / stat-*`, `cmp / current` read back pristine (their masters still carry
  `left`/`top`); all writes are per-copy overrides on this frame. No frame carries a flex layout;
  the 12 new boards are transparent (`fills = []`, `strokes = []`, `clipContent = false`).

**Drawn-size read-back.** Baseline snapshot of all 158 nodes incl frame before the first write
(stored in plugin `storage` under `t_22f87dac_base`), diffed by id in later calls after the writes
and again after clone cleanup: **0 geometry / 0 ink / 0 text / 0 visibility diffs, 0 missing**;
+12 transparent boards; 71 pre-existing nodes carry changed constraint values (72 values incl the
vertical `bottom-bar`); frame stays at `438, 20040`, **1440 × 900**, `flex = null`, 9 direct children
(histogram: `leftright/top` 4, `left/top` 4, `leftright/bottom` 1).

**Cleanup.** All 3 clones (`TMP-L03T-1280`, `TMP-L03T-1024`, `TMP-L03T-1100H`) removed; page back to
**170 roots**, **0 `TMP-`**, **19,088 shapes** (root walk incl the 12 new boards), **625
interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 170 nodes, 0
geometry / 0 ink / 0 text / 0 visibility diffs, frame 1440 × 900, `flex = null`, 9 direct children;
frame's 1 interaction (`pause` navigate-to) intact; no export files written to
`docs/penpot/exports`.

### `L06 Setup · Continue — laptop` — frame-level constraints, 1280 and 1024 measured — 2026-12-15

Card `t_f7b9a2b0`. File `V01.1`, page `Page 1`; root `L06 Setup · Continue — laptop` at `438, 71288`, **1440 × 900**, `frame.flex` **still `null`** (all 7 direct children constraint-driven). 64 nodes incl. frame (63 descendants; 25 text layers, 7 hidden), **2 component-instance roots** (`cmp / screen-header`, `cmp / nav-rail`; `btn-continue` is a hand-built board with one `label` child). Page **170 roots**, **625 interactions** (506 navigate-to / 85 open-overlay / 34 close-overlay), **0 dangling**; the frame's own subtree carries 6 (5 nav items + `btn-continue`, all navigate-to); no export; no master edited.

**Mechanism.** The frame stays layout-less; **15 constraint property writes on 15 nodes** (no reparent, no new board, no resize, no frame flex). The body is hand-built absolute on the `264 = 240 rail + 24` column (`step` at `264, 104`, the three rows at y 136 / 208 / 280, `btn-continue` on the y 820 baseline), so a frame flex column would stack and reflow the 7 drawn children — constraints leave every 1440 box untouched:

- **direct (7 nodes, 7 writes)** — `cmp / screen-header` `leftright`; `cmp / nav-rail` `topbottom`; `step`, `row-bluetooth`, `row-trainer`, `row-location` `leftright`; `btn-continue` `right` (inset **24**).
- **shell instances (2)** — `cmp / screen-header/bottom-rule` `leftright`; `cmp / nav-rail/nav-edge` `topbottom`. Both masters are flex-built, so their own layout absorbs the resize: header `title-block` / `title` / `subtitle` 1136 → **976 → 720**; rail `spacer` 468 → 768 at height 1200.
- **rows (6)** — each row's `name` `leftright` (left inset 32, right inset 168: box 952 → **792 → 536**), `status` `right` (box 140 stays, right inset **20**; ink right edge `frame − 44` = 1396 / **1236 / 980**), `dot` stays `left`.
- **`btn-continue` (0)** — its 200 × 40 box only shifts by `right` (1216 → **1056 → 800**); `label` keeps its drawn `0, 0.8` 200 × 40 box.

**Columns.** Rail 240 fixed; content `x 264 … frame − 24`: **1152 at 1440, 992 at 1280, 736 at 1024** (§2 medium 8 columns). `btn-continue` right edge `frame − 24` at every width; each row's `status` box keeps its drawn 20 px right inset.

| block | 1440 (drawn) | 1280 × 900 | 1024 × 900 |
|---|---|---|---|
| frame | 1440 × 900 | 1280 × 900 | 1024 × 900 |
| `cmp / screen-header` | `0, 0` 1440 × 64 | `0, 0` **1280** × 64 | `0, 0` **1024** × 64 |
| `bottom-rule` (header-local) | `0, 63` 1440 × 1 | `0, 63` **1280 × 1** | `0, 63` **1024 × 1** |
| `title-block` / `title` / `subtitle` box w | 1136 (at x 280) | **976** | **720** |
| `title` / `subtitle` ink w | 176.81 / 212.81 | unchanged | unchanged |
| `back` (hidden) + `chevron`, `menu-slot` (hidden) + 3 `dot` | `264, 10` / `1376, 12` | unchanged | unchanged |
| `cmp / nav-rail` | `0, 0` 240 × 900 | unchanged | unchanged |
| `nav-edge` (rail-local) | `239, 0` 1 × 900 | 1 × 900 | 1 × 900 |
| `step` | `264, 104` 1152 × 20 | `264, 104` **992** × 20 | `264, 104` **736** × 20 |
| `row-bluetooth` / `row-trainer` / `row-location` | `264, 136` / `264, 208` / `264, 280` 1152 × 64 | **992** × 64 | **736** × 64 |
| row `dot` | `16, 29` 6 × 6 | unchanged | unchanged |
| row `name` box | `32, 23` 952 × 18 | **792** × 18 | **536** × 18 |
| row `name` ink (max) | 89.55 | unchanged | unchanged |
| row `status` box | `992, 25` 140 × 16 | **832**, 25 | **576**, 25 |
| row `status` ink right edge (frame) | 1396 | **1236** | **980** |
| `btn-continue` | `1216, 820` 200 × 40 | **1056**, 820 | **800**, 820 |

**1440 read-back.** Baseline snapshot of all 64 nodes (frame + 63 descendants; box + `textBounds` ink) taken before the first write, diffed in later calls after the transform, after the clones were created and again after they were deleted: **0 geometry diffs, 0 ink diffs, 0 text diffs, 0 visibility diffs**; the 15 constraint changes are the only diffs on pre-existing nodes. Frame stays `1440 × 900` at `438, 71288`, `flex = null`, **7 direct children** (histogram: `leftright/top` 5, `left/topbottom` 1, `right/top` 1). No new node, no reparent, no master edited.

**Off-canvas clones — `1280 × 900`, `1024 × 900` and a height proof `1440 × 1200`, created after the write, measured in calls separate from creation and from the write, then deleted** (`TMP-L06C-1280` at `6000, 71288`, `TMP-L06C-1024` at `7600, 71288`, `TMP-L06C-1200H` at `9000, 71288`):

| measure | 1440 × 900 (source) | 1280 × 900 | 1024 × 900 | 1440 × 1200 |
|---|---|---|---|---|
| descendants measured | 63 | 63 | 63 | 63 |
| box outside frame (visible) | 0 | **0** | **0** | **0** |
| box outside parent (visible) | 1 | **1** | **1** | **1** |
| text ink outside frame | 0 | **0** | **0** | **0** |
| ink outside parent | 3 | **3** | **3** | **3** |
| ink pairs | 0 | **0** | **0** | **0** |
| `cmp / screen-header` / `title-block` w | 1440 / 1136 | **1280 / 976** | **1024 / 720** | 1440 / 1136 |
| `step` / rows w | 1152 | **992** | **736** | 1152 |
| row `name` / `status` w | 952 / 140 | **792 / 140** | **536 / 140** | 952 / 140 |
| `btn-continue` x | 1216 | **1056** | **800** | 1216 |
| `cmp / nav-rail` | 240 × 900 | 240 × 900 | 240 × 900 | **240 × 1200** |

- **The 1 box out-of-parent node is pre-existing and identical at 1440**: `btn-continue/label` sits at y 0.8 inside its 40-high button (the documented `verticalAlign = center` +0.8 compensation). **The 3 ink out-of-parent are pre-existing glyph overshoots in the rail**: `rail-device-1…3` (ink 14.25 high in 14-high boxes, 0.25 px). **0 ink out of frame** on all four.
- **0 wraps, 0 ink pairs.** Every text ink width and height reads identical on all three clones except three nav-rail icon glyphs whose ink rasterises differently on a clone (`nav-item-1` `▮` 18 × 30.58 → 15.08 × 26.86, `nav-item-3` `◷` 12.96 × 30.58 → 15.08 × 26.86, `nav-item-4` `◈` 19.96 × 30.58 → 16.88 × 26.86) — the same numbers on all three clone widths including 1440 × 1200, so it is clone glyph rasterisation, not a resize effect; the rail does not resize horizontally and the source frame reads 0 ink diffs.
- **Height proof:** at 1440 × 1200 the rail is `topbottom` and its flex column absorbs the height — **16 nodes** follow: `nav-rail` 240 × 1200, `nav-edge` 1 × 1200, `spacer` 468 → 768, `rail-foot` y 724 → 1024 and its 12 children y +300; the header stays 64 high and every content node keeps its drawn y (104 … 280, button 820) and width 1152.

**Findings (pre-existing, not created by this pass, not fixed here — 1440 boxes and copy are frozen):**

- **Hidden `menu-slot` cannot follow.** `cmp / screen-header/menu-slot` is `visible = false`; the header is a flex row and Penpot skips a hidden flex child, so the slot stays at `1376, 12` (its 3 `dot` at frame x 1394.5) at 1280 and 1024 — beyond the frame edge at 1024. It renders nothing (header and frame `clipContent = true`), visible overflow 0. Same class as `L06 Setup`'s and `L02`'s hidden `menu-slot`; would need the header's own layout to carry it if it were ever shown on this frame.
- **Row `name` box ends 8 px before `status`** at every width (824 vs 832 at 1280; 568 vs 576 at 1024) — box-only, the inks end far earlier (name ink ≤ 89.55, right-aligned status ink 40.51 / 32.13 / 50.23 wide).
- **Nav icon glyphs are taller than their boxes** (pre-existing, identical at 1440): `nav-item-1…4` icons ink 26.86–30.58 high in 24-high boxes, `nav-item-5` 21.09, plus the rail-device overshoot above. All inside the rail/frame; not a resize effect.
- **Shell masters untouched.** `cmp / screen-header/bottom-rule` still reads `left` and `cmp / nav-rail/nav-edge` still `top` on the masters and their other copies; the two writes are instance overrides on this frame only. Header and rail needed no internal change — their flex already absorbs the resize.
- **No bottom bar on this screen.** `btn-continue` sits on the drawn y 820 baseline and stays `top`-anchored (right inset 24); the only vertical constraint is the rail, so a taller frame moves only the rail subtree.

**Cleanup.** Clones `TMP-L06C-1280`, `TMP-L06C-1024`, `TMP-L06C-1200H` removed; page back to **170 roots**, **0 `TMP-`**, **19,088 shapes**, **625 interactions** (506 / 85 / 34), **0 dangling**; source re-read in a later call: 64 nodes incl. frame, 0 geometry / 0 ink / 0 text / 0 visibility diffs, frame 1440 × 900, `flex = null`, 7 direct children; the frame's 6 interactions (5 nav items + `btn-continue`, all navigate-to) intact; no export files written to `docs/penpot/exports`.

