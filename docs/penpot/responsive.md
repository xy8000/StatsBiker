# Responsive layout — the rule for this file

Status: 2026-12-12. Written **before** any frame was drawn, then proved on one master
(`cmp / chart-panel`) and on one state frame (`DSN-03 · Notice expanded — laptop`).
Page `Page 1`, 115 root boards (114 before this run), 58 library entries.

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
| `pref-row-wide` 1152 × 56 | **width** (fills its column), the value cell (right-anchored to the row end) | height 56, label at x 24, control width | One line by definition. Below ~420 the label/control pair collides → wrap to label over control (R3.1), never shrink the 56 row. Mechanised by constraints (§8): `row` + `divider` left+right, `value` left+right, `chevron` right. |
| `device-table-row-wide` 1152 × 56 | the `connection` column absorbs the width; `signal` and `priority` stay right-anchored | category 260, device 300, priority 72, height 56, bar geometry | Five columns need 1152. Below 900 the signal column drops and the row stacks category / device (R3.1). Mechanised by constraints (§8): `connection` is the only growing cell, because it is the last left-anchored cell before the signal cluster. |
| `chart-panel` 736 × 460 (new) | **plot width** = panel − 46 (34 left ticks + 12 right pad) | plot height 303 (compact 151), the six-tick ladder, insets 24/34, radius 12 | The y scale is fixed by the watts axis, so height never follows width. Only x stretches — which is why one variant per breakpoint is enough. |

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

## 6. `DSN-03 · Notice expanded — laptop` — the card's home

