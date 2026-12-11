# Penpot component inventory — `COMPONENTS` board

Status: current as of 2026-12-11 (page `Page 1`, whose root frame is `Root Frame`).
Source of truth: the `COMPONENTS` board and `penpot.library.local.components` in the
StatsBiker Penpot file.

## Board geometry and layout rules

| Property | Value |
| --- | --- |
| Board origin | `-2600, 0` |
| Board size | `2600 × 2932` (was `2600 × 2796` for the device rows, `2600 × 1400` before that) |
| Gutter | `32 px` horizontal and vertical |
| Masters | 44 (was 43 before `dialog`; 31 before the device rows) |
| Board children | 54 = 44 masters + 7 `caption / …` strips + `Text` + 2 strays (`Board` 100×100 at the board's right edge, `cluster-row-phone-tmp` at `-3300, 2500` outside the board) |

The board is laid out as five horizontal bands, in this order:

1. form controls
2. chips and status
3. navigation and bars
4. cards and dialogs
5. charts

Within a band, masters sit in columns. A column is as wide as the widest master in
that band plus one 32 px gutter, and masters stack down the column with 32 px
gutters. Columns are balanced with a contiguous partition that minimises the tallest
column, so no master is ever placed over another.

### Full-width rows for the 1440-wide masters

`screen-header` (1440 × 64) and `ride-topbar` (1440 × 64) each get their own
full-width row at the left edge (`x = -2600`), stacked 32 px apart.

Why: two 1440-wide masters plus a gutter need `2 × 1440 + 32 = 2912 px`, which is
wider than the 2600 px board. Putting them side by side is impossible without
scaling them down, and folding them into the group's column-width calculation would
force every navigation column to 1472 px. Full-width rows keep both masters at their
true laptop width, preserve a direct visual comparison between them, and leave the
remaining navigation columns at 422 px. The two rows are excluded from the band's
column-width computation for that reason.

`stepper-wide` (560 wide) now ends at `x = -1448`, comfortably inside the board's
right edge at `x = 0`; before the re-layout it stuck out 60 px past the edge.

## Grid

Coordinates are page-absolute (`shape.x` / `shape.y`), in px. `Instances` is the
number of shapes on the page carrying that component reference (the master itself
excluded, nested instances included), measured before the move; moving a master does
not change instance counts.

| # | Master | Group | x | y | w | h | Instances |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | `stepper` | form controls | -2600 | 0 | 190 | 96 | 30 |
| 2 | `stepper-row` | form controls | -2600 | 128 | 358 | 56 | 64 |
| 3 | `stepper-wide` | form controls | -2008 | 0 | 560 | 96 | 40 |
| 4 | `button-primary` | form controls | -2008 | 128 | 200 | 40 | 18 |
| 5 | `button-secondary` | form controls | -2008 | 200 | 200 | 40 | 21 |
| 6 | `segmented` | form controls | -1416 | 0 | 176 | 40 | 15 |
| 7 | `search-field` | form controls | -1416 | 72 | 464 | 40 | 0 |
| 8 | `pref-row` | form controls | -1416 | 144 | 464 | 56 | 20 |
| 9 | `list-tile` | form controls | -1416 | 232 | 358 | 72 | 84 |
| 10 | `zone-row` | form controls | -824 | 0 | 358 | 44 | 56 |
| 11 | `section-label` | form controls | -824 | 76 | 464 | 20 | 14 |
| 12 | `mode-switch` | form controls | -824 | 128 | 116 | 36 | 60 |
| 13 | `menu` | form controls | -824 | 196 | 40 | 40 | 0 |
| 14 | `chip-status` | chips and status | -2600 | 336 | 120 | 24 | 3 |
| 15 | `interval-chip` | chips and status | -2372 | 336 | 124 | 24 | 0 |
| 16 | `device-chip` | chips and status | -2144 | 336 | 96 | 20 | 9 |
| 17 | `zone-legend-item` | chips and status | -1916 | 336 | 140 | 20 | 0 |
| 18 | `stat-cell` | chips and status | -1688 | 336 | 196 | 72 | 0 |
| 19 | `screen-header` | navigation and bars | -2600 | 440 | 1440 | 64 | 120 |
| 20 | `ride-topbar` | navigation and bars | -2600 | 536 | 1440 | 64 | 40 |
| 21 | `nav-rail` | navigation and bars | -2600 | 632 | 240 | 900 | 320 |
| 22 | `screen-header-phone` | navigation and bars | -2178 | 632 | 358 | 48 | 63 |
| 23 | `bottom-bar-3` | navigation and bars | -1756 | 632 | 390 | 88 | 90 |
| 24 | `bottom-bar-2` | navigation and bars | -1334 | 632 | 390 | 88 | 63 |
| 25 | `tab-bar` | navigation and bars | -912 | 632 | 390 | 56 | 0 |
| 26 | `session-strip` | navigation and bars | -490 | 632 | 358 | 64 | 0 |
| 27 | `detail-panel` | cards and dialogs | -2600 | 1564 | 320 | 900 | 7 |
| 28 | `notice-dialog` | cards and dialogs | -2210 | 1564 | 358 | 228 | 68 |
| 29 | `empty-state` | cards and dialogs | -1820 | 1564 | 358 | 180 | 3 |
| 30 | `notice-row` | cards and dialogs | -1430 | 1564 | 358 | 44 | 10 |
| 31 | `dialog` | cards and dialogs | -1010 | 1564 | 406 | 274 | 4 |
| 32 | `chart-frame` | charts | -2600 | 2496 | 464 | 300 | 0 |

The seven `caption / …` strips and the `Text` element were deliberately left where
they were (see "Known, out of scope"); they are not part of the grid and are excluded
from the overlap count.

## Device rows — added 2026-12-11

| Master | Size | Position | Anatomy | Instances |
| --- | --- | --- | --- | ---: |
| `cmp / device-row` | 512 × 60 | -2600, 2828 | `rule` (full width, 1 px, `#2A3340`, at `0, 59`), `dot` 6 × 6 at `16, 12`, `name` 16/600 `#F2F5F9` at `32, 8`, `meta` 13/400 `#A7B1C0` at `32, 30`, `state` 12/600 right-aligned in `96 × 18` at `400, 14` | 4 |
| `cmp / device-row-tile` | 358 × 72 | -2000, 2828 | same anatomy; `name`/`meta` 214 wide, `state` at `246, 14`, `rule` at `0, 71` | 2 |

Both sit in the empty band below `chart-frame`; the board grew 2796 → 2932 to hold them.

The dot's centre is `y + 15` in both masters, which is the **cap-height centre** of
the name: `ink top + 0.55 × fontSize` (16 px → 16.2). The rule in `master-gaps.md`.
Both are true components in `penpot.library.local.components` (43 entries now).

Adoption is by text override, not by variant: the master ships 16/600 name and
13/400 meta, and each instance sets its own `characters`, `fontSize` and `fontWeight`
to the size its screen already used (15/600 tile header, 15/400 add-device row,
11/400 meta). The `rule` is hidden on every tile instance — DSN-01's tiles are card
gaps, not a ruled table — and shown only where a divider is wanted; all six DSN-01
instances hide it.

## `cmp / dialog` — added 2026-12-11

**Why it exists.** The four laptop export states (`DSN-11 · Export`, `· Exporting`, `· Exported`,
`· Export failed`) each carried a **cloned** `dialog` board, 406 × 274 at `517, 313`, because the
only dialog master in the file could not host a format control. Four copies, one of which
(`Exported`) had a different action pair from the other three, made any dialog change a four-place
edit. `cmp / dialog` replaces all four; the states are now instances.

**Grid.** `406 × 274` at `-1010, 1564` (cards-and-dialogs band, 32 px right of `notice-row`),
fill `#1F2630`, 1 px inner stroke `#2A3340`, radius 12, `clipContent` true. 4 instances.

**Anatomy.**

| Child | Box (parent-relative) | Notes |
| --- | --- | --- |
| `head` | `24, 18` · 358 × 24 | transparent board |
| `head / title` | `0, 0` · 320 × 24 | 18/600 `#F2F5F9`, left, centred vertically; override per instance |
| `head / close` | `338, 0` · 20 × 24 | `✕` 12/600 `#A7B1C0`, right-aligned |
| `body` | `24, 50` · 358 × 136 | transparent insertion slot — see the body-slot mechanism below |
| `body / slot-hint` | `0, 0` · 300 × 14 | 11/400 `#6B7686`, documents the slot; **hidden in every instance** |
| `rule` | `24, 186` · 358 × 1 | `#2A3340` |
| `actions` | `24, 202` · 358 × 48 | transparent board holding three mutually exclusive rows |
| `actions / row-split` | `0, 0` · 358 × 48 | `btn-1` secondary 171 × 48 at 0, `btn-2` primary 171 × 48 at 187 |
| `actions / row-split-rev` | `0, 0` · 358 × 48 | `btn-1` primary at 0, `btn-2` secondary at 187 (hidden in the master) |
| `actions / row-single` | `0, 0` · 358 × 48 | `btn-full` 358 × 48 secondary (hidden in the master) |

Each button is `bg` (rectangle, radius 8, `#5B8CFF` fill for primary / `#46536A` 1 px stroke for
secondary) plus a `label` text, 13/600, `#0B1020` on primary and `#F2F5F9` on secondary, centred.
They are plain shapes rather than `cmp / button-*` instances on purpose: a nested instance inside a
master is exactly what this library avoids, and `cmp / notice-dialog` states its actions the same way.

**Footer with up to two actions = three rows, not two slots.** Two of the four states lead with the
secondary action (`Cancel` + `Export FIT`, `Show in folder` + `Done`) and one leads with the primary
(`Retry` + `Cancel`); the progress state has one full-width action. A single fixed pair cannot
express the reversal without a variant, and an instance cannot restructure its children, so the
master ships three rows and each instance makes exactly one visible. Per-instance overrides are
therefore `visible` and `characters` only — never geometry.

**The body-slot mechanism (measured limit).** `instance.appendChild(...)` — into the instance itself
or into any board below it — throws `Value not valid: Cannot change the structure of a component
copy. Code: :appendChild`. A nested component therefore **cannot** be placed or overridden into the
body of an instance, so the `segmented-3` control cannot be moved in from the library. The master
still owns an *invitable slot*: `body` is a real, named, empty, transparent board of 358 × 136. Each
state's body content is built as a **sibling board** named `dialog-body`, 358 × 136, placed inside
the same frame at the slot's page box (dialog origin + `24, 50`), and holds the state's own controls —
all of them component instances or text, moved out of the old clone rather than redrawn.

| State | Body content (parent-relative to `dialog-body`) |
| --- | --- |
| `Export` | `contents` 0,0 · `fmt-label` 0,32 (`section-label`) · `fmt` 0,56 (`segmented-3`, 358 × 40) · `fmt-caption` 0,104 |
| `Exporting` | `contents` 0,0 · `progress-track` + `progress-fill` 0,56 · `progress-line` 0,74 · `progress-note` 0,98 |
| `Exported` | `contents` 0,0 · `notice-bg` + `notice` 0,44 (`notice-row`, success) · `file-name` 0,102 · `file-where` 0,122 |
| `Export failed` | `contents` 0,0 · `notice-bg` + `notice` 0,44 (`notice-row`, danger) · `fail-note` 0,102 |

Consequence to keep in mind: moving the dialog instance moves the chrome only — `dialog-body` has to
be moved with it (same frame, same offsets). If a later Penpot build allows children inside a
component copy, the body content moves into `body` and the sibling board disappears.

**Instance overrides.**

| Frame | title | visible row | labels | instances |
| --- | --- | --- | --- | ---: |
| `DSN-11 · Export — laptop` | `Export ride` | `row-split` | `Cancel` / `Export FIT` | 1 |
| `DSN-11 · Exporting — laptop` | `Exporting FIT` | `row-single` | `Cancel export` | 1 |
| `DSN-11 · Exported — laptop` | `Exported` | `row-split` | `Show in folder` / `Done` | 1 |
| `DSN-11 · Export failed — laptop` | `Export failed` | `row-split-rev` | `Retry` / `Cancel` | 1 |

**Why `cmp / notice-dialog` was not converted.** It is 358 × 228 and its flex column is exactly full:
`24 (head) + 66 (body) + 44 (actions) + 12 (caption) + 2 (track) + 4×12 (gaps) + 2×16 (padding) =
228`, with `clipContent` true — a 20 px label plus a 40 px segment would be clipped, not laid out.
Its body is a single 15/400 **text node** with no container to insert into; its actions are a fixed
pair of 159 × 44 boards with no order swap; it has no close control; and its caption/track are
notice semantics (`Clears itself in 8 s`). It stays the phone notice dialog, unchanged.

## `cmp / empty-state` — repaired 2026-12-11

**What was wrong.** The master shipped `title` = `No workouts yet` and `body` = `Recorded rides will
appear here.` — two different screens' copy in one master, so no single frame could be truthful — had
no action slot, and carried `disc-removed`, a 48 × 48 ellipse at `155, 36`, hidden since it was
superseded. The inventory had also claimed "no frame uses it"; in fact **three** frames instance it
(`DSN-01 · Pair — nothing found`, `DSN-06 · No rides match — phone`, `DSN-09 · No ride logged —
phone`) and override both text lines.

**What it is now.** Neutral, reusable, 358 × 180 at `-1820, 1564`:

| Child | Box | Notes |
| --- | --- | --- |
| `title` | `0, 100` · 358 × 20 | 15/600 `#F2F5F9`, centred — default `Nothing here yet` |
| `body` | `0, 124` · 358 × 16 | 13/400 `#A7B1C0`, centred — default `What you add appears here.` |
| `icon` | `167, 48` · 24 × 24 | circle + slash group, 1.5 px `#A7B1C0` |
| `action` | `0, 148` · 358 × 18 | **optional action slot**, hidden in the master; `action-label` 13/600 `#5B8CFF`, centred, default `Clear filter` |

`disc-removed` is **gone**, not hidden: `disc-removed.remove()` on the master deleted it (the call
reported success and the child was absent from `master.children` afterwards), and all three instances
lost it in the same save. The old note that a component descendant "cannot be deleted" holds only for
**instance** descendants — there `remove()` reports success and only sets `visible = false` (measured
on `cmp / notice-dialog`'s `notice-body` in the same session). On a master, deletion works.

**Instances (3).**

| Frame | title | body | action |
| --- | --- | --- | --- |
| `DSN-01 · Pair — nothing found` | `No devices found` | `Nothing answered on BLE in 12 s. ANT+ stays on the laptop.` | hidden (the bottom bar carries `Back` / `Scan again`) |
| `DSN-06 · No rides match — phone` | `No rides match` | `No ride in this range used that template.` | shown — `Clear filters` |
| `DSN-09 · No ride logged — phone` | `No ride logged yet` | `This device has not finished a ride.` | hidden (a 200 × 40 secondary sits below the block) |

The first use of the slot is `DSN-06`: the standalone `cmp / button-secondary` `Clear filters`
(200 × 40 at `95, 348`) was removed and the action now lives inside the block at `16, 292` as
`Clear filters` on the empty state's own 358-wide line, so the block carries its own exit.

**Verdict:** repaired, not deprecated. The verdict on `WKT-13` is in
`coverage-matrix.md` §12 — the repaired master still does not carry it.

## Deletions

Two masters were removed from the library and the board:

| Master | Was at | Size | Instances | Reason |
| --- | --- | --- | ---: | --- |
| `toast` | -1900, 508 | 480 × 64 | 0 | Superseded by `notice-row`; the style guide forbids toasts. |
| `dialog-card` | -1900, 596 | 480 × 216 | 0 | Superseded by `notice-dialog`. |

Both had zero instances, so no screen referenced them. Library components went from
33 to 31; `COMPONENTS` children went from 41 to 39. `notice-row`, `notice-dialog`,
`empty-state` and everything else were kept.

Kept on purpose despite low or zero current usage, because the five DSN features still
to build need them: `menu` (zero instances; `L12` hand-drew its three-dot menu and must
adopt the master later), `chart-frame`, `stat-cell`, `interval-chip`,
`zone-legend-item`, `search-field`, `session-strip`, `tab-bar`.

## The FTB control family

`stepper`, `stepper-row` and `stepper-wide` are not three components in competition:
they are three widths of one control, kept deliberately.

| Master | Size | Role |
| --- | --- | --- |
| `stepper` | 190 × 96 | Narrow, two-row form of the FTP/Max-HR stepper. |
| `stepper-row` | 358 × 56 | Phone-width row. |
| `stepper-wide` | 560 × 96 | Laptop-width layout. |

They share the same anatomy (label, minus button, value, plus button, bounds caption)
and differ only in width. Collapsing them into variants would be a separate piece of
work; until then all three stay next to each other in the form-controls band so the
relationship is visible.

## Known, out of scope

- **Unresolved library entries.** `Text` and the seven `caption / …` strips carry
  `component() === null`: they are plain shapes sitting inside the components board,
  not masters. The audit that scoped this work recorded them together with 4 024
  nested shapes in the library tree. Fixing or re-homing them is out of scope for the
  re-layout and they were not touched.
- **Caption positions.** Because the captions were left in place, some of them now sit
  on top of the new grid instead of under the master they describe. That is a
  consequence of the "do not touch" constraint, not an overlap between masters; a
  follow-up can re-anchor or delete them.
- **`empty-state`'s hidden `disc-removed`** is no longer an open item: it was deleted from the master
  on 2026-12-11 (see the `cmp / empty-state` section). `remove()` works on a master; on an instance
  descendant it only hides the shape.

## Verification (2026-12-09)

- 31 masters, 0 overlapping pairs among master rectangles (captions excluded),
  0 masters outside the board.
- Library still resolves 31 components; `toast` and `dialog-card` are absent from
  `penpot.library.local.components`.
- `COMPONENTS` has 39 children (31 + 7 captions + `Text`).
- Page root count is **56**, unchanged. The 33 masters live *inside* the `COMPONENTS`
  board, not at page root, so deleting two masters cannot change the root count from
  56 to 54 — 54 would require deleting two screens. The counts that do move are the
  library (33 → 31) and the board's children (41 → 39).
- Screens are untouched. Before/after exports, compared pixel by pixel:
  - `L07 Settings` (uses `stepper-wide`): 1440 × 900, pixel-identical (PNG bytes
    differ only because the encoder is not byte-deterministic).
  - `09 Settings` (uses `stepper-row`): 390 × 844, pixel-identical (same caveat).
  - `11 Notice dialog`: 390 × 844, byte-identical (sha256
    `88bd1552…03197d` before and after).
  - `DSN-03 · Notice dialog — phone`: 390 × 844, byte-identical (sha256
    `8ce14992…c8f791` before and after).

## Verification (2026-12-11)

- Library: **44** components; `dialog` resolves as `cmp / dialog` (path `cmp`). Page root stays at
  **88** boards; `COMPONENTS` has 54 children.
- `DSN-11` laptop states: each carries exactly **1** `cmp / dialog` instance and **0** leftover
  `dialog` boards; the instance sits at `517, 313`, 406 × 274, and its `dialog-body` sibling at
  `541, 363`, 358 × 136 (Export: 4 children, Exporting: 5, Exported: 5, Failed: 4).
- **Pixel parity, before vs after**, full-frame 1440 × 900 PNG exports of all four frames:
  `ImageChops.difference(...).getbbox() == None` for each — **0 differing pixels**, which includes
  the 406 × 274 dialog crop. The first attempt differed in 509 pixels along the dialog's top edge and
  the two button edges; the cause was `clipContent`, not geometry — the old clone clipped the 1 px
  board stroke and the button strokes' outer half, so the master and its button boards had to be
  `clipContent = true` as well. After that the four screens are byte-identical crops, and the moved
  body shapes are the original objects (texts, `section-label`, `segmented-3`, `notice-row`), not
  re-creations.
- `cmp / empty-state`: 3 instances, none carries `disc-removed` any more, all three keep their own
  `title`/`body` overrides, and `DSN-06` shows the `action` slot. `DSN-06`'s standalone
  `Clear filters` button is gone; the frame is 1 child shorter than before.
- Observations left untouched: `segmented-3` is the only library component without the `cmp` path;
  the board still holds two strays (`Board` 100 × 100, `cluster-row-phone-tmp` at `-3300, 2500`,
  outside the board).