New frame at `2976, 32072` (the DSN-03 band, right of `DSN-03 · Rail — three notices`),
1440 × 900, cloned from `L09 Notice rail` so the backdrop is the real ride furniture:
`cmp / ride-topbar` (13 instances on the page before the clone; this frame is the 14th),
`stat-power` 360 × 128, `stat-target` 360 × 68, `stat-trio` 360 × 96, `interval-queue` 360 × 376,
`graph` 984 × 484 at `424, 88` with its 56 px `rail` band, `overview` 984 × 64,
`session` 984 × 104, `bottom-bar` 1440 × 88. 9 children, 2 hidden slots
(`action-pair`, `caption` of the card's master definition, unchanged).

The `cmp / notice-card` instance (`Tone = warning`) sits **at graph-local `12, 64` — page
`3412, 32224`** — i.e. hanging from the band's left text inset, 8 px under the 56 px band, not
over it: §9.6 rule 1 forbids reclaiming the band's height. Box **288 × 236**, covering the
plot's upper-left quadrant (plot starts at y 78). Its `action-pair` slot is switched on for this
state (the NTC-04 fixed pair, Pause / Sim); `caption` stays hidden. Its copy is the band's copy
(`ERG target not taken` / `The trainer took 203 W but power did not follow for 28 s.`) — no new
text was written.

Exported: `docs/penpot/exports/dsn-03-notice-expanded-laptop.png`.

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
| 7 | `notice-row` | 358 | 21 | > 600 — the rail band is 984 |
| 8 | `bottom-bar-2` | 390 | 18 | ≠ 390 — pinned to the canvas |
| 9 | `log-row-wide` — **migrated, §8** | 1152 | 13 | < 1200 |
| 10 | `ride-topbar` | 1440 | 13 | < 1440 |
| 11 | `cap-row-wide` — **migrated, §8** | 560 | 12 | < 592 |
| 12 | `device-table-row-wide` — **migrated, §8** | 1152 | 12 | < 1200 |
| 13 | `pref-row` | 464 | 10 | < 512 |
| 14 | `device-table-row` | 808 | 9 | < 856 |
| 15 | `bottom-bar-3` | 390 | 9 | ≠ 390 |
| 16 | `toggle-row` — **migrated, §8** | 1152 | 7 | < 1200 |
| 17 | `statement-block` — **migrated, §8** | 1152 | 6 | < 1200 |
| 18 | `dialog` | 406 | 6 | > 600 — a dialog must not exceed its column |
| 19 | `permission-row` — **migrated, §8** | 1152 | 5 | < 1200 |
| 20 | `stepper-wide` | 560 | 4 | < 592 |
| 21 | `queue-row` — **migrated, §8** | 1152 | 4 | < 1200 |
| 22 | `detail-panel` | 320 × 900 | 2 | height > 900 |
| 23 | `chart-frame` | 464 × 300 | 0 | superseded by `chart-panel`; do not instance |
| 24 | `search-field` | 464 | 0 | < 512 |
| 25 | `stat-cell` | 196 | 0 | fixed cell in a fluid trio |
| 26 | `tab-bar` | 390 | 0 | ≠ 390 |
| 27 | `session-strip` | 358 | 0 | > 600 |
| 28 | `mode-switch` | 116 | 0 | superseded by `segmented` |

Not on the list, deliberately: buttons (200 × 40), chips (`chip-status` 120, `device-chip` 96),
steppers (`stepper` 190, `stepper-row` 358), `segmented` (176 / 358), `switch` (44), `menu` (40),
`link-score`, `zone-legend-item` — these are controls whose size is intrinsic, not layout.

**The 110 other boards are not migrated in this run.** This list is the operator's to order.
Done since: the ten row masters marked **migrated, §8** (187 → 188 instances, `cluster-row-wide`
first by count). Suggested next, by damage × count: `ride-topbar` (13, the same header anatomy as
`screen-header` and the next one to convert with the same constraints), `notice-row` (21, 358 in a
984 rail band), and `bottom-bar-2`/`bottom-bar-3` (27 together, both pinned to 390).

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
| `screen-header-phone` 358 × 48 | constraints: `back` **left**, `title`/`subtitle` **left + right**, `action-slot` **right** | `title` 246 → 448 at 560, always 8 px before the slot (right offset 52 = 8 + 44) | `back` 44 at 0, 0; `action-slot` 44 at right inset 0; 48 height; title 44-high row | Nothing missing: the phone header is the one of the three that is a pure three-zone row, and `left + right` on the title is exactly the rule. |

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

| Master | Box | Inst. | Constraints (`left` unless stated) | Grows | `right`-anchored |
| --- | --- | ---: | --- | --- | --- |
| `cluster-row-wide` | 1152 × 56 | 76 | `rule`, `dot`, `name`, `role`, `owns` left; `controls` **left+right**; `fence`, `state` right | `controls` 216 → 984 @ 1920 | `fence` (140 from right), `state` (4) |
| `pref-row-wide` | 1152 × 56 | 32 | `row` left+right + `divider` left+right; inside `row`: `label`, `meta` left; `value` **left+right**; `chevron` right | `value` 852 → 1620 @ 1920 (text right-aligned, ends flush) | `chevron` (0) |
| `section-label` | 464 × 20 | 21 | `label` **left+right** — no width of its own | the only child: box = instance width | — |
| `log-row-wide` | 1152 × 44 | 13 | `rule`, `time` (96), `source` (120), `code` (88) left; `msg` **left+right** | `msg` 848 → 1616 @ 1920 | — |
| `cap-row-wide` | 560 × 56 | 12 | `rule`, `dot`, `label` (340) left; `state` **left+right**; `chevron` right | `state` 184 → 1544 @ 1920 | `chevron` (0) |
| `device-table-row-wide` | 1152 × 56 | 12 | `category` (260), `device` (300) left; `connection` **left+right**; `signal-label`, `signal`, `signal-word`, `priority` right; `conn-dot` left; `div` left+right | `connection` 300 → 1068 @ 1920 | `signal` (276), `signal-label` (96), `priority` (0) |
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
- **`pref-row-wide`** — `value`'s right inset is a drawn 0, so a visible `chevron` (24 wide, hidden
  in the master) overlaps the value's last 24 px at every width, exactly as it does today at 1152.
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

**Regression at the drawn width: 0 differing pixels.** Before/after exports of
`DSN-10 · Cluster — laptop`, `L07 Settings`, `L08 Devices`, `L05 Free ride` and
`DSN-09 · Diagnostics — laptop` — `ImageChops.difference` bbox `None` on all five, 1440 × 900, and
re-checked after the 30 test instances were deleted. Exports:
`docs/penpot/exports/resp-row-cluster-1152.png`, `resp-row-cluster-1920.png`,
`resp-row-pref-1920.png`, `resp-row-section-1920.png`.
