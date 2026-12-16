# Penpot component inventory — `COMPONENTS` board

Status: current as of 2026-12-12 (page `Page 1`, whose root frame is `Root Frame`).
Source of truth: the `COMPONENTS` board and `penpot.library.local.components` in the
StatsBiker Penpot file.

## Board geometry and layout rules

| Property | Value |
| --- | --- |
| Board origin | `-2600, 0` |
| Board size | `2600 × 4600` (grew from `2600 × 4100` for the `chart-panel` container at `-2600, 4040`, a sixth band below the device table) |
| Gutter | `32 px` horizontal and vertical |
| Masters | 62 master layers, **62 library components** (one per layer, re-counted 2026-12-13; was 51 / 52 before the `dialog` rebuild and `focus-ring`) |
| Board children | 70 = 62 master layers + 7 `caption / …` strips + `Text`, re-counted 2026-12-13 (the `cluster-row-phone-tmp` stray sits at `-3300, 2500`, outside the board) |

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

**Both rows stretch — 1440 is the canvas, not the master's design width.** `screen-header`
is `width: 100 %` of its frame at every breakpoint; only its `title`/`subtitle` mask is
flexible (1036 at 1440, i.e. from `back` at 324 to 16 px before `menu-slot` at 1376; 796 at
1200, 1516 at 1920). `nav-rail` keeps its 240 px width but its **height** fills the frame —
drawn 900, it currently stops mid-window at 1080 and overflows a 760-high window. Below 1440 the rail becomes a 64 px bar-only rail and
below 1200 it is replaced by the top bar. The rule and the numbers: `responsive.md` §3–§4 and §8,
`NFR-63`.

## Grid

Coordinates are page-absolute (`shape.x` / `shape.y`), in px. `Instances` is the
number of **instance roots** on the page (the master itself excluded; a copy nested
inside another copy is not counted again), re-counted on 2026-12-12 after the four
deletions below. Thirty-six masters: the four dead ones — `mode-switch`,
`chart-frame`, `search-field`, `stat-cell` — are gone from the board and the library, and the
`dialog` family adds three (34–36 above) at the 2026-12-13 rebuild.

| # | Master | Group | x | y | w | h | Instances |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | `stepper` | form controls | -2600 | 0 | 190 | 96 | 3 |
| 2 | `stepper-row` | form controls | -2600 | 128 | 358 | 56 | 64 |
| 3 | `stepper-wide` | form controls | -2008 | 0 | 560 | 96 | 4 |
| 4 | `button-primary` | form controls | -2008 | 128 | 200 | 40 | 15 |
| 5 | `button-secondary` | form controls | -2008 | 200 | 200 | 40 | 22 |
| 6 | `segmented` — variant container, property `Mode` | form controls | -1416 | 1430 | 376 | 100 | 19 |
| 7 | `pref-row` | form controls | -1416 | 144 | 464 | 56 | 10 |
| 8 | `list-tile` | form controls | -1416 | 232 | 358 | 72 | 18 |
| 9 | `zone-row` | form controls | -824 | 0 | 358 | 44 | 7 |
| 10 | `section-label` | form controls | -824 | 76 | 464 | 20 | 21 |
| 11 | `menu` | form controls | -824 | 196 | 40 | 40 | 4 |
| 12 | `chip-status` | chips and status | -2600 | 336 | 120 | 24 | 16 |
| 13 | `interval-chip` | chips and status | -2372 | 336 | 124 | 40 | 10 |
| 14 | `device-chip` | chips and status | -2144 | 336 | 96 | 20 | 15 |
| 15 | `zone-legend-item` | chips and status | -1916 | 336 | 140 | 20 | 4 |
| 16 | `screen-header` | navigation and bars | -2600 | 440 | 1440 | 64 | 41 |
| 17 | `ride-topbar` | navigation and bars | -2600 | 536 | 1440 | 64 | 14 |
| 18 | `nav-rail` | navigation and bars | -2600 | 632 | 240 | 900 | 39 |
| 19 | `screen-header-phone` | navigation and bars | -2178 | 632 | 358 | 48 | 34 |
| 20 | `bottom-bar-3` | navigation and bars | -1756 | 632 | 390 | 88 | 9 |
| 21 | `bottom-bar-2` | navigation and bars | -1334 | 632 | 390 | 88 | 18 |
| 22 | `tab-bar` | navigation and bars | -912 | 632 | 390 | 56 | 0 |
| 23 | `session-strip` | navigation and bars | -490 | 632 | 358 | 64 | 0 |
| 24 | `detail-panel` | cards and dialogs | -2600 | 1564 | 320 | 900 | 2 |
| 25 | `notice-dialog` | cards and dialogs | -2210 | 1564 | 358 | 228 | 6 |
| 26 | `empty-state` | cards and dialogs | -1820 | 1564 | 358 | 180 | 3 |
| 27 | `notice-row` | cards and dialogs | -1430 | 1564 | 358 | 44 | 13 |
| 28 | `dialog` | cards and dialogs | 3996 | 1990 | 406 | 190 | 1 |
| 29 | `pref-row-wide` | form controls | -1416 | 1288 | 1152 | 56 | 32 |
| 30 | `device-table-row` | form controls | -1416 | 1368 | 808 | 56 | 9 |
| 31 | `notice-badge` — variant container, property `Tone` | cards and dialogs | -2600 | 3260 | 332 | 104 | 10 |
| 32 | `notice-card` — variant container, property `Tone` | cards and dialogs | -2600 | 3420 | 1308 | 296 | 1 |
| 33 | `device-table-row-wide` — variant container, property `Density` | form controls | -2600 | 3760 | 1212 | 212 | 11 |
| 34 | `dialog — warning` | cards and dialogs | 3996 | 2232 | 406 | 190 | 1 |
| 35 | `dialog — danger` | cards and dialogs | 3996 | 2474 | 406 | 190 | 3 |
| 36 | `dialog — form` | cards and dialogs | 3996 | 1656 | 406 | 274 | 11 |
| 37 | `focus-ring` | overlays | 2294 | 3308 | 206 | 46 | 5 |

Row 37 is the focus state — the single master for keyboard focus, an overlay instance on
`L01` / `L02` / `L07` / `L10` / `L12`. Rule, placement arithmetic and the per-screen tab order:
`focus.md`.

The seven remaining `caption / …` strips and the `Text` element were deliberately left where
they were (see "Known, out of scope"); they are not part of the grid and are excluded
from the overlap count.

## Device rows — added 2026-12-11

| Master | Size | Position | Anatomy | Instances |
| --- | --- | --- | --- | ---: |
| `cmp / device-row` | 512 × 60 | -2600, 2828 | `rule` (full width, 1 px, `#2A3340`, at `0, 59`), `dot` 6 × 6 at `16, 12`, `name` 16/600 `#F2F5F9` at `32, 8`, `meta` 13/400 `#A7B1C0` at `32, 30`, `state` 12/600 right-aligned in `96 × 18` at `400, 14` | 4 |
| `cmp / device-row-tile` | 358 × 72 | -2000, 2828 | same anatomy; `name`/`meta` 214 wide, `state` at `246, 14`, `rule` at `0, 71` | 2 |

Both sit in the empty band below the charts (the `chart-frame` slot is empty since that master was deleted on 2026-12-12); the board grew 2796 → 2932 to hold them.

The dot's centre is `y + 15` in both masters, which is the **cap-height centre** of
the name: `ink top + 0.55 × fontSize` (16 px → 16.2). The rule in `master-gaps.md`.
Both are true components in `penpot.library.local.components` (43 entries now).

Adoption is by text override, not by variant: the master ships 16/600 name and
13/400 meta, and each instance sets its own `characters`, `fontSize` and `fontWeight`
to the size its screen already used (15/600 tile header, 15/400 add-device row,
11/400 meta). The `rule` is hidden on every tile instance — DSN-01's tiles are card
gaps, not a ruled table — and shown only where a divider is wanted; all six DSN-01
instances hide it.

## `cmp / dialog` — rebuilt 2026-12-13

Three masters, one anatomy. `cmp / dialog` (accent), `cmp / dialog — warning` (`#F5A524`),
`cmp / dialog — danger` (`#FF6B6B`) are separate master boards because this build's component proxy
has no `addVariantProperty`; they differ in exactly two fills, the 1 px `rule` and the `btn-2`
`bg`. 406 × 190, fill `#1F2630`, 1 px inner stroke `#2A3340`, radius 12, `clipContent` true, 13
shapes per instance.

| Child | Box (parent-relative) | Notes |
| --- | --- | --- |
| `head` | `24, 18` · 358 × 24 | transparent board |
| `head / title` | `0, 0` · 320 × 24 | 18/600 `#F2F5F9`, left, centred vertically; override per instance |
| `body` | `24, 50` · 358 × 40 | transparent board, no slot hint |
| `body / line` | `0, 0` · 358 × 40 | 15/400 `#A7B1C0`, one line of consequence; override per instance |
| `rule` | `24, 96` · 358 × 1 | `#2A3340` (base) / `#F5A524` / `#FF6B6B` |
| `actions` | `24, 112` · 358 × 48 | transparent board holding **one** row |
| `actions / row-split` | `0, 0` · 358 × 48 | `btn-1` secondary 171 × 48 at 0, `btn-2` primary 171 × 48 at 187 |

Each button is `bg` (rectangle, radius 8, tone fill for primary / `#46536A` 1 px stroke for
secondary) plus a `label` 13/600, `#0B1020` on primary and `#F2F5F9` on secondary, centred, box
`y = 0.8` (the usual `va = center` correction). Plain shapes, not `cmp / button-*` instances — a
nested instance inside a master is what this library avoids.

**No `close` in the head.** The old master carried `✕` beside `Cancel`, two exits with one meaning;
it is gone, so `Cancel` is the only exit and every dialog's `btn-1` is `close-overlay`.

**Adoption.** Four frames: `dialog / Merge ride — laptop` (base), `dialog / Restore — laptop`
(warning), `dialog / Forget device — laptop` and `DSN-08 · Delete old rides — laptop` (danger). All
at 406 × 190 `517, 355`, box-identical, `dx 0 · dy 0`; each instance carries `title`, `line`,
two labels and two interactions. The seven phone dialogs are `cmp / notice-dialog` (358 × 164) and
are unchanged — see `dialogs.md`.

### `cmp / dialog — form` — the pre-rebuild anatomy, kept

The 406 × 274 master with three action rows and the `fmt` slot was **renamed, not deleted**. Eleven
instances still need it and would have reflowed against a 190-high master: `DSN-11 · Export`,
`· Exporting`, `· Exported`, `· Export failed` (a format control visible inside `body`, plus
`row-single` and `row-split-rev` in use), `DSN-06 · Duplicate ride`, and the six `DSN-14`
`Paused`/`Resuming` cards at 358 × 274. Its anatomy is the block below, unchanged since 2026-12-11:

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
| `DSN-01 · Pair — nothing found` | `No devices found` | **hidden** since 2026-12-13 — the line was `Nothing answered on BLE in 12 s. ANT+ stays on the laptop.`, deleted by the operator: nothing on an empty state explains the transport | hidden (the bottom bar carries `Back` / `Scan again`) |
| `DSN-06 · No rides match — phone` | `No rides match` | `No ride in this range used that template.` | shown — `Clear filters` |
| `DSN-09 · No ride logged — phone` | `No ride logged yet` | `This device has not finished a ride.` | hidden (a 200 × 40 secondary sits below the block) |

The first use of the slot is `DSN-06`: the standalone `cmp / button-secondary` `Clear filters`
(200 × 40 at `95, 348`) was removed and the action now lives inside the block at `16, 292` as
`Clear filters` on the empty state's own 358-wide line, so the block carries its own exit.

**Names (2026-12-12).** All three are component instances, but only two were named after the
master: `DSN-01 · Pair — nothing found` carried its instance as plain `empty-state` (same board
`f998ce36…`, 358 × 180 at page `16, 35 328` — local `16, 104` in its frame, identical child set).
It was renamed to `cmp / empty-state` with no geometry change; the frame re-exports at
390 × 844, 34,694 bytes. Consequence for audits: matching instances **by name** finds two of
three, and `shape.isComponentInstance` / `shape.component` are methods, not properties — call
`shape.isComponentInstance()` and compare `shape.component().id` with the library component id.

**Body line and leftover bullets (2026-12-13).** The master had lost its `body` child — it carried
`title`, `icon`, `action` only — so all three instances showed a title with no second line.
`DSN-01 · Pair — nothing found` also carried a `checklist` board at local `16, 300`: the caption
`BEFORE YOU SCAN AGAIN` plus `step-dot-0/1/2`, three 6 × 6 ellipses `#F5A524` at `y` 34 / 82 / 130
with **no rows**. Those are the bullets of the three "reader" hints listed in
`audit-2026-12-12-hints.md` — the sentences were deleted, the bullets were left behind, and on
canvas the frame read as "three yellow dots, no description".

Fix: `body` re-added to the master (`0, 124` · 358 × 16, 13/400 `#A7B1C0`, centred, default
`What you add appears here.`) and it reached all three instances in one save; the three overrides
are `Nothing answered on BLE in 12 s. ANT+ stays on the laptop.` (DSN-01 — hidden again on
2026-12-13, see the table above), `No ride in this range used that template.` (DSN-06),
`This device has not finished a ride.` (DSN-09). On `DSN-01` the whole `checklist` board is gone and
`note` moved `496 → 300` into the cleared band.

Numbers on `DSN-01`: 5 children (`header`, `label-scan`, `note`, `bottom-bar`, `cmp / empty-state`),
**0** `#F5A524` fills, **0** sibling overlaps, body ink 318 px wide on one line (no wrap), title and
line both centred inside the 358 block. `action` stays hidden by the recorded decision: the bar's
`slot-primary` "Scan again" is the one action and navigates to `DSN-01 · Pair — scanning`
(destination id resolves). `DSN-06` keeps two pre-existing sibling overlaps (`menu` over the header
slot, `clear` over `month`) — untouched, **0 new**.

**2026-12-13 — the body is hidden, `note` moved to the bottom.** With `body.hidden = true` the block
reads icon + `No devices found` only; the frame's `note` (`A found device disappears after 60 s unless
its role is set.`) moved `16, 36 688 → 16, 44 096`, the lowest content line, 48 px above the action
bar. A fixed 844 frame has no space beneath `Scan again`, so "below the scan action" is realised as
the line immediately above the bar; `docs/penpot/dsn-01-pair-copy.md` records the wording.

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
adopt the master later), `interval-chip`, `zone-legend-item`, `session-strip`, `tab-bar`.
`chart-frame`, `stat-cell`, `search-field` and `mode-switch` were deleted on 2026-12-12.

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

### `stepper` is a variant container (2026-12-12)

`cmp / stepper` carries the bound state as a variant, not as a second master:
`State = default | at bound`, two variants at 190 × 96 in one container of
450 × 156 at `-2348, 688` (30 px padding, inside `COMPONENTS`).

| | `default` | `at bound` |
|---|---|---|
| `+` glyph `#F2F5F9` | `fillOpacity 1`, `opacity` unset | `fillOpacity 0.35`, `opacity 0.35` |
| `+` cell (44 × 44, r 8) | no fill | no fill — the dimmed glyph is the whole state |
| click target | one `+` | **none** — the cell is not an interaction |
| `−`, value slot, bounds | unchanged | unchanged |

The state is the same one the two detail frames draw on their hand-built repeat
control: `DSN-04 · Detail — laptop` `rep-inc` / `rep-inc-label` (40 × 36 at
`1348, 23440`) and `DSN-04 · Detail — phone` `inc` / `inc-label` (44 × 36 at
`728, 20866`), track `#212936` and glyph `#F2F5F9` at `fillOpacity 0.35`,
`rep-dec` / `dec` untouched at `1.0`. Nothing else moved: **52** library
components (the pair counts once), **60** `COMPONENTS` children, **3** `stepper`
instances on `State = default`, page root **127**, 0 new master overlaps (the
four `nav-rail` pairs and the one master outside the board — `cluster-row-phone-tmp`
— are unchanged).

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
  the board still held two strays (`Board` 100 × 100, `cluster-row-phone-tmp` at `-3300, 2500`,
  outside the board). **Update 2026-12-12:** the `Board` stray is deleted; `segmented-3` is still
  the only component without the `cmp` path (see the section below).

## 2026-12-12 — `segmented`, `menu`, and the phone pass

**The 2026-12-12 master edits had to be re-applied.** The earlier run reported `segmented`,
`segmented-3` and `menu` as fixed, but every option child read `8/8/8/8` and the three dots still
sat vertically at `(18,12)(18,19)(18,26)` — the save did not survive the plugin drop. Both masters
were re-written and read back in the same call.

### `segmented` (176 × 40) and `segmented-3` (358 × 40) — square shared edge

The track keeps `radius 8`; the segments carry the rounding on their **outer** edges only, so two
neighbours meet on a straight seam instead of two pills touching:

| Master | Option | Radii TL / TR / BR / BL |
| --- | --- | --- |
| `segmented` | `opt-erg` | 8 / 0 / 0 / 8 |
| `segmented` | `opt-sim` | 0 / 8 / 8 / 0 |
| `segmented-3` | `opt-1` | 8 / 0 / 0 / 8 |
| `segmented-3` | `opt-2` | 0 / 0 / 0 / 0 |
| `segmented-3` | `opt-3` | 0 / 8 / 8 / 0 |

**Propagation (measured after the master edit).** Nine instances read back the new values with no
local override, so the fix is one master edit, not nine:

| Frame | Instance | Options |
| --- | --- | --- |
| `03 Pre-ride check` | 358 × 44 at `16, 665` | `8/0/0/8` · `0/8/8/0` |
| `L02 Ready to ride` (read-only) | 640 × 44 at `264, 424` | `8/0/0/8` · `0/8/8/0` |
| `13 History` | 176 × 40 inside `filters` | `8/0/0/8` · `0/8/8/0` |
| `DSN-06 · Ride actions — phone` | 176 × 40 inside `filters` | `8/0/0/8` · `0/8/8/0` |
| `DSN-06 · No rides match — phone` | 176 × 40 inside `filters` | `8/0/0/8` · `0/8/8/0` |
| `DSN-06 · Rides filtered — phone` | 176 × 40 inside `filters` | `8/0/0/8` · `0/8/8/0` |
| `DSN-04 · Pre-start — plan agrees` | 160 × 40 at `16, 616` | `8/0/0/8` · `0/8/8/0` |
| `DSN-09 · Connection log — phone` | 358 × 40 at `16, 120` | `8/0/0/8` · `0/0/0/0` · `0/8/8/0` |
| `DSN-09 · Connection log — laptop` | 358 × 40 at `264, 104` | `8/0/0/8` · `0/0/0/0` · `0/8/8/0` |

### `menu` (44 × 44) — dots horizontal

`dot-1/2/3` sit at `(13.5, 20.5) (20.5, 20.5) (27.5, 20.5)`, 3 × 3, `radius 1.5`, `#A7B1C0` —
centred on the 44 px box, so the glyph reads as `⋯` whichever corner the menu is anchored to.
The master was 40 × 40 with the dots at `11.5 / 18.5 / 25.5`; it is **44 × 44** since 2026-12-12 so
the ⋯ carries the same hit area as the header's `action-slot` — the dots moved `+2 x / +2 y` and
still centre on the box (`22, 22`).
The four screens the earlier run called "hand copies" (`13 History`, `DSN-06 · Ride actions`,
`· No rides match`, `· Rides filtered`) are `menu` **copies** of `cmp / menu`; after the master
resize they read back at 44 × 44 with the dots at the master's offsets and no local override
except `x` (see the next section).

### `cmp / screen-header-phone` — two actions in the right zone

The header carries **one** `action-slot` and no second slot: the ⋯ is not a header child but a
`cmp / menu` copy pinned at frame level over the header's right zone (a copy refuses structural
edits — `appendChild` answers *Cannot change the structure of a component copy*). So "settings
and ⋯ side by side" is one slot plus one board, and the slot is the one that moves:

| Box | `13 History`, `Rides filtered`, `Ride actions` (page) | `No rides match` (frame at `828`) |
| --- | --- | --- |
| header | `16, 7516` · 358 × 48 | `844, 34316` · 358 × 48 |
| title | `16 … 262` (246 wide) | `844 … 1090` |
| `action-slot` ⚙ | **`278, 7518` · 44 × 44** (was `330, 7518`, hidden) | **`1106, 34318`** (was `1158`, hidden) |
| `menu` ⋯ | **`330, 7518` · 44 × 44** (was `332, 7520` · 40 × 40) | **`1158, 34318`** |

- 8 px between the two boxes (`322 → 330`), right edge **374** = frame width − 16, title stops 16 px
  before the gear (`262 → 278`).
- The gear sits at header-local `262` — an `x` override on the copy — because the master keeps its
  single slot at `314` for the 31 phone frames whose only action **is** the slot glyph
  (`⚙` / `⋯` / `⟳`). Giving the master a second slot would hand those 31 frames a phantom 44 × 44
  target. **Frames inheriting the master change: 0**; the four are pinned locally and are the only
  copies with a `menu` (page-wide scan: 4 of 4).
- Rejected: making the ⋯ the slot and moving the gear out. The ⋯ must stay a `cmp / menu` because
  `05 Summary` and the four `DSN-11` export frames already render `⋯` **as** the slot glyph, and a
  second mechanism for one control is the duplication this file exists to prevent.
- Read back on all four: `action-slot` 44 × 44 shown with `⚙` shown, `menu` 44 × 44 shown with the
  three dots at `13.5 / 20.5 / 27.5`, gap 8, right edge 374, title→gear 16. Pairwise box check per
  frame, ancestor pairs excluded: **32 / 188 / 14 / 22** pairs (was 32 / 186 / 14 / 22) — the two
  added are the newly shown gear slot and glyph against `DSN-06 · Ride actions`' full-frame `scrim`,
  the same relationship `title × scrim` and `menu × scrim` already have. Every other pair is
  unchanged: **0 new overlaps on content**.
- **The five stragglers are done (same pass, second half).** `05 Summary` and the four
  `DSN-11 · Export — phone` states had `⋯` **as** the slot glyph and no gear; they now carry the same
  pair as the other four. The `⋯` moved out of the slot into a `cmp / menu` copy at header-local
  `314`, and the slot moved to `262` with `⚙`, exactly as on `13 History`:

| Frame | title ends | `action-slot` ⚙ | `menu` ⋯ | gap | right edge |
| --- | ---: | --- | --- | ---: | ---: |
| `05 Summary` | 262 | `278, 6418` · 44 × 44 | `330, 6418` · 44 × 44 | 8 | 374 |
| `DSN-11 · Export — phone` | 676 | `692, 6418` | `744, 6418` | 8 | 788 |
| `DSN-11 · Exporting — phone` | 1090 | `1106, 6418` | `1158, 6418` | 8 | 1202 |
| `DSN-11 · Exported — phone` | 1504 | `1520, 6418` | `1572, 6418` | 8 | 1616 |
| `DSN-11 · Export failed — phone` | 1918 | `1934, 6418` | `1986, 6418` | 8 | 2030 |

  The four menu copies landed through `layoutChild.absolute` (all five frames are flex columns; a
  plain `menu.x = …` on the fresh instance was swallowed by the layout and read back at the header's
  own `x` — the trap is the flex parent, not the component copy). Dots read `13.5 / 20.5 / 27.5` in
  all five; the `05 Summary` popover is untouched at `184, 6466` and still ends on the ⋯'s right
  edge 374. No interaction existed on the old `⋯` slot and none was added (`interactions` was `[]`
  before and after on all five), so nothing lost a click target.
  Overlap delta measured by hiding the menu and re-running the sweep: `screen-header-phone × menu`
  on all five, plus `menu × scrim` on the four `DSN-11` frames — the same pair `title × scrim` and
  `action-slot × scrim` already carry. **0 other new pairs**; the slot's 52 px move changed no pair
  at all (only the pairs the menu itself creates, which the old slot position already had).

### `08 Setup` — stray white board deleted

`COMPONENTS` sat at `-2600…0`, `clipContent = false`, and held a 100 × 100 `#FFFFFF` board named
`Board` at parent `2600, 0` — page box `(0, 0)–(100, 100)`, i.e. over the top-left corner of
`08 Setup`. It carried two component **copies** (`cmp / device-row`, `cmp / notice-row`), no
master, so deleting it orphaned nothing. Board children 54 → 53. `08 Setup`'s 390 × 844 export is
**pixel-identical before and after** (`ImageChops.difference(...).getbbox() is None`) — the export
renders the frame's own subtree, so the square never appeared in it; it only dirtied the page view.

### `01 Home` — footer glyph and settings icon

| Element | Before | After |
| --- | --- | --- |
| footer `tab-home` glyph `⌂` | 17/600 in a 20 × 20 box, ink **10 × 9** | 28/600 in the same 20 × 20 box, ink **14 × 16** |
| siblings for comparison | `☰` 15 × 15, `◎` 14 × 16, history drawn 19 × 18 | unchanged |
| `icon-settings` | 24 × 24 at `10, 10`, `radius 4`, `clipContent` true, glyph 24 × 24 | **44 × 44 at `0, 0`**, `radius 0`, glyph 44 × 44, still 18/600 |

The gear now renders **16 × 15** ink at `(344, 31)–(359, 45)` and is pixel-identical to the
`cmp / screen-header-phone` action icon beneath it: exporting the frame with the instance's
`action-slot` hidden and shown gives byte-identical PNGs, so the settings glyph no longer clips and
no longer widens the mark (it measured 22 × 15 clipped before).

### `05 Summary` — `⋯` popover

Right-aligned under the header action (the `⋯` occupies `330…374`). Boxes are page-absolute:

| Layer | Box | Notes |
| --- | --- | --- |
| `menu-popover` | `184, 66` · **190 × 56** (right edge **374**) | `#161B22`, `radius 8`, 1 px `#2A3340`, `layoutChild.absolute` |
| `item-export` | `192, 74` · **174 × 40** | transparent, `radius 6` |
| `item-label` | `204, 74` · 150 × 40 | `Export ride · FIT`, 13/600 `#F2F5F9`, left/centre |

One item only. `05 Summary` is a flex column with every other child `absolute`; the popover is
absolute too, so the frame does not reflow. It deliberately overlays the right 18 px of
`sync-state` and `stat-duration` — that is what a menu does.

### Export move — one entry point, the detail view

`export-0…4` (11/600 `#5B8CFF`, 66 × 16 at `292, 52`) were removed from **ten** rows:
`13 History` (`row-ride-1…5`) and `DSN-06 · Ride actions — phone` (`row-ride-1…5`). Per-row export
is gone from both screens; the ride's export now lives behind the `⋯` on the detail surface
(`DSN-11`), per the operator's decision. Row geometry is untouched — the rows keep their 72 px
height and the label's 66 px slot is simply empty.

### Duration is not adjustable

The duration follows the repeat count, so every `DURATION ±` control contradicts the rule:

| Where | What was removed | What filled it |
| --- | --- | --- |
| `DSN-04 · Detail — duration capped` (frame at `414, 21424`) | the whole state frame — 8 children, 0 interactions, 0 flows, not referenced | — (page root 104 → 103 boards) |
| `DSN-04 · Detail — phone` → `plan-controls` | `dec2`, `dec2-label`, `inc2`, `inc2-label` (44 × 36 at `238`/`298`, y 114) | the card keeps its 182 px height; `duration-value` stays at `16, 116` but is muted to `#A7B1C0`, `duration-unit` becomes `min`, `ctl-note` becomes `follows the repeat count` |
| `03 Pre-ride check` | the 4th `cmp / stepper-row` instance (358 × 56 at `16, 593`, "DURATION · 45:00–90:00") | a static `duration-derived` board in the **same flow slot** (358 × 56 at `16, 593`): label `DURATION · FROM THE REPEAT COUNT`, value `60:00` at 32/600 in `#A7B1C0`, unit `min` — no buttons |

Every other flow position on `03 Pre-ride check` is unchanged (`16/80/120/180/240/300/360`, steppers
`377/449/521`, mode switch `665`, captions `713/727`), so the layout still reads row-for-row.

## Verification (2026-12-12)

- Page root: **103** boards (104 − the deleted `duration capped` state). The ordered
  `name|x|y|w|h` hash of all 103 equals the opening inventory's hash with that one line removed —
  **no frame moved, resized or was renamed**.
- Root-level overlaps: **0** among the 103 boards.
- `COMPONENTS`: 53 children, 44 masters; the only stray left is `cluster-row-phone-tmp`.
- Exports (390 × 844, or 1440 × 900 for laptop): `05 Summary`, `03 Pre-ride check`, `13 History`,
  `DSN-06 · Ride actions — phone`, `DSN-04 · Detail — phone`, `DSN-09 · Connection log — phone`,
  `01 Home`, `08 Setup` — all render; `08 Setup` before/after is pixel-identical.
- Overlap sweep on the ten touched/affected frames: no new pair except the `05 Summary` popover's
  two intended ones (`menu-popover` × `sync-state`, × `stat-duration`); the rest are the file's
  standing patterns (menu over header action slot, scrim over sheet, label over button).

## Settings row, device table row, segmented modes — added 2026-12-12

Three library entries close the gap that made every laptop settings row and every device-table row a
local drawing: `cmp / pref-row-wide`, `cmp / device-table-row`, and the variant state on
`cmp / segmented`. Measurements below are frame-relative unless stated otherwise; page boxes are
`frame + offset`.

### What was hand-built before the change

Settings rows on the laptop (label + value/state, no table columns):

| Frame | Row | Box | Children | Anatomy measured |
| --- | --- | --- | ---: | --- |
| `L07 Settings` | `row-restore` | `264, 325` · 560 × 56 | 1 | label 15/600, box 400 × 56 |
| `L07 Settings` | `row-hr-zones` | `856, 240` · 560 × 56 | 3 | label 15/600 300 × 56 · value 13/400 right 200 × 56 @300 · chevron 16/400 24 × 56 @536 |
| `L07 Settings` | `row-privacy` | `856, 296` · 560 × 56 | 3 | same as above |
| `L07 Settings` | `row-sync` | `264, 547` · 1152 × 56 | 2 | label 15/600 300 × 56 · value 13/400 right 852 × 56 @300 |
| `L07 Settings` | `cmp / pref-row` (Cluster) | `264, 603` · 1152 × 56 | 2 | the 464 px phone master stretched: label 13/400, value 13/600 |
| `DSN-08 · Data & privacy — laptop` | `row-rides-stored`, `-retention`, `-migrated`, `-last-backup`, `-backup-copy` (`-schema` removed 2026-12-12, §29) | `264, 120…344` · 560 × 56 each | 3 | label 15/600 320 × 56 · value 13/400 right 240 × 56 @320 · divider 560 × 1 @0, 55 |
| `DSN-08 · Data & privacy — laptop` | `row-telemetry`, `-intervals-icu`, `-planned-workouts`, `-templates`, `-ride-upload` | `856, 120…344` · 560 × 56 each | 3 | same as above |
| `DSN-08 · Data & privacy — laptop` | `row-roll-back-to-version-2`, `row-keep-this-backup` (**removed** with the whole `MIGRATION & ROLLBACK` block, 2026-12-12, §29) | — | — | — |

Read after 2026-12-12: `row-telemetry` is gone (operator: *Nur Telemetry muss weg*), so the four
remaining destination rows sit at `856, 120…288` instead of `120…344`. The table above is the
measurement taken before that change and is kept as such.

Rows measured and deliberately left alone, because a label/value row has no slot for them:

- `L07 Settings` `sig-countdown` / `sig-end` / `sig-tones` (560 × 56) and `L10 Sync`
  `row-metadata` / `-workout-download` / `-workout-library` / `-ride-upload` (1152 × 56) are **toggle
  rows**: 15/600 label plus a hand-built 44 × 24 `switch` board. No toggle master exists; 7 rows.
- `L10 Sync` `row-metadata-q` … `row-upload-q` (1152 × 56) are **queue rows**: 13/600 label, 11/400
  meta, `cmp / sync-state-chip`. Different composition, still hand-built.
- `L06 Setup` `perm-*` (1152 × 64, 5–6 children) are permission rows with icon, status word and an
  action; they are not label/value rows.
- `L08 Devices` (7 rows, 1152 × 56) is a **second device table** with its own grid
  (`0 / 260 / 560 / 884 / 1080`, single-line cells, 52 px rows on `DSN-01 · Add device`). It does not
  share `DSN-01`'s column grid and is not adopted here.
- `L12 History` / `DSN-06` ride rows (8 children) are history rows.

The `DSN-01 · Devices — roles and states` table (808 × 544 at `264, 192`), header 40 px, five columns:

| Column | x-range | Header box | Row cell |
| --- | --- | --- | --- |
| `CATEGORY` | 0…180 | 180 × 40 | 180 × 56 @0, 0, 13/400 `#A7B1C0`, centred |
| `DEVICE` | 180…460 | 280 × 40 | 15/600 `#F2F5F9` 280 × 20 @180, 8 + 11/400 sub 280 × 14 @180, 28 |
| `CONNECTION` | 460…600 | 140 × 40 | 13/400 `#F2F5F9` 140 × 20 @460, 8 + 11/400 sub 140 × 14 @460, 28 |
| `SIGNAL` | 600…728 | 128 × 40 | dot 6 × 6 @600, 14 + 13/400 116 × 20 @612, 8 + 11/400 sub 116 × 14 @612, 28 |
| `PRIORITY` | 728…808 | 80 × 40 | 15/600 80 × 20 @728, 8 + 11/400 sub 80 × 14 @728, 28 |

**Nine rows, not seven:** `row-power`, `-cadence`, `-hr`, `-speed`, `-control`, `-trainer2`,
`-second`, `-fallback-trainer`, `-fallback-power` — nine at `0, 40 + 56 k`, each 808 × 56 with
`div` 808 × 1 at `0, 55`. The brief's "seven" undercounted; all nine are instances now.

### `cmp / pref-row-wide` — 1152 × 56

Position `1184, 1288` on `COMPONENTS` (page `-1416, 1288`), in the free row between
`cluster-row-wide` and the cards band.

**Live mechanism (re-read 2026-12-15): flex column, not constraints.** The root reads
`flex.dir = column` (gap 0, no padding). Direct children are `row` (board, **flex row**,
`layoutChild` `fill`/`fix`, 1152 × 55) and `divider` (1152 × 1, `fill`/`fix`, at y 55). Inside
`row`, `label-block` (300, `fix`) and `value-block` (852, `fix` on the master — screen copies carry
`fill` on some rows and `fix` on others) wrap the label/value pairs; `value` and `chevron` are
`absolute` inside `value-block`. The children's `constraintsHorizontal` still read `left` and are
unused under flex.

| Child | Box | Style |
| --- | --- | --- |
| `row` | `0, 0` · 1152 × 55 | transparent board, **flex row**, `layoutChild fill` / `fix` |
| `row / label-block` | `0, 0` · 300 × 56 | transparent board, `layoutChild fix` / `fix` |
| `row / label-block / label` | `0, 0` · 300 × 56 | 15/600 `#F2F5F9`, left, vertically centred |
| `row / label-block / meta` | `0, 30` · 300 × 14 | 13/400 `#A7B1C0` — **hidden in the master**, the two-line slot |
| `row / value-block` | `300, 0` · 852 × 56 | transparent board, **flex row**, `layoutChild fix` / `fix` on the master (`fill` on screen copies) |
| `row / value-block / value` | `0, 0` · 852 × 56 | 13/400 `#A7B1C0`, right, vertically centred; `layoutChild absolute` |
| `row / value-block / chevron` | `828, 0` · 24 × 56 | `›` 16/400 `#A7B1C0`, right — **hidden in the master**; `layoutChild absolute` |
| `divider` | `0, 55` · 1152 × 1 | `#2A3340`, `layoutChild fill` / `fix`, hidden on rows whose frame already draws the rule; in a copy it is `absolute` at `+55` so a flex host cannot re-place it under the row (2026-12-14) |

The brief specified a 16/600 label. Every one of the 18 host rows measures **15/600** (and so does
`cmp / cap-row-wide`), so the master ships 15/600: a 16/600 master would have re-typed every adopted
row and broken the "no row changes" rule. Recorded as a correction, not a silent choice.

**20 instances, 3 frames** (`18`, `2` when the master was adopted — the HR pair below was added
2026-12-14). `L07 Settings` (5): `row-sync`, `row-hr-zones`, `row-privacy`,
`row-restore`, and the Cluster row that used to be a stretched `pref-row`. `DSN-08 · Data & privacy —
laptop` (13): the eleven 560 px rows and the two 1152 px rows.
`DSN-08 · Heart-rate zones — laptop` (2): `Estimate from age` / `220 − age` at `y 636` and
`Type a measured value` / `185 bpm` at `y 692` — the pair that was the 464 `pref-row`'s last
native-width use.

Per-instance overrides are text, box and visibility only. Measured on all 32 rows 2026-12-14
(`fixes-2026-12-14-row-geometry.md`), which is the state the file carries today: label width **300**
(`DSN-08`'s rows: **320**); value box resized to the row's column — **200 @300** on `L07`'s three
560 rows, **240 @320** on `DSN-08`'s nine, **720 @300** on the two `DSN-13` rows that carry `Unpair`,
**772 @380 left-aligned** on `DSN-11`'s nine, `852` on the 1152 rows; `chevron` at the row's right
edge − 24 (`536` / `1128`, `996` inside the text column on the two link rows) and **hidden on every
row** since the 2026-12-13 audit, although an earlier state of this table had it shown on
`row-hr-zones`, `row-privacy` and the Cluster row; `divider` at `+55`, width = the row's width,
shown on 30 of the 32 rows and hidden only where the frame keeps a sibling rule in its place
(`L07` `row-restore` ← `div-workouts` at `381`, `row-sync` ← `div-sync` at `603`).

**The two HR rows carry no geometry override at all** — `label` 300 × 56, `value` 852 × 56 at `+300`
right, `meta` / `chevron` hidden, `divider` 1152 × 1 at `+55` visible: the master's own anatomy, with
the strings as the only override (`fixes-2026-12-14-hr-row-geometry.md`). Re-measured page-wide the
same day, over copy roots and including the masters' own copies on `COMPONENTS`: `pref-row-wide`
**35** copies (23 × 1152, 12 × 560), `pref-row` **22** (1 × 464 — the master itself — 20 × 272, 1 ×
358), `pref-row-phone` 26; across the 57 `pref-row` / `pref-row-wide` copies **every divider sits at
`+55`, 55 are visible and the 2 `L07` sibling exceptions are hidden, 0 doubles**.

### `cmp / device-table-row` — 808 × 56

Position `1184, 1368` on `COMPONENTS` (page `-1416, 1368`), below `pref-row-wide`.

| Child | Box | Style |
| --- | --- | --- |
| `category` | `0, 0` · 180 × 56 | 13/400 `#A7B1C0`, left, vertically centred |
| `device` | `180, 8` · 280 × 20 | 15/600 `#F2F5F9` |
| `device-sub` | `180, 28` · 280 × 14 | 11/400 `#A7B1C0` |
| `connection` | `460, 8` · 140 × 20 | 13/400 `#F2F5F9` |
| `connection-sub` | `460, 28` · 140 × 14 | 11/400 `#A7B1C0` |
| `signal-dot` | `600, 14` · 6 × 6 | tone colour, overridden per row |
| `signal` | `612, 8` · 116 × 20 | 13/400 `#F2F5F9` |
| `signal-sub` | `612, 28` · 116 × 14 | 11/400 `#A7B1C0` |
| `priority` | `728, 8` · 80 × 20 | 15/600 `#F2F5F9` |
| `priority-sub` | `728, 28` · 80 × 14 | 11/400 `#A7B1C0` |
| `div` | `0, 55` · 808 × 1 | `#2A3340` |

**A dedicated master, not a fourth `device-row` variant.** The measurements say the two are different
compositions: `device-row` is 512 × 60 with a dot leading the identity line at `x = 16` and one
96 × 18 right-aligned state word at `400, 14`; the table row is 808 wide with the dot *inside* the
`SIGNAL` cell at `600, 14`, four two-line cells, and a `PRIORITY` column at 728 that carries its own
sub-line. No property value makes one row serve both without moving every child, which is what a
variant cannot do — a variant changes values, not anatomy.

**9 instances, 1 frame** (`DSN-01 · Devices — roles and states`). Missing cells are hidden per
instance (`row-cadence`/`-speed`/`-second` have no connection-sub; `-speed`/`-second` no dot;
`-speed`/`-second`/`-control` no priority-sub), and each keeps its own dot tone (`#3DD68C` good,
`#F5A524` degraded, `#FF6B6B` lost).

### `cmp / segmented` — variant property `Mode` = `ERG` | `SIM`

The container is at `1184, 1430` on `COMPONENTS` (page `-1416, 1430`, 376 × 100) and holds two
176 × 40 masters, 24 px apart:

| Variant | Active segment | Track | Inactive segment |
| --- | --- | --- | --- |
| `Mode = ERG` | `opt-erg` `#5B8CFF`, text `#0B1020` | `#161B22`, radius 8 | `opt-sim` no fill, text `#A7B1C0` |
| `Mode = SIM` | `opt-sim` `#5B8CFF`, text `#0B1020` | `#161B22`, radius 8 | `opt-erg` no fill, text `#A7B1C0` |

Same mechanism as `cmp / notice-row` (`Tone`): one component, one property, one main instance per
value. A screen switches with `instance.switchVariant(0, 'SIM')` (or `'ERG'`), or by instantiating
the variant whose `variantProps.Mode` matches — both verified. 19 instances: 16 pre-existing (unchanged
at `ERG`) plus `07 Free ride` (`SIM`), `11 Notice dialog` and `DSN-02 · Gap token — phone stats`
(`ERG`, replacing their `mode-switch`).

`mode-switch` was **0 instances** and superseded; the operator approved its deletion and the master
went on 2026-12-12 with `chart-frame`, `search-field` and `stat-cell` (library 56 → 52, `COMPONENTS`
children 65 → 60). The layer name survives only as fourteen hand-drawn 176 × 40 boards inside
`bottom-bar`.

**Resolved 2026-12-16 — `variantError = "cmp / segmented"` cleared on both variants.** The error was
the variant main instance's stored name, not a formula (`cmp / segmented` instead of `Mode=ERG` /
`Mode=SIM`); writing the formula cleared it while the layer name, box and `variantProps` stayed
identical. The same defect existed on `cmp / stepper` (`default`) and all five `cmp / sync-state-chip`
variants and was fixed in the same pass — 0 components with `variantError` left in the library. Details:
`fixes-2026-12-16-cleanup.md` §4.

### `cmp / notice-row` — four tones (2026-12-12)

The container at `-1460, 1534` (418 × 404) holds four 358 × 44 masters 100 px apart; property `Tone` =
`warning` | `success` | `info` | `danger`, `variantError` null on all four. Same anatomy in each:
`state-hit` 44 × 44 carrying an 8 × 8 `state-dot` at `8, 18`, `label` 13/600 at `24, 5`, `cause`
11/400 at `24, 25`. Only the dot fill differs — `#F5A524`, `#3DD68C`, `#5B8CFF`, `#FF6B6B`.

**Five instances, zero dot overrides** (five before): `DSN-01 · Source switch — laptop ride` (info),
`DSN-10 · Cluster — failover — laptop` (info), `— no quorum —` (warning), `— restored —` (success),
`— phone` (info). `switchVariant(0, tone)` reached every copy even while it still carried the
hand-added dot, and dropped the override in the same call; no text override was lost. Four of the
five dots are the exact hex they rendered before; `DSN-01` was hand-set `#57B6E8` and is now the
`info` hex `#5B8CFF` (the brief's `#A7B1C0` would have repainted all three info dots instead).

### Defects closed

| Frame | Before | After |
| --- | --- | --- |
| `DSN-11 · Export — phone`, sheet | `segmented-3` read `Off / Download / Two-way`, `Two-way` active, caption `FIT · primary` | `FIT / TCX / CSV`, `FIT` active (`#5B8CFF` / `#0B1020`) — same three formats as the laptop dialog. Control, caption, rule and `Export FIT` are unmoved (`16, 110` · 358 × 40; segments 119/119/120) |
| `07 Free ride` | `cmp / mode-switch` 116 × 36 at `137, 708` | `cmp / segmented` 176 × 40 at `107, 706`, `Mode = SIM`, `layoutChild.absolute` so the flex column does not reflow |
| `11 Notice dialog`, `DSN-02 · Gap token — phone stats` | `cmp / mode-switch`, same box | `cmp / segmented`, `Mode = ERG`, same box |

### Verification (2026-12-12, this pass)

- 17 rows with a before/after baseline: **0 box deltas, 0 text deltas, 0 size deltas**; the 18th
  (the Cluster row) moved from an instance to an instance at the same `264, 603` · 1152 × 56.
- `pref-row-wide` 18 · `device-table-row` 9 · `segmented` 19 · `pref-row` 10 (2 top-level + 8 nested
  in `detail-panel`) · `mode-switch` 0.
- Overlaps: no new pair on the seven touched frames. The pairs that do exist are the file's standing
  ones (header × rail, scrim × sheet, the absolute mode control sitting over the flex `spacer` as it
  already did on `04 Workout (gauge)`) plus the pre-existing `div-sync` × Cluster row 1 px rule.
- `COMPONENTS`: 55 children, 46 library entries; the three new entries overlap nothing.
- Exports rendered: `L07 Settings`, `DSN-08 · Data & privacy — laptop`, `DSN-01 · Devices — roles and
  states`, `07 Free ride`, `11 Notice dialog`, `DSN-02 · Gap token — phone stats`,
  `DSN-11 · Export — phone`, `COMPONENTS`.

## Toggle, queue and permission rows — 2026-12-12 (second pass)

Four masters close the last hand-built row families on `L07`, `L10` and `L06`. All measurements
below are page or frame coordinates as noted; every host row was measured first.

### What was hand-built before

**Seven toggle rows.** `L07 Settings` `sig-countdown` / `sig-end` / `sig-tones` (560 × 56 at
`0, 45/101/157` inside `col-signals`) and `L10 Sync` `row-metadata` / `row-workout-download` /
`row-workout-library` / `row-ride-upload` (1152 × 56 at `264, 112/168/224/280`). Every one held
just a label and a `switch` board:

| Part | L07 ×3 (On) | L10 ×4 (Off) |
| --- | --- | --- |
| label | text 15/600 `#F2F5F9`, 460 × 56 at `0, 0`, left/centre | same at 1000 × 56 |
| switch box | 44 × 24 at `516, 16`, radius 999 | 44 × 24 at `1108, 16`, radius 999 |
| track (the box fill) | `#5B8CFF`, no stroke | `#212936`, no stroke |
| knob | ellipse 20 × 20 at `22, 2`, `#F2F5F9` | rectangle 20 × 20 at `2, 2`, radius 999, `#A7B1C0` |
| state word | none — state was carried by colour + knob side only | none |

No state word existed in either family, so the seven rows show state only optically.

**Four queue rows.** `L10 Sync` `row-metadata-q` … `row-upload-q`, 1152 × 56 at `264, 428/484/540/596`.
Label 13/600 `#F2F5F9` at `0, 8` (700 × 16), meta 11/400 `#A7B1C0` at `0, 30` (900 × 14), and
`cmp / sync-state-chip` 120 × 24 at `1032, 16` (the row's right edge is 1152, so the chip sits flush).
Dividers are siblings (`div-queue`, 1152 × 1 at `y = row + 55`), not children of the row.

**Five permission rows.** `L06 Setup` `setup-column` at `264, 104`, rows 1152 × 64 at
`0, 0/72/144/216/288`. Children in z-order: `checkbox` 24 × 24 at `0, 20` (granted: fill `#3DD68C`
plus a `✓`; denied: 1 px `#FF6B6B` inner stroke; not asked: `#46536A`), `title` 15/600 at `44, 14`
(600 × 20), `purpose` 13/400 at `44, 36` (700 × 18; 660 on `perm-location`), `status` 196 × 24 at
`840, 20` (`icon` 16 × 16 at `0, 4` holding a dot 8 × 8, or a 14 × 14 `#FF6B6B` triangle + `!`;
`status-label` 12/400 at `26, 0`), optional `btn-open-settings` 120 × 40 at `704, 12`, and the
transparent `row-hit` 1152 × 64 at `0, 0` as the last child. `704 + 120 = 824`, `840 − 824 =`
**16 px** — the gap fixed earlier today is now encoded by the master.

### `cmp / switch` — 44 × 24, variant `State` = `On` | `Off`

**Variants, not two masters.** The two states differ only in values (track fill, knob fill, knob
x): anatomy is identical, so this is exactly the case a variant exists for. One library entry named
`switch` means a screen never looks up `switch-on`/`switch-off`, and switching state that already
works in this file — `instance.switchVariant(0, 'On')` — is verified on nested copies (see adoption
below). `swapComponent(master)` would also work, but it needs the caller to hold a master reference.

| Part | Off | On |
| --- | --- | --- |
| `track` (the board itself) | 44 × 24, r999, `#212936` | 44 × 24, r999, `#5B8CFF` |
| `knob` | ellipse 20 × 20 at `2, 2`, `#A7B1C0` | ellipse 20 × 20 at `22, 2`, `#F2F5F9` |

Container at page `-1446, 3016` (104 × 176); masters at `-1416, 3046` (`Off`) and `-1416, 3138`
(`On`). No stroke, matching the seven hand-built switches.

### `cmp / toggle-row` — 1152 × 56, one master

**One master, not a `State` variant.** A toggle row is label + optional meta + optional state word
+ a right-aligned switch slot; the *only* thing that changes between rows is the nested switch, and
that is a variant component in its own right. A second row master would duplicate the row anatomy
to change one child. The master ships with `State = Off`, and the three On rows were switched with
`switchVariant(0, 'On')` on the nested copy — measured to work, so the row needs no variant of its
own.

| Child | Box | Style |
| --- | --- | --- |
| `label` | `0, 0` · 1000 × 56 | 15/600 `#F2F5F9`, left, vertically centred |
| `meta` | `0, 30` · 700 × 14 | 13/400 `#A7B1C0` — **hidden** (two-line slot) |
| `state` | `940, 0` · 150 × 56 | 13/600 `#A7B1C0`, right, vertically centred — **hidden** (state word; no host row ever showed one) |
| `switch-slot` | `1108, 16` · 44 × 24 | transparent; holds a `cmp / switch` instance at `0, 0` |

Position page `-1416, 2920`. **7 instances, 2 frames** — `L07 Settings` (3, switch `On`) and
`L10 Sync` (4, switch `Off`). Per-instance overrides are text, box and visibility only: label 460
wide on the 560 rows, `switch-slot` at `516, 16` on the same rows; `meta`/`state` stay hidden on all
seven. No row moved: every box is identical before and after (`0/45`, `0/101`, `0/157`; `264/112`,
`…/168`, `…/224`, `…/280`), and the label still reads the same string at the same box.

### `cmp / queue-row` — 1152 × 56

| Child | Box | Style |
| --- | --- | --- |
| `label` | `0, 8` · 700 × 16 | 13/600 `#F2F5F9`, left, vertically centred |
| `meta` | `0, 30` · 900 × 14 | 11/400 `#A7B1C0` |
| `cmp / sync-state-chip` | `1032, 16` · 120 × 24 | nested variant instance (`State`) |
| `divider` | `0, 55` · 1152 × 1 | `#2A3340` — **hidden** (the frame's `div-queue` siblings carry the rule) |

Position page `-2600, 3016`. **Column grid: `0 | 1032 | 1152`** — a 1032 px text column (label 700,
meta 900, both left-aligned at 0) and a 120 px state column flush to the right edge, 16 px top pad
on the chip (24 high in a 56 row). The divider sits at `55`, so the rule belongs to the row's own
1 px bottom, not to the gap below it.

**4 instances, 1 frame** (`L10 Sync`): `row-metadata-q` `Conflict`, `row-download-q` `Queued`,
`row-library-q` `Uploading`, `row-upload-q` `Failed`. Each instance overrides `label`, `meta` and
the nested chip's `State`; the chip's own label follows the variant (`Conflict`/`Queued`/…), so the
row never types the state twice.

### `cmp / permission-row` — 1152 × 64

| Child | Box | Notes |
| --- | --- | --- |
| `checkbox` | `0, 20` · 24 × 24, r4 | board; default 1 px `#46536A` inner; granted `#3DD68C` fill; denied `#FF6B6B` |
| `checkbox / tick` | `0, 0` · 24 × 24 | `✓` 13/600 `#0B1020`, centred — **hidden** (shown only when granted) |
| `title` | `44, 14` · 600 × 20 | 15/600 `#F2F5F9`, left; `verticalAlign` top/centre overridden per row |
| `purpose` | `44, 36` · 700 × 18 | 13/400 `#A7B1C0` (660 on the denied row) |
| `action-slot` | `704, 12` · 120 × 40 | **hidden**; `bg` 1 px `#46536A` r8 + `label` `Open settings` 13/600 |
| `status` | `840, 20` · 196 × 24 | holds the icon column and the state word |
| `status / icon` | `0, 4` · 16 × 16 | `dot` 8 × 8 at `4, 4`; `triangle` 14 × 14 + `bang` `!` hidden unless denied |
| `status / status-label` | `26, 0` · 160 × 24 | 12/400 `#A7B1C0`, left, centred |
| `row-hit` | `0, 0` · **1152 × 64** | transparent board, **last child** — the whole-row hit area stays on top |

Position page `-2600, 2920`. Columns: checkbox `0…24`, text `44…704`, action `704…824`, **16 px
gap**, status `840…1036`. **5 instances, 1 frame** (`L06 Setup`): Bluetooth (granted), Location
(denied + action), Background activity, Notifications, Battery optimisation (not asked). The
`row-hit` box, the action box and the 16 px gap are identical on every instance.

### `cmp / list-tile` — dot on the label's cap centre

The master's name is `textBounds` `y = 12.203`, height 16 (the content box; 13/400). An `H` probe at
13/400 exports a 9 px-tall cap, its cap top 3.0 px below the bounds top, so the cap centre is
`12.203 + 3.0 + 8.4/2 = 19.35` in master coordinates. The dot was at `y = 18`, centre **21.0** —
**1.65 px low**, the number `master-gaps.md` recorded.

| | Dot box | Dot centre | Label cap centre | Delta |
| --- | --- | --- | --- | --- |
| Before | `16, 18` · 6 × 6 | 21.0 | 19.35 | **+1.65** |
| After | `16, 16.35` · 6 × 6 | 19.35 | 19.35 | **0.00** |

**18 instance roots, not 84.** A per-frame traversal for shapes whose `component()` is `list-tile`
returns 18 instances (+ the master); every descendant of an instance also reports the same component,
and the old count of 84 was that shape count, not instances. Seventeen followed the master edit with
no override; the two `DSN-01 · Pair — nearby and role` tiles (`tile-power`, `tile-hrm`) carried a
local dot `y` override at 18 and were set to 16.35 explicitly. Export diff of the master before/after:
**39 changed pixels, all inside `(15…22, 16…24)`** — the dot and its antialiasing. No other box moved.

### `cmp / dialog` — nested format control

The `body` slot (358 × 136 at `24, 50`) now hosts a real `segmented-3` copy. The Export state's
`fmt` (358 × 40 at body `0, 56`) was moved **out of the sibling `dialog-body` and into the master's
`body`**, hidden in the master. `DSN-11 · Export — laptop` shows it with a `visible` override on the
nested copy; `Exporting`, `Exported` and `Export failed` leave it hidden. The Export frame's
1440 × 900 export is **pixel-identical** to the pre-change baseline (`ImageChops.difference(...).getbbox()
is None`). `contents`, `fmt-label` and `fmt-caption` still live on the sibling `dialog-body`; the
control alone is now single-source. This also settles the old "a copy cannot contain a copy" note:
the master accepted the nested instance and every copy inherited it.

### Verification (2026-12-12, second pass)

- Page root: **103** boards; every frame box unchanged (`L07 0,18300`, `L10 0,19280`, `L06 0,10700`,
  the phone frames at their previous origins).
- `COMPONENTS`: **59** children, **50** library entries, board `2600 × 3230`.
- Instance counts: `toggle-row` 7, `queue-row` 4, `permission-row` 5, `switch` 7 (nested), `list-tile`
  18.
- Rows: 0 box deltas, 0 text deltas on all 16 adopted rows; the 7 toggle labels keep 15/600 and their
  width (460 on L07, 1000 on L10), the 4 queue labels keep 13/600 + 11/400, and the 5 permission rows
  keep `row-hit` 1152 × 64 as the last child and the 16 px action gap.
- Overlaps on the touched frames: only the standing pairs (`screen-header × nav-rail`, row × its 1 px
  divider, `div-sync × Cluster row`); 0 new pairs.

## `cmp / link-score` — the peripheral link score as three bars (added 2026-12-12)

`CLU-04` and §8.7.1 put the score on the **peripheral's link, next to its name, as three bars**.
Until this pass the file rendered it as text glyphs in four places (`10 Pair device` ×3,
`DSN-10 · LEASES`, `L08` `SIGNAL`); a text glyph is neither a shape nor an instance, so none of them
could follow the rule. One master now carries it.

| Property | Value |
| --- | --- |
| Container | `cmp / link-score`, 76 × 148 at page `-500, 1400` (COMPONENTS), right of `cmp / device-table-row`, clear of every other child |
| Variant property | `Score` = `3` \| `2` \| `1`; 3 variant components, `variantError` `null` on all three |
| Head | 16 × 8: `bar-1/2/3`, 4 × 8, radius 1, pitch 6 |
| `Score = 3` | `#3DD68C` on all three bars |
| `Score = 2` | `#F5A524` on two, `#2A3340` on the third |
| `Score = 1` | `#FF6B6B` on one, `#2A3340` on the other two |

`#2A3340` is the file's existing track grey; the three tones are the notice tones already in use.
Instantiate by `variantProps.Score`, or `switchVariant(0, '3' | '2' | '1')` on an instance — both
verified. Place it 5 px after the peripheral text's `textBounds` right edge, bars 8 px tall with
their top at the text line's `y + 36` in a 72-high tile (centred on the 11 px meta line).

Three instances on `10 Pair device` (`Score = 3`, the value the old text carried):
`score-kickr` at `505, 8748`, `score-pedals` at `501, 8836`, `score-strap` at `518, 8924`. They sit
on the card as absolute siblings because `tile-*` are `cmp / list-tile` copies and a copy cannot take
a child — see `master-gaps.md` § *Prototype limits*.

Still text glyphs, and next: `DSN-10 · Cluster — laptop` / `- read-only` / `- phone` (the `LEASES`
score) and `L08 Devices` (`SIGNAL`). Both should become this instance when those frames are touched.

## Correction — the `segmented` head that never took the fix

The 2026-12-12 section above says both `cmp / segmented` heads were re-written and read back at
`8/0/0/8` · `0/8/8/0`. Measured again at the start of the closure pass: the head at page
`-1416, 1430` (`Mode = SIM`) still read `8/0/8/0` · `0/8/0/8`; only the `-1216` head (ERG) was
correct. `07 Free ride` — the only `SIM` instance — therefore still rendered the diagonal, and it was
inheriting, not overriding. The `-1416` head was re-written in the closure pass and read back at
`8/0/0/8` · `0/8/8/0`; all 22 `cmp / segmented` shapes on the page (1 container, 2 heads, 19
instances) now agree. A master edit is not proven by the master alone: read the one instance whose
variant you changed.

## `cmp / statement-block` — three hand-drawn blocks promoted (2026-12-12)

**Why it exists.** The CAP-08 batch left the same anatomy hand-drawn in three places: a section label,
a 1152 px rule and four or five statement lines at a fixed pitch. Three frames is past the
"third hand-drawing becomes a component" line, so the blocks were converted in one pass rather than
extending the pile.

| Property | Value |
| --- | --- |
| Master | `statement-block` (library path `cmp`), 1152 × 200 |
| Position | `-1342, 3016` on `COMPONENTS` (page `-1342, 3016`), right of `queue-row`, below `device-row-tile` |
| Anatomy | `label` 400 × 20 at `0, 0` (12/600 `#A7B1C0`) · `rule` 1152 × 1 at `0, 24` (`#2A3340`) · `line-0…5` 1128 × 20 at `0, 50 + 26 k` (13/400 `#A7B1C0`) |
| Slots | six line slots; `line-4` and `line-5` hidden in the master |
| Board fill | none (`fills = []`), no stroke, no layout system |

**Instances (6).** Every string is an override; the label box stays 400 wide and grows with its text
(the conflict label reads 203 px of ink in it).

| Frame | Block at | Label | Lines shown |
| --- | --- | --- | --- |
| `DSN-10 · Cluster — no quorum — laptop` | 264, 660 | `WRITES — blocked` | 4 (`line-5` and `line-4` hidden) |
| `DSN-10 · Cluster — proposal — laptop` | 264, 600 | `PROPOSAL — a Mirrored edit waits for the Main` | 5 (`line-5` hidden) |
| `DSN-10 · Cluster — claim conflict — laptop` | 264, 650 | `CONFLICT — two claims, one peripheral` | 5 (`line-5` hidden) |
| `DSN-10 · Parity — laptop` | 264, 88 | `WHAT MUST AGREE` | 5 (`line-5` hidden, block 180 high) |
| `DSN-10 · Parity — laptop` | 264, 300 | `WHERE IT IS CHECKED` | 5 (`line-5` hidden, 180) |
| `DSN-10 · Parity — laptop` | 264, 512 | `WHEN A MEMBER DISAGREES` | 4 (`line-4`/`line-5` hidden, 154) |

The last three were added by the parity unit (§19 of the matrix); resizing the instance to its line
count is an allowed geometry override and keeps the block's rule tight under the last line.

**The conversion kept the objects' text.** Each frame's own `sec-replica`, `rule-sec-replica` and
`blocked-line-*` / `prop-line-*` / `conf-line-*` were read for their `characters` first, the instance
took those strings, and only then were the originals removed (they were plain shapes, not component
descendants, so `remove()` applied). Read-back ink widths equal the originals to the pixel
(496 / 461 / 465 / 556 on the no-quorum frame, 366 / 503 / 487 / 457 / 361 on the proposal,
490 / 481 / 561 / 457 / 461 on the conflict) — which is the check that nothing reflowed inside the
1128-wide boxes.

**One deliberate normalisation.** The no-quorum block had grown on its own 28 px pitch with 16-high
line boxes; the other two used 26 px and 20-high. A master carries one pitch, so the four no-quorum
lines moved 6, 4, 2 and 0 px down and the block now ends at 804 of 900 on both 4-line and 5-line
instances. Everything else is where it was.

**Caveat recorded while building.** `createComponent([board])` returns an entry whose `name` cannot be
set afterwards in this build — assigning `comp.name = 'cmp / statement-block'` read back as
`statement-block`, and the `cmp /` prefix was instead taken as a *path*, leaving `path = 'cmp / cmp'`.
The path was corrected to `cmp` afterwards (`comp.path = 'cmp'` works), and the instances were named
`cmp / statement-block` explicitly. Two library entries still have no path at all: `switch` and
`segmented-3`.

## The notice and device-table backlog — three masters (2026-12-12)

The rule in force: anything drawn by hand more than twice is a component, checked against this
inventory before the first shape. These three close that backlog for the notice affordance and the
wide device table. Boxes are page-absolute unless marked "parent-relative".

### `cmp / notice-badge` — the phone header affordance

**Measured before building.** Ten `notice-hit` boards, not six: `04 Workout (gauge)`, the
`background-04` backdrop inside `11 Notice dialog`, `DSN-02 · Stale — phone workout`,
`DSN-02 · Gap token — phone stats`, `DSN-02 · Reconnect — phone workout`,
`DSN-03 · Notice icon — phone gauge`, the `background-04` backdrop inside
`DSN-03 · Notice dialog — phone`, `DSN-03 · Recoverable — phone`, `DSN-03 · Resolved — phone`,
`DSN-03 · Warm-up — tone and icon`. All ten were 44 × 44 at parent `306, 2` inside the frame's
`gauge` board. Nine drew the triangle `#F5A524` (warning); `DSN-03 · Warm-up` drew `#A7B1C0` (info)
by hand. Two carried a count badge (`DSN-03 · Notice icon` → `2`, label tinted `#F5A524`;
`DSN-03 · Warm-up` → `1`, label `#F2F5F9` — the tone already disagreed with its own triangle).
`DSN-03 · Resolved` carried a third, hand-drawn state: `cleared-token` 22 × 22 radius 11 + `cleared-num`
`1`, with the icon hidden.

**Container.** `332 × 104` at `-2600, 3260`; property `Tone` = `warning` | `success` | `info` |
`danger`; four variant components, `variantError` `null`.

| Child | Box (parent-relative) | Notes |
| --- | --- | --- |
| `notice-icon` | `9, 9` · 26 × 26 | transparent board |
| `notice-icon / triangle` | `0, 0` · 23 × 21 | path, fill = the tone |
| `notice-icon / mark` | `-2, 0` · 26 × 26 | `!` 18/600 `#0E1116`, centred on the triangle's centroid |
| `count-badge` | `25, -4` · 20 × 20 | radius 10, `#1F2630`; **hidden by default** |
| `count-badge-label` | `25, -4` · 20 × 20 | 12/600, centred, fill = the tone; **hidden by default** |
| `cleared-token` | `9, 9` · 22 × 22 | radius 11, `#1F2630`; **hidden by default** |
| `cleared-num` | `9, 9` · 22 × 22 | `1` 11/600 `#A7B1C0`, centred; **hidden by default** |

**Tone mechanism.** One variant property, four master copies; the variant itself carries the hex on
`triangle` and `count-badge-label`. A frame sets the tone by instantiating the matching variant
(`components.variants.variantComponents().find(v => v.variantProps.Tone === 'info').instance()`) or,
on an existing copy, `switchVariant(0, 'info')`. Nothing else about the badge changes with tone — the
`!` stays `#0E1116`, the badge surface stays `#1F2630`.

**Adoption (10 copies, 0 hand-drawn left).**

| Frame | Instance box (page) | Tone | Overrides |
| --- | --- | --- | --- |
| `04 Workout (gauge)` | 322, 4482 | warning | none |
| `11 Notice dialog` (`background-04`) | 322, 5406 | warning | none |
| `DSN-02 · Stale — phone workout` | 322, 24482 | warning | whole copy hidden (as before) |
| `DSN-02 · Gap token — phone stats` | 322, 25406 | warning | whole copy hidden (as before) |
| `DSN-02 · Reconnect — phone workout` | 736, 24482 | warning | whole copy hidden (as before) |
| `DSN-03 · Notice icon — phone gauge` | 736, 29382 | warning | `count-badge` + label shown, `2` |
| `DSN-03 · Notice dialog — phone` (`background-04`) | 322, 30306 | warning | none |
| `DSN-03 · Recoverable — phone` | 736, 30306 | warning | none |
| `DSN-03 · Resolved — phone` | 322, 31230 | warning | `notice-icon` hidden; `cleared-token` + `cleared-num` shown |
| `DSN-03 · Warm-up — tone and icon` | 322, 29382 | info | `count-badge` + label shown, `1` |

Every box is identical to the drawing it replaced (`306, 2` in `gauge`), verified by export of
`DSN-03 · Notice icon — phone gauge` and `DSN-03 · Warm-up — tone and icon`. The four hidden slots
mean a new frame never draws a count pill or a cleared token by hand.

### `cmp / notice-card` — the expanded notice (built, **not adopted**)

**Measured before building: the card does not exist.** A full recursive sweep of all 114 page boards
for a 288 × 236 shape, and for any layer named `notice-card`, `severity-stripe`, `severity-icon` or
`phase`, returned **zero hits**. The expanded card was the right-hand `notice-rail` column
(320 × 700 at `1088, 32160`) of the old `DSN-03 · Rail` layout, and it was **retired deliberately**:
the 2026-12-12 §9.6 pass recorded `DSN-03 · Rail — three notices` "stacked a 236-high card plus two
44-high rows" as a **violation** of rule 4 (one notice visible at a time, the rest behind a count)
and replaced it with one row + `3 open` (`coverage-matrix.md` §11.3). The rail is now a full-width
984 × 56 band at the top of the chart panel in every laptop ride.

**What the rails carry today** (measured, parent-relative inside `graph`):

| Frame | Band content |
| --- | --- |
| `DSN-03 · Rail — laptop ride` | `rail` 984 × 56 at `0, 0`, `rail-rule` 984 × 1 at `0, 55`, `cmp / notice-row` 740 × 44 at `12, 6` (warning) |
| `DSN-03 · Rail — three notices` | same + `rail-count` text `3 open`, 70 × 16 at `902, 20` |
| `L09 Notice rail` | same + hand-drawn `action-pause` 96 × 32 at `772, 12` and `action-sim` 96 × 32 at `876, 12` |
| `DSN-03 · Setpoint — laptop ride` | same + hand-drawn `rail-phase`/`rail-lifecycle`/`rail-tone`, 220 wide at `764, 10 / 28 / 44` — the last one ends flush on the band's bottom edge |

**The master exists so the expanded state has one definition**, `288 × 236`, property `Tone`
(warning | success | info | danger), fill `#1F2630`, radius 12, `clipContent` true:

| Child | Box (parent-relative) | Notes |
| --- | --- | --- |
| `severity-stripe` | `0, 0` · 3 × 236 | fill = the tone, square corners inside the card radius |
| `severity-icon` | `16, 20` · 16 × 16 | path, fill = the tone |
| `title` | `40, 18` · 232 × 20 | 13/600, fill = the tone — the icon and stripe already carry the state, so the tint is never the only signal |
| `phase` | `16, 46` · 256 × 14 | 11/600 `#A7B1C0`, e.g. `PHASE · WARM-UP` |
| `body` | `16, 68` · 256 × 74 | 12/400 `#A7B1C0`, line-height 1.5 |
| `action-pair` | `16, 156` · 256 × 32 | **hidden slot**; `action-pause` 124 × 32 primary (`Pause`) + `action-sim` 124 × 32 secondary at `132, 0` (`Sim`) — the NTC-04 fixed pair |
| `caption` | `16, 200` · 256 × 14 | **hidden slot**; 11/400 `#A7B1C0`, e.g. `cleared automatically in 8 s` |

**Why it is not adopted, and why it stays that way.** A 236-high card cannot sit in a 48 px reserved
band, and §9.6 rule 1 forbids reclaiming the band's height; placing it over the plot would change
what the rail frames render, which the §9.6 pass forbade. It is therefore a **planned** master
(0 instances) that had one named home, the `DSN-03 · Notice expanded — laptop` frame, which opened it
from the band as a popover — **withdrawn 2026-12-13**: the operator removed the popover because the
reserved row already states the notice, and NTC-02 forbids a dialog on the laptop. That frame now
carries the card's copy in the row (label `ERG target not taken` / cause `The trainer took 203 W but
power did not follow for 28 s.`) and no popover, so the master is back at **0 instances** as the
anatomy record only. The roll-up defect stays where it was: phase, tone flag and the action pair are
drawn per frame (`L09`, `Setpoint`), and a change to them reaches one frame each.

### `cmp / device-table-row-wide` — the wide device table

**Measured before building.** `L08 Devices` draws 7 rows of **1152 × 56** at page `1752, 18444 …
18780` on pitch 56, dividers between them (`div-*` 1152 × 1), inside `table`:
columns `category` `0 / 260`, `device` `260 / 300`, `connection` `560 / 300`, signal bars 16 × 20 at
`860, 18` with `signal-label` `884 / 172`, `priority` `1080 / 72`. `DSN-01 · Add device — laptop`
draws 4 rows of **1152 × 52** at `1752, 36292 … 36448` on pitch 52 inside `table-backdrop`, same
column origins, but the signal cell is a single word (`Good` / `Degraded` / `Lost`) at `860 / 220`,
`priority` is 15/600 rather than 13/400, and each row carries its own `div` at `0, 51`.
The existing `cmp / device-table-row` is **808 wide with five columns including a `SIGNAL` column at
its own scale** — neither table's geometry, so it could not host either.

**Container.** `1212 × 212` at `-2600, 3760`; property `Density` = `Regular` (1152 × 56) |
`Compact` (1152 × 52); two variant components. **Live mechanism (re-read 2026-12-15): the variant
rows are flex rows, not constraints.** The container itself reads `flex: null`; its two variant
boards (both named `cmp / device-table-row-wide`) each read `flex.dir = row`. `connection` 300 is
the single `fill` cell; `category` 260, `device` 300, `signal-cell` 220 and `priority` 72 are
`fix`; `div` is `absolute` and hidden on Regular; `conn-dot` is hidden `absolute` on both. The
signal layers live inside a `signal-cell` board, not directly in the row. Children's
`constraintsHorizontal` still read `left` (or `null` on `conn-dot`) and are unused under flex.

| Child | Box (parent-relative) | Regular | Compact |
| --- | --- | --- | --- |
| `category` | `0, 0` · 260 × h | 13/400 `#A7B1C0`, vertically centred | same, h = 52 |
| `device` | `260, 0` · 300 × h | 15/600 `#F2F5F9` | same, h = 52 |
| `connection` | `560, 0` · 300 × h | 13/400 `#A7B1C0`; `layoutChild fill` | same, h = 52 |
| `conn-dot` | `560, 24` · 8 × 8 | hidden — shown for a status-dot row, text moves to `576` | same |
| `signal-cell` | `860, 0` · 220 × h | board, `fix`; holds the three signal layers below | same, h = 52 |
| `signal-cell / signal` | `0, 18` · 16 × 20 | three bars 4 wide, 12/16/20 tall, pitch 6 | **hidden** |
| `signal-cell / signal-word` | `0, 0` · 220 × h | hidden | shown, 13/400 `#F2F5F9` |
| `signal-cell / signal-label` | `24, 0` · 172 × h | 13/400 `#A7B1C0` | **hidden** |
| `priority` | `1080, 0` · 72 × h | 13/400 `#A7B1C0` | 15/600 `#F2F5F9` |
| `div` | `0, h-1` · 1152 × 1 | hidden, `layoutChild absolute` | shown, `#2A3340`, `absolute` |

**Why a second variant and not a resize.** A row's cells are 56-high text boxes with
`verticalAlign: center`; resizing an instance to 52 does not resize its children, so every cell would
keep a 56-high box in a 52-high row and the text would sit 2 px low — the exact defect the "resizing
an instance does not resize its children" rule records. The compact table also renders its signal as
a word rather than a bar trio, and its `priority` is a heavier weight; that is a different cell, not
a shorter one. One grid, two densities, geometry preserved: `Density` is the property.

**Adoption (7 + 4 rows, 0 hand-drawn left).** `L08 Devices` `table`, `Density = Regular`, at
`1752, 18444 / 18500 / 18556 / 18612 / 18668 / 18724 / 18780` (Power measurement, Cadence,
Heart rate, Trainer control, Second power, Trainer, Power), bars set per row (green `#3DD68C`,
amber `#F5A524` for the weak HR row, `#2A3340` for the absent ones), the two fallback rows showing
`conn-dot` with `Not configured` at `576`. `DSN-01 · Add device — laptop` `table-backdrop`,
`Density = Compact`, at `1752, 36292 / 36344 / 36396 / 36448` (Power · Assioma Duo,
Cadence · Wahoo cadence, Heart rate · Garmin HRM-Dual, Trainer control · Wahoo Kickr V5). Both
frames exported after adoption: the tables read as before, same row boxes, same column edges.

### `cmp / chart-frame` — deleted 2026-12-12 (verdict: the wrong vehicle, 0 of 5 adopted)

**Measured.** The five `DSN-04` charts are three different sizes and three different data layers:

| Frame | Chart board | Box | Plot area | Axis furniture | Children |
| --- | --- | --- | --- | --- | --- |
| `DSN-04 · Target in SIM — laptop ride` | `graph` | 984 × 484 at `424, 88` | x `64…896` (832), y `78…431` (353) | power ticks `0…56` left, `hrtick-*` `904…976` right (72 gutter), `xlabel-*` at y `443` | 52 |
| `DSN-04 · Detail — laptop` | `profile-panel` | 736 × 460 at `264, 104` | x `34…722` (688), y `74…378` | power ticks `0…30`, x labels at y `384`, FTP line + label | 68 |
| `DSN-04 · Detail — phone` | `profile` | 358 × 240 at `16, 84` | x `34…344` (310), y `56…212` | power ticks `0…30`, x labels at y `218` | 59 |
| `DSN-04 · Detail — repeat 4` | `profile` | 358 × 240 at `16, 84` | as above (4 repeats, 74 min) | as above | 68 |
| `DSN-04 · Planned — one tap to detail` | `profile` | 358 × 240 at `16, 84` | as above | as above | 59 |

`cmp / chart-frame` is **464 × 300** with an empty `plot` group, a `lane-caption` at `0, 0`, tick
labels right of the plot and a 0 px gutter — a third geometry that matches none of the five, and its
`464 × 300` matches no chart on the page. All five charts must be converted **completely** or not at
all: a component copy cannot take a child, and each chart's data layer is 42–50 rectangles and paths
(segments, boundaries, block fills, traces, cursor) plus 16–25 texts whose count differs per frame —
`Detail — laptop` has 42 rectangles, `repeat 4` has 50. An instance cannot carry that; it would
render the master's fixed furniture with no plot and demand 40+ shapes floated over it as siblings.

**Verdict: 0 adopted, all five stay as they are.** The master is the wrong vehicle. What the file
actually needs is a `chart-panel` **family** — one variant per size class (984 × 484, 736 × 460,
358 × 240) carrying only the furniture (`panel-label`, `panel-meta`, axis titles, the tick ladder as
hidden slots, `ftp-line`), with the data layer drawn as sibling shapes on the frame, exactly the way
`cmp / link-score` is instanced beside a card it cannot be a child of. Until that family exists,
`cmp / chart-frame` stays at 0 instances and must not be instantiated: a chart that took it today
would inherit the 464 × 300 box and lose its plot.

**Update 2026-12-12 — the family exists.** `cmp / chart-panel` was built with one variant per
**breakpoint** rather than per size class (358 / 552 / 736), and four of the five charts are now
instanced on it; the ride graph keeps its own geometry (two scales, 72 px heart-rate gutter) and
needs a separate `chart-ride` archetype. `cmp / chart-frame` therefore stayed at **0 instances** and was deleted on 2026-12-12, together with
`mode-switch`, `search-field` and `stat-cell`. See `responsive.md` §5 for the anatomy and the
per-chart verdict.

## `cmp / chart-panel` — the chart's furniture as a family (added 2026-12-12)

Container `1770 × 520` at `-2600, 4040` (a sixth band below the device table; the board grew
`4100 → 4600`), property **`BP`** = `Compact` | `Medium` | `Wide`. Three library components —
the library now holds **58**.

| Variant | Box | Plot (x · y · w × h) | Grid | Tick pitch |
| --- | --- | --- | --- | ---: |
| `BP=Compact` | 358 × 240 | 34 · 59 · 312 × 151 | `grid-50…250`, x 34, w 312 | 30 |
| `BP=Medium` | 552 × 460 | 34 · 74 · 506 × 302 | x 34, w 506 | 61 |
| `BP=Wide` | 736 × 460 | 34 · 74 · 690 × 302 | x 34, w 690 | 61 |

**Anatomy — 16 children, the same order in every variant:** `panel-label` (11/600, per-chart
override) · `panel-meta` (11/400, right-aligned, per-chart override) · `axis-power-unit`
(11/400) · five `grid-*` 1 px lines · six `tick-*` labels (`0…250`) · `axis-x` 1 px baseline ·
one origin `tick-boundary`. Root fill `#161B22`, radius 12, `clipContent` true, no stroke —
identical to the panel it replaces, so the instance sits *behind* the data at parent index 0.

**Width is the only thing a variant changes.** Plot height is fixed by the watts scale, so the
three variants share the y geometry pairwise (240/460) and differ in x. Compact is 4 columns
exactly (358 @ 390); Medium is the medium band's lower-bound content width (600 − 2 × 24 = 552);
Wide is 8 columns (760) minus the 24 px seam that keeps the plan panel at its drawn 392 — the
one permitted grid deviation in `responsive.md` §2.

**Adopted on 4 of the 5 `DSN-04` charts**, furniture removed and instance inserted at the
panel's origin, 0 data shapes moved:

| Frame | Panel | Instance | Siblings left (the data) |
| --- | --- | --- | ---: |
| `DSN-04 · Detail — laptop` | `profile-panel` 736 × 460 | `BP=Wide` | 52 |
| `DSN-04 · Detail — phone` | `profile` 358 × 240 | `BP=Compact` | 43 |
| `DSN-04 · Detail — repeat 4` | `profile` 358 × 240 | `BP=Compact` | 52 |
| `DSN-04 · Planned — one tap to detail` | `profile` 358 × 240 | `BP=Compact` | 43 |
| `DSN-04 · Target in SIM — laptop ride` | `graph` 984 × 484 | — | 52, unchanged |

The fifth is left alone on purpose: the ride graph's furniture carries a **second scale**
(`hrtick-60…200` and `axis-hr-unit` in a 72 px right gutter) and a 56 px lane-caption bar, which
no breakpoint variant has. Instancing the Wide variant there would delete the right axis
(LIVE-02). It needs `chart-ride` as a separate archetype. `BP=Medium` has 0 instances — no
screen sits in the 600–1199 band yet.

## Responsive — the three shell masters (constraints, 2026-12-12)

The three masters that sit on nearly every frame are now **fluid by Penpot constraints**
(`constraintsHorizontal` / `constraintsVertical`, `fixedWhenScrolling`), not flex. All three were
fully absolute before: no flex parent, no `layoutChild`, no constraint on any child. Mechanism,
proof and the off-width numbers: `responsive.md` §8; this entry records the master state.

### `cmp / screen-header` — stretches

1440 × 64 is the canvas, not the design width. The root fills its frame at every breakpoint
(`width: 100 %`), `title` and `subtitle` are the only flexible children — **1036 × 32 / 1036 × 20
at 1440** (`align: left`, `growType: fixed`), i.e. from `back` at 324 to 16 px before
`menu-slot` at 1376, `left + right` so the box grows to 796 at 1200 and 1516 at 1920 and always
ends 16 px before the slot. `back` 44 at 264 (`left`), `menu-slot` 40 at right inset 24
(`right`), the 64 height and the `bottom-rule` (`left + right`, 1 × 64 at y 63) are anchors that
never move. 41 instances today; 0 of them carry a fixed width at the frame level, and the
instances keep their own copies of the title box (700, or 264 offset where `back` is hidden).

**`title-block` is a wrapper — never restructure it.** `title` and `subtitle` are children of a
`title-block` board (`324,6` 1036×52, flex column), not of this master. Moving either text layer out
of the block is a structural edit, and Penpot rebuilds a master's children in **all 51 instances**,
dropping their text, visibility *and* per-frame type-size overrides together — the 2026-12-13 loss
(`fixes-2026-12-13-header-copy.md`) and the reason the phone sizes had to be restored twice
(`fixes-2026-12-14-header-sizes.md`). Edit `characters`, `visible` and the text boxes **inside** the
block per instance; leave the composition of the master alone. A rebuild needs all 51 overrides
re-applied in the same run, verified instance by instance.

### `cmp / nav-rail` — stretches in height only

Width 240 is a navigation decision and stays (64 as a bar-only rail below 1440, gone below
1200), but **height must fill the frame**: drawn 240 × 900 it stops mid-window at 1080 and
overflows a 900-tall window's 760 px content box. The rail is fluid vertically only:
`nav-edge` 1 px is `right + scale` (h = frame height), the five items and `active-bg` are
`left + top` (216 × 40 at 12 inset, 48 pitch, unchanged), and `nav-divider` (`left + right`),
`athlete`, `rail-caption` and the three device dots/labels are `bottom`-anchored — at h 1200 they
sit at 1112 / 1128 / 1024 / 1050 / 1072 / 1094, i.e. the drawn offsets +300, not at
`812 / 828 / 724 / 750 / 772 / 794`. 39 instances today. Penpot has no min-width on a
free-standing board: inside a flex row the 240 is `layoutChild.minWidth = 240`.

### `cmp / screen-header-phone` — stretches

358 × 48 is the compact column, not the design width. The master carries
`constraintsHorizontal = leftright` on `title` and `subtitle` (since 2026-12-15, `t_a170dc5b`);
`title-block` stays the `fill` child (`leftMargin 16`). The master's `title` is `246 × 30` at
`0, 0` and `subtitle` is `246 × 16` at `0, 21` (hidden in the master); `back` 44 at 0, 0 and
`action-slot` 44 at right inset 0 (`right`) are anchors. **52 copies today** (51 on screen
frames + 1 sample inside `COMPONENTS`): 48 inherited `left` before this edit and now read
`leftright`, 4 carried the explicit override and stayed delta 0; 12 hide `back` and put the
title block at 16 — instance overrides that constraints preserve. A wider instance block is
followed by the text: 11 copies with a 290-wide block read `title`/`subtitle` **290** (were 246)
and `DSN-07 · Field mapping — Strava — phone`'s 298-wide block reads **298** (was 246); resizing
a header instance to 288 gives those blocks 220 / 228 and the text follows. The six two-line
frames (`DSN-13` ×3, `DSN-12`, `DSN-10`, `08 Setup · Continue`) were set to `fill` on
2026-12-15 (`t_0f3da8d8`): `DSN-13` 298 wide at 358 (was 246 in the master edit pass),
`08 Setup · Continue` 290, `DSN-12` / `DSN-10` 246; at 288 they read 228 / 220 / 176 / 176 and
the text follows. **All 52 copies now carry `fill`** (0 `fix` blocks). Details and the 12-frame
list: `fixes-2026-12-15-phone-header-master-constraints.md`; frame-level conversion and the
`DSN-10` Compact wrap: `fixes-2026-12-15-phone-frame-constraints.md`.

**`title-block` is a wrapper — never restructure it.** The 358×48 master keeps `title` + `subtitle`
inside a `title-block` (`60,9` 246×30, `verticalSizing: fill`), and the block is the reason a
master edit costs every phone frame its text, its hidden `back-block` and its type size at once: the
2026-12-13 loss and the 2026-12-14 restore of five size pairs (`fixes-2026-12-14-header-sizes.md`)
are the same event twice. Rules that follow from it:

- The block is the *stack*, and an instance may size it to the header: resized to the header's height
  it sits at `y 0` exactly (a shorter block is re-centred by the row's `alignItems: center` — 30 in a
  72-high header lands at `21`), so `title.y`/`subtitle.y` inside it are **header offsets**.
- `title`/`subtitle` `leftright` belongs on the master, not per instance: the master edit
  propagated at 390 to the 12 wider-block copies (text box 246 → block width 290 / 298), and a
  future two-line frame needs `title-block` `fill` (plus the header instance `fill` in a column)
  without rewriting the two text constraints. A `fix` block keeps its text width and overhangs;
  no phone-header copy carries one since 2026-12-15 (all 52 `fill`).
- A two-line phone header is taller than 48: `DSN-12` 15/18 + 11/13 fits 48, the `20/600 + 12/400`
  pair ends at `+64` and needs **72**, `DSN-10`'s two-line 12/400 subtitle needs **80**. Per-frame
  header heights are overrides — do not "normalise" them to 48.
- Never move `title` or `subtitle` out of the block to "simplify" the master: that rebuilds all 52
  phone copies and drops every override with them.

**No `BP` variants.** The drawn geometry of all three is the same at Compact, Medium and Wide;
what changes is the width of the frame that holds them, not the master's composition — so one
master each. (Contrast `chart-panel`, whose plot is genuinely 312 / 506 / 690 wide per
breakpoint and therefore carries `BP` — `responsive.md` §5.)

**Verified:** header at 1200 / 1440 / 1920, rail at 240 × 1200, phone header at 560 in scratch
frames (deleted; PNGs in `docs/penpot/exports/resp-test-*.png`), and 0 differing pixels on
`L03 Ride`, `L09 Notice rail`, `01 Home`, `13 History`, `L06 Setup` before/after.

## The row family — ten masters, fluid by constraints (2026-12-12; two corrected to flex 2026-12-15)

**Correction 2026-12-15.** Re-read in `V01.1` (`COMPONENTS`): `cmp / pref-row-wide` and
`cmp / device-table-row-wide` read **flex**, not constraints — the other eight rows in the table
below still read constraints as described. `pref-row-wide` is a flex column (`row` flex row +
`divider`, with `label-block`/`value-block` wrappers); each `device-table-row-wide` `Density`
variant row is a flex row with `connection` 300 `fill` and a `signal-cell` wrapper. Exact children
and boxes: the two anatomy sections above (`cmp / pref-row-wide`, `cmp / device-table-row-wide`).

Same mechanism as the shells (`responsive.md` §8): no flex, one constraint per child, and the
growing cell is the **last left-anchored cell before the trailing cluster** — Penpot has no "grow
until the next sibling", so any earlier cell that grew would either overlap the next left cell or
leave a gap before a right-anchored one.

Instance counts here are **measured** on `Page 1` by walking `isComponentInstance()` +
`component().name` (the table at the top of this file predates the pass for these ten):

| Master | Box | Inst. | Growing cell (`left+right`) | `right`-anchored |
| --- | --- | ---: | --- | --- |
| `cluster-row-wide` | 1152 × 56 | 76 | `controls` 216 → 984 @ 1920 | `fence` (140 from right), `state` (4) |
| `pref-row-wide` | 1152 × 56 | 32 | **flex** (2026-12-15): flex column, `row` + `divider` `fill`; inside `row` `value-block` `fill` on screen copies | — (`chevron` hidden, absolute) |
| `section-label` | 464 × 20 | 21 | `label` — its only child; box = instance width | — |
| `log-row-wide` | 1152 × 44 | 13 | `msg` 848 → 1616 | — |
| `cap-row-wide` | 560 × 56 | 12 | `state` 184 → 1544 | `chevron` (0) |
| `device-table-row-wide` | container 1212 × 212 (`Regular` 1152 × 56, `Compact` 1152 × 52) | 12 | **flex** (2026-12-15): each `Density` variant row is a flex row; `connection` 300 `fill` → 1068 @ 1920 | trailing cluster held by the flex row (`signal-cell` 220, `priority` 72) |
| `statement-block` | 1152 × 200 | 6 | `line-0 … line-5` 1128 → 1896 | — (24 px right inset kept) |
| `queue-row` | 1152 × 56 | 4 | `label` 700 → 1468 | `cmp / sync-state-chip` (0) |
| `toggle-row` | 1152 × 56 | 7 | `label` 1000 → 1768 | `state` (62), `switch-slot` (0) |
| `permission-row` | 1152 × 64 | 5 | `purpose` 700 → 1468 | `status` (116), `action-slot` (328) |

What is pinned in every one: the row height, the 1 px rule/divider (width stretches, y does not),
the control sizes (`chevron` 24, `switch-slot` 44 × 24, `action-slot` 120 × 40, `signal` 16 × 20),
the text sizes, and every drawn left inset (`name` 24, `role`/`owns`/`controls` on the 12/16 px
column rhythm, `label` 20, `time`/`source`/`code` 96/120/88).

**Two corrections to the brief, measured rather than assumed:** `cap-row-wide` is **560 × 56**, not
1152 — all 12 instances are 560 and it never broke at 1200; `log-row-wide` is **44** high, not 56.

**`section-label` has no layout of its own.** One text, no siblings, no fill, no rule. Its 21
instances all carry a `label` box equal to the instance width except `DSN-11 · Export — phone`
(358 instance, 464 box) and `L02 Ready to ride` (640 instance, 464 box) — proof that the 464 was
copied from the master and re-typed per instance. With `label` `left + right` the box is the row
width: 1152 at 1152, 1920 at 1920. The master root stays 464 because Penpot gives a free-standing
board no `fill` sizing.

**Instance copies carry their own constraints** — the master change does not reach the 188 existing
instances (`member-0` in `DSN-10` still read eight `left` cells after the master was saved). The
rules were therefore applied twice: once to the master, once per instance, matched by child name.
A constraint is only evaluated on a parent resize, so nothing drawn moved.

**Verified:** `DSN-10 · Cluster — laptop`, `L07 Settings`, `L08 Devices`, `L05 Free ride`,
`DSN-09 · Diagnostics — laptop` are byte-identical before/after (bbox `None`, 1440 × 900) and again
after the 30 scratch instances were deleted; test instances at 1152 / 1440 / 1920 per master held
every drawn gap (table in `responsive.md` §8). Exports:
`docs/penpot/exports/resp-row-cluster-1152.png`, `resp-row-cluster-1920.png`,
`resp-row-pref-1920.png`, `resp-row-section-1920.png`.

## Bars, notice, topbar, table, dialog, stepper, panel, phone rows — the final constraint pass

2026-12-12. Eleven masters, **129 instance roots**, closing the library: every master that has
instances is now fluid, and the six with none are triaged below. Instance counts are measured, not
carried over: `notice-row` **22** (not 21), `ride-topbar` **14** (not 13 — the §6 clone is the 14th),
`device-table-row-wide` **11** (not 12), `pref-row-phone` **27** (it was missing from the brief's list
and had 27 live copies), `pref-row` **10**, `bottom-bar-2` **18**, `bottom-bar-3` **9**,
`device-table-row` **9**, `dialog` **6**, `stepper-wide` **4**, `detail-panel` **2**,
`cluster-row-phone` **8**.

| Master | Box | Inst. | Mechanism | Growing term |
| --- | --- | ---: | --- | --- |
| `notice-row` | 358 × 44 | 22 | constraints | `label`/`cause` left+right (334 → 1896 @ 1920); `state-hit` left |
| `pref-row` | 464 × 56 | 10 | **flex already** (column; `row` is a flex row, gap 16) | `label` fill (328 → 1784); `value` 120 fix at the row end |
| `pref-row-phone` | 358 × 48 | 27 | constraints | `value` left+right (124 → 1686, 28 right inset); `chevron` right |
| `bottom-bar-2` | 390 × 88 | 18 | **flex row**: `slot-secondary` `fill` + `maxWidth 132`, `slot-primary` `fix` 200 + `leftMargin 26`, `justifyContent: end` | nothing at ≥ 390 — pair 132 / 26 / 200 anchored right (16 inset); **below 390 the secondary absorbs the shrink** (62 @ 320), primary holds 200 |
| `bottom-bar-3` | 390 × 88 | 9 | constraints | all three slots `scale` (114 → 561 @ 1920, 8 gaps → 39) |
| `ride-topbar` | 1440 × 64 | 14 | constraints | `name` left+right with a **240 right inset** (1116 → 1596 @ 1920) |
| `device-table-row` | 808 × 56 | 9 | constraints | `connection` left+right (140 → 1252); signal cluster and `priority` right |
| `dialog` | 406 × 274 | 6 | constraints | nothing on a grow; on the 358 shrink the column 358 → 310, `btn-1` 171 → 123 |
| `stepper-wide` | 560 × 96 | 4 | constraints | `value-slot` left+right (456 → 1816); `value`/`unit` **center** to hold the pair |
| `detail-panel` | 320 × 900 | 2 | **flex already** (column, `spacer` fill/fill) | height: `panel-edge` left + top-bottom, footer at the bottom |
| `cluster-row-phone` | 358 × 64 | 8 | constraints | `name`/`meta` left+right (246 → 1808, 96 right inset); `state` right |

**`ride-topbar` — the edit to the master.** `name` was `84, 15 · 958 × 32`, ending at 1042 with no
relation to the right cluster. Its state slot is a *frame sibling* (`window-switch` 1200…1416,
`session-role` 1216…1416), so the master cannot pin it; it reserves the space instead. `name` was
widened to **1116** (84 + 1116 + 240 = 1440) and set `left+right`, so the title mask ends 240 before
the right edge at every width and the slot keeps its 24 px margin. No glyph moves: the text is
`growType: fixed`, `align: left`.

**`dialog` — fixed width with a max.** 406, and never wider: a dialog is sized by its body, not by the
viewport. It shrinks to the column when the column is narrower (358 → inner 310, proven), and stays
406 and centred at Medium and Wide. The action pair is `171 + 16 + 171`; the secondary absorbs the
shrink and the primary holds its 171.

**`bottom-bar-2` primary fixed, secondary capped/shrinking; `bottom-bar-3` even — from the drawn
gaps.** Bar-2 is `16 | 132 | 26 | 200 | 16`: two different widths (the primary 68 px wider), so the
sizes are the constants and the 26 gap is the free term; both slots are anchored right, which
reproduces the 390 drawing exactly and keeps the pair together at 1920 instead of splitting it to a
1556 px hole. Bar-3 is `16 | 114 | 8 | 114 | 8 | 114 | 16`: three equal slots, an even distribution
by construction, so all three scale. **2026-12-15 (`t_54cda024`):** the master is a flex row
(`justifyContent: end`, padding 16/16), `slot-secondary` `fill` + `maxWidth 132`, `slot-primary`
`fix` 200 + `leftMargin 26` — the earlier "constraints, both anchored right" reading was not what
the file carried; at 1920 the fill primary had stretched to 1730 instead of the documented 200. The
floor is **320**, not 390: below 390 the 26 gap and 16 insets stay, the secondary shrinks 132 → 62
at 320 while the primary holds 200 (`16 | 62 | 26 | 200 | 16`); at 320 `Cancel` (51.74 px at
18/600) keeps 5.13 px ink slack each side. Below 320 the error-case label overflows (absolute
label-fit limit 309.74) and the R3 wrap would be needed — not implemented, because two 56-high rows
need a ≥ 152-high bar against the fixed 88 (R5). Full measurements:
`responsive.md` §9 (2026-12-15 section) and `fixes-2026-12-15-bottom-bar-2-below-390.md`. **Count
2026-12-15 (`t_7c2f5439`):** `bottom-bar-2` is **24 instance roots on frames** (+1 `COMPONENTS`
sample = 25) after the duplicate copy on `04` and on both `DSN-15` phone clones was deleted; the
**18** in the 2026-12-12 tables above is that day's reading, not the current count.

**Instance pass.** Rules applied a second time, by child name, to all 129 roots — 700 child
assignments. This session Penpot carried 125 of the 129 from the master save itself (only four
`notice-row` copies still read `left`), the opposite of the row-family run; the second pass is still
the only guarantee, and moved nothing drawn.

**Two child-level traps found by the grow test.** A `btn-*` box shrinks but its `bg`/`label` do not
(171 overhanging 123 by 48 px at 358) — every button child is `left+right`. A `tab-*` board scales
but its `icon`/`label` stay put — both are `center`.

**Dead masters — four deleted 2026-12-12, two left in place.**

| Master | Box | Copies | Outcome |
| --- | --- | ---: | --- |
| `mode-switch` | 116 × 36 | 0 | **deleted** — replaced by `segmented` (176 × 40, 19 instances); 14 hand-drawn 176 × 40 boards named `mode-switch` stay inside `bottom-bar` |
| `chart-frame` | 464 × 300 | 0 | **deleted** — superseded by `chart-panel`; a copy cannot take the data layer |
| `search-field` | 464 × 40 | 0 | **deleted** — no screen has a search input; `bg` + `placeholder` were never constrained because nothing could use them |
| `stat-cell` | 196 × 72 | 0 | **deleted** — metrics are `stats` 358 × 274 and `stat-*` 358 × 52 rows; a trio needs a `stat-trio` master |
| `tab-bar` | 390 × 56 | 0 | **kept, reported** — five phone frames hand-build the same anatomy at 358 with four 90-wide tabs; constrained (`top-rule` left+right, four tabs `scale`, icons/labels centred, 89.6 at 358) but not adopted, and not approved for deletion |
| `session-strip` | 358 × 64 | 0 | **kept, reported** — 13 frames use a 984 × 104 hand-built `session` board; not approved for deletion |

The four deletions were checked twice before the `remove()`: a full page walk found **1** shape
carrying each reference (the master itself) and **0** copies; after the call the walk found **0**.
Library components 56 → 52, `COMPONENTS` children 65 → 60 (four masters + the `caption / mode-switch`
text, which labelled the master and went with it), page roots unchanged at 115. The caption of
`chart-frame`, `search-field` and `stat-cell` never existed. Seven frames exported before and after:
byte-identical (`ImageChops` bbox `None`).

**Verified.** `13 History`, `11 Notice dialog`, `L03 Ride`, `L07 Settings`,
`DSN-13 · Pair a device — phone`, `DSN-09 · Diagnostics — phone`: byte-identical before/after
(`ImageChops.difference` bbox `None`, sha256 equal, 0 differing pixels). 14 grow instances at
`x = 10600` exported then deleted — page back to 115 roots, no `TEST ` shapes left. Exports:
`resp2-*.png`, `regress-before-*.png`, `regress-after-*.png`.

## `DSN-11` export buttons — label ink centring (2026-12-12)

**Measured, 8 frames, 30 button/label pairs.** `textBounds` centre against button centre.

- **Phone sheet: 6 labels `verticalAlign: null`** (top), so the ink sat **17.0 px above** the button
  centre — `Export FIT`, `Cancel export`, `Share`, `Done`, `Retry`, `Cancel` all touched the top edge
  of their 48-high button. This is the operator's report. **The format-list change is not the cause**:
  `segmented-3` at sheet `16,110` · 358 × 40, the caption at `158`, the rule at `190` and the button at
  `206` are where they were; the button is still 358 wide on a 358 inner column.
- **Laptop: 24 labels 0.8 px high** — the 5 `cmp / dialog` action labels plus the 4 frame-level
  `action-export` (`Export`) labels. Not a geometry edit going stale: Penpot centres the font block,
  not the 18 px line box, so *every* `va=center` 13/600 label in the file reads `dy = -0.8`.

**Fix — the label to the button, no button moved.**

| Where | Old label box | New label box | Old → new dy |
| --- | --- | --- | --- |
| `cmp / dialog` `actions/*/btn-*` (5 labels, parent-relative) | `y 1766` · h 48 | `y 1766.8` · h 48 | −0.8 → 0.00 |
| phone `sheet/btn-full`, `btn-1`, `btn-2` (6 labels) | `y 7158` · h 48, `va null` | `y 7158.8` · h 48, `va center` | −17.0 → 0.00 |
| `action-export/label` (4 frames) | `y 49512` · h 40 | `y 49512.8` · h 40 | −0.8 → 0.00 |

`va` null → `center` was the phone defect; the remaining 0.8 is the Penpot centring artefact, so the
label box sits 0.8 px lower than its button (0.8 overhang at the bottom, ink 1.4 px inside the top).
Box width and every button box are unchanged.

**Master, not instance.** The 0.8 lived in `cmp / dialog`, so it was fixed once there: all 6 instances
follow with no local override — the 4 `DSN-11` states plus `DSN-06 · Duplicate ride — laptop` and
`DSN-08 · Delete old rides — laptop` (`51415.8`, `53215.8`, both `dy 0.00`). `cmp / button-primary`
and `cmp / button-secondary` are **not** used by any export button; both masters carry the same −0.8
and were left for a file-wide pass (37 instances), reported rather than changed here.

**Verified.** 30/30 pairs `|dx| ≤ 0.01`, `dy = 0.00`. Before/after PNG diffs (`lbl-before-*`,
`lbl-after-*` in `exports/`): laptop 707–851 px changed, bbox `(586…682, 532)–(1335, 839)` (dialog
labels + the `Export` button); phone 620–894 px, bbox `(85,759)–(307,789)` (the sheet's button row
only). Overlap pair set identical before and after: **0 added, 0 removed**. Page roots still 115;
no frame box moved.

### Button masters — the same 0.8 (follow-up, 2026-12-12)

**Measured.** `cmp / button-primary` label box `-2008, 128` · 200 × 40 and
`cmp / button-secondary` `-2008, 200` · 200 × 40, both `va center`, ink centre `dy −0.797`
(`dx −0.008` / `0`). 41 copies in frames across 26 frames (37 excluding the 4 `DSN-11`
`action-export` copies fixed in the run above), plus 3 copies inside `COMPONENTS`.

**Fix.** Master label box `y += 0.8`, height unchanged: primary `128 → 128.8`, secondary
`200 → 200.8`; ink `dy −0.797 → +0.003`. Master changes reached 17 copies; **13 copies carried
local label overrides** (resized boards: `action-slot` 120 × 40, phone 358 × 48, `action-quit`)
and each got the same +0.8 on its own label box, old → new `y` ending at button `y + 0.8`.
No button box moved: 44/44 copies and both masters identical, all 115 frame boxes identical.

**Verified.** 12 copies sampled across phone and laptop: `dx −0.008…0`, `dy +0.003` (30/30
−0.797 copies now 0.00 ±0.01). Seven long-button copies 56 high were `+0.20` before and after
(ink-bounds effect, not this defect) and were left alone. `L04 Summary` before/after: 660 px
changed, bbox `(872, 825)–(1143, 839)` — the `Quit` and `Connection log` label inks only,
centroid moved +1.0 px in the 1× raster (0.8 px vector, down into centre). `13 History`,
`DSN-01 · Add device — laptop` and `DSN-10 · Cluster — read-only — laptop` are byte-identical
(`ImageChops` bbox `None`, 0 px): none contains a copy of either master. Exports:
`docs/penpot/exports/btn-master/{before,after}-*.png`.

## Stray `cluster-row-phone-tmp` — deleted 2026-12-12

`358 × 64` at `−3300, 2500`, outside the `COMPONENTS` board, three children (`rule` 358 × 1 at
`0, 63`, `dot` 6 × 6 at `0, 13`, `name` 246 × 18 at `16, 8`), one text `LP-XPS 15 · laptop`.
Walk before deletion: 3 shapes inside it, **0** component copies, **0** library entries whose main
instance is the board or a descendant, 1 shape carrying the name. After `remove()`: `COMPONENTS`
60 → **59** children, library **52**, page root **128**, name hits **0**, and **0** masters outside
the board (was 1 — the four `nav-rail` pairs are the only overlaps left).

## `mode-switch` toggles — 17 hand-drawn boards adopted on `cmp / segmented` (2026-12-12)

Seventeen `mode-switch` boards (176 × 40, child of a `bottom-bar`) in seventeen laptop ride frames,
not fourteen: each drew an 88 × 32 active board (`#2A3340`, label `ERG` / `SIM`) plus an 88 × 32
inactive text at +4 inset. Every one is now a `cmp / segmented` instance at the **same box and the
same parent index**; `Mode` is set per frame from the label the board drew:

- `SIM` — `L05 Free ride`, `DSN-02 · Stale — laptop free ride`, `DSN-04 · Target in SIM — laptop
  ride` (the active segment on the right in all three).
- `ERG` — the other fourteen: `L03 Ride`, `L03 Ride — 10 min`, `L09 Notice rail`,
  `DSN-01 · Source switch`, `DSN-02 · Stale`, `DSN-02 · Reconnected`, `DSN-03 · Rail`,
  `DSN-03 · Rail — three notices`, `DSN-03 · Setpoint`, `DSN-03 · Notice expanded`,
  `DSN-10 · Cluster — peer catching up`, `DSN-10 · No eligible Main`, `DSN-10 · Record only`,
  `DSN-10 · Cluster — read-only ride` (all `— laptop ride`).

Box delta `0 / 0 / 0 / 0` on 17 of 17 (largest residual 3e-5 px, the master's own offset).
`mode-switch` shapes left on the page: **0**. Bottom-bar changed pixels, before vs after, measured
on `L03 Ride` / `L05 Free ride` / `DSN-10 · Record only`: **7005 / 7001 / 7005**, every one inside
`(1240, 24)–(1416, 64)` of the 1440 × 88 bar — the toggle's own box — and **0 outside**; no other
child of any bar moved, so the overlap set is unchanged.

Two frames drew the toggle **dimmed** (`segment-active` `#1B222C`, inactive label `#4A5464`):
`DSN-10 · Record only` and `DSN-10 · Cluster — read-only ride`. `segmented` has no disabled state and
none was invented; both now render the normal `ERG` fill. Reported, not faked.

## Ride furniture — five masters, 75 instances (2026-12-12)

The left rail of every laptop ride frame was five hand-drawn boards, identical anatomy in fifteen
frames. Measured first, then built by cloning the drawn shape (nothing re-typed, nothing invented).
Band at `y 2200` on `COMPONENTS`, 32 px gutters:

| Master | Box | Position | Anatomy (parent-relative) |
| --- | --- | --- | --- |
| `cmp / stat-power` | 360 × 128 | −1600, 2200 | `label` 160 × 16 · `value` 232 × 72 @0,24 (64/700) · `unit` 40 × 32 @109.34,56 (24/600) · `delta` 240 × 24 @0,104 |
| `cmp / stat-target` | 360 × 68 | −1208, 2200 | `label` 200 × 16 · `value` 220 × 40 @0,20 · `zone-chip` 4 × 40 @240,20 `#7BA76B` · `zone-label` 60 × 20 @252,28 |
| `cmp / stat-trio` | 360 × 96 | −816, 2200 | three cells at x 0 / 124 / 248: `label` 112 × 16, `value` 112 × 40 @0,18, `sub` 112 × 18 @0,60 |
| `cmp / current` | 360 × 72 | −424, 2200 | `zone-bar` 3 × 72 · `current-name` 180 × 20 @16,8 · `current-sub` 200 × 18 @16,32 · `current-duration` 76 × 24 @268,8 · `progress-track` 328 × 2 @16,56 · `progress-fill` 49.2 × 2 @16,56 |
| `cmp / overview` | 984 × 64 | −1600, 2360 | `block-0…6` + `ov-label-0…6` at y 12 / 36, `position` 2 × 28 @737,8 |

Type sizes as drawn: 11/400 `#A7B1C0` labels, 64/700 `#F2F5F9` power value, 24/600 unit, 15/400
delta, 15/600 value lines, 32/600 trio values, 12/600 zone and duration.

**Every one carries its data as overrides.** The 15 frames were diffed field by field before
building: 27 differences, all `characters` (e.g. `POWER · STALE 18 s`, `TARGET · Z3 · NOT
ENFORCED`) or `fill` (three: `DSN-02 · Stale` value → `#A7B1C0` and delta → `#A7B1C0`,
`DSN-02 · Reconnected` delta → `#A7B1C0`). **No geometry differs**: overview block widths
`196.8 / 196.8 / 59.04 / 196.8 / 59.04 / 196.8 / 78.72` and `current` progress-fill `49.2` are the
same in all 15, so no size override was needed and none was made. Nothing stopped: all five
adopted.

**75 instances (15 × 5), 0 hand-drawn boards left.** Every instance sits at the drawn board's own
box and parent index: box delta `0.000 / 0.000 / 0.000 / 0.000` on 75 of 75, and every child offset
matches the drawing to `0.000000 px`. Overrides: 24 strings on 12 frames, 3 fills, and one
`visible` — `DSN-03 · Setpoint` drew `current` **hidden** (its `interval-queue` board is reused for
the SETPOINT log), so that instance is `visible = false` too.

**Per-frame render, before vs after (1440 × 900):** 12 frames `bbox None`, **0 changed pixels** —
`L03 Ride — 10 min`, `L09 Notice rail`, `DSN-01 · Source switch`, `DSN-04 · Target in SIM`,
`DSN-03 · Rail`, `DSN-03 · Rail — three notices`, `DSN-03 · Setpoint`, `DSN-03 · Notice expanded`,
`DSN-10 · Cluster — peer catching up`, `DSN-10 · No eligible Main`, `DSN-10 · Record only`,
`DSN-10 · Cluster — read-only ride`. Three baselines differ: `L03 Ride` 1 889 px, `DSN-02 · Stale`
3 558, `DSN-02 · Reconnected` 3 313, all inside 11 px label rows only (`y 90…99`, `266…273`,
`318…327`, `633…642`; no value, rule, bar or block pixel). Those three baselines render 11 px label
ink one row low — ink rows `91…99` against `90…98` in the other twelve baselines and in **all
fifteen** after-exports — so the delta is in the baseline PNG, not in the file. Re-exporting `L03
Ride` reproduces the after PNG byte for byte.

**Counts.** Page root **128** (no frame moved), `COMPONENTS` **64** children (59 + 5), library
**57** entries (`cmp` path), 0 new master overlaps (the four `nav-rail` pairs remain), 0 masters
outside the board.

## `cmp / sheet` — added 2026-12-13

Variant group (`Breakpoint`: `phone` 390 wide, `laptop` 406 wide), main instances at the foot of
`COMPONENTS` (`2426, 4790` and `2880, 4790`, container `2396, 4760` 920 × 440 — the board grew
4600 → 5250 to hold them). Path `cmp`; the library shows two `cmp / sheet` entries, one per
breakpoint.

Children, both variants: `title`, `close`, `line` (one line), `rule`, action row; phone adds
`grabber`, `cancel`, `btn-action`, `home-indicator`; laptop's action row is `btn-cancel` +
`btn-primary`. No scrim — a full-bleed layer cannot be nested in a copy, so it stays frame-level.
**2026-12-15 — superseded by `cmp / sheet-shell`:** the six cards are now nested `sheet` instances
inside the shell component and the scrim is `sheet-shell/scrim` (`leftright` + `topbottom`); the
`cmp / sheet` masters themselves are unchanged (see the `cmp / sheet-shell` section below).

Six instances, 0 hand-built cards left, boxes and child coordinates identical to the cards they
replaced. Detail and per-sheet overrides: `dialogs.md`, "`cmp / sheet` — the master".

**Counts after the adoption.** Page root **164**, boards **152**, `COMPONENTS` **65** children,
library **58** entries (the variant group counts once), interactions **165** (115 navigate-to ·
29 open-overlay · 21 close-overlay), 0 dangling, 0 root-board overlaps.

## `cmp / dialog-shell` — added 2026-12-15

The first **shell** component: the overlay frame anatomy shared by the ten `dialog / …` root frames.
Library entry `dialog-shell`, path `cmp`, id `0f2eba59-225c-804c-8009-19f8dec4b689`. Master board
`cmp / dialog-shell` at `COMPONENTS`-local `1800, 3240` (page `4206, 3332`), 390 × 844 base. Board
read back live 2026-12-15: **2600 × 5250 at page `2406, 92`**, `COMPONENTS` **72** children, library
**64** components (the header numbers above predate the 2026-12-13/14/15 additions).

| child | type | box at 390 × 844 | layout / constraints |
| --- | --- | --- | --- |
| `scrim` | rectangle | `0, 0` 390 × 844 | absolute layout child (`layoutChild.absolute = true`), `leftright` + `topbottom`; fill `#000000` op 1, shape opacity 0.6, no stroke |
| `card` | nested instance of `cmp / notice-dialog` | `16, 340` 358 × 164 | flex child, `horizontalSizing fill`, `maxWidth 406`, `verticalSizing fix` |

Board: `fills = []`, `clipContent = true`, **flex column**, `alignItems center`,
`justifyContent center`, padding 16 on all four sides, gaps 0. The nested card carries the phone
configuration as the master default — `countdown-caption` / `countdown-track` hidden,
`notice-body` fill/fill taking the 40 px remainder — so the assets preview is the drawn 358 × 164
phone dialog.

**Why a shell component with a nested card instance, and not plain constraints.** The rule is
`cardW = min(frameW − 32, 406)`, `cardX = (frameW − cardW) / 2`, `cardY = (frameH − cardH) / 2`; a
Penpot constraint cannot cap a width, `layoutChild.maxWidth` can. The scrim fills on `leftright` +
`topbottom` as an absolute layout child (proven 320/480/1280/1024 and two taller clones). The
nested instance is the only way an instance can host a different card master per frame:
`swapComponent(LibraryComponent)` on the `card` child swaps `notice-dialog` ↔ `dialog` /
`dialog — warning` / `dialog — danger` on that frame's own shell instance.

**Adoption — 10 of 10 dialog roots, 0 hand-built scrim+card pairs left.**

| frame | root box | card master | card box |
| --- | --- | --- | --- |
| `dialog / Keep remote — phone` | `0, 61828` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Keep local — phone` | `0, 60960` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Turn sync off — phone` | `0, 63564` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Replace key — phone` | `0, 59224` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Disconnect sync — phone` | `0, 62696` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Detach — phone` | `0, 58356` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Repair — phone` | `0, 60092` 390 × 844 | `notice-dialog` | `16, 340` 358 × 164 |
| `dialog / Merge ride — laptop` | `438, 65600` 1440 × 900 | `dialog` | `517, 355` 406 × 190 |
| `dialog / Restore — laptop` | `438, 64652` 1440 × 900 | `dialog — warning` | `517, 355` 406 × 190 |
| `dialog / Forget device — laptop` | `438, 66548` 1440 × 900 | `dialog — danger` | `517, 355` 406 × 190 |

Each root **is** the `dialog-shell` instance (same name, box and page position as before; the old root
boards are gone). Card overrides per frame are only text, the `#FF6B6B` primary fill (six of seven
phone cards; `Repair` keeps the accent), `head/severity-icon` hidden on the phone, and the card
height (`164` / `190`, `verticalSizing fix`). The 20 outgoing links (each dialog's confirm +
`Cancel`) were re-applied and verified by id; **the 16 incoming `open-overlay` links** from the
source frames (`12 Sync`, the four `DSN-07` phone states, `DSN-08 · Backup & restore — laptop`,
`DSN-06 · Duplicate ride — laptop`, `DSN-01 · Devices — roles and states`, `DSN-01 · Device fault —
laptop`) were re-wired to the new instances after the old boards' removal dropped them — see
`responsive.md` for the full table and the rule (replacing a board changes its shape id and takes
every incoming interaction with it). No other master was edited; `cmp / dialog — form` and its
frames are untouched.

**Constraints on the shell.** `card` width is never overridden; only its height is. `resize()` on a
flex child resets `horizontalSizing` to `fix` — set `fill` + `maxWidth 406` after the last resize.
`swapComponent` renames the child to the master's path name; restore `name = 'card'`. Fills
overrides on a nested card child need the full `Fill` object and take effect when written in a
later call than the instance creation.

## `cmp / laptop-shell` — added 2026-12-15

The **laptop chrome shell**: the frame composition shared by the six `DSN-10 · Cluster — … — laptop`
frames (top-level children `cmp / nav-rail`, `cmp / screen-header`, `content`). Library entry
`laptop-shell`, path `cmp`, id `0f2eba59-225c-804c-8009-19fc21e78278`. Master board
`cmp / laptop-shell` at `COMPONENTS`-local `60, 5420` (page `2466, 5512`), **1440 × 900** base
board; board read back live 2026-12-15: **2600 × 6500 at page `2406, 92`** (grown from 5250 high),
`COMPONENTS` **73** children (72 + 1), library **65** components (64 → 65).

| child | type | box at 1440 × 900 | layout / constraints |
| --- | --- | --- | --- |
| `nav-rail` | nested instance of `cmp / nav-rail` | `0, 0` 240 × 900 | **`left`** + **`topbottom`** — width fixed 240, height fills |
| `screen-header` | nested instance of `cmp / screen-header` | `0, 0` 1440 × 64 | **`leftright`** + `top` — width fills, height fixed 64 |

Board: `fills = []`, `clipContent = true`, **no layout** (absolute children; the composition is
layered — the header spans the frame over the rail's top-left corner, so a flex row would move
`back` from 264 to 24). Instance overrides carried by the master's nested instances: `nav-edge`
vertical `topbottom`, `bottom-rule` horizontal `leftright`, `nav-item-5/active-bar` visible +
`nav-item-3/active-bar` hidden (Settings active; the rail master ships History), `title` =
`Cluster`, `subtitle` hidden, `menu-slot/dot` opacity 1. The shell master carries **0 prototype
links** (the seven links live on the six instances' nested children — see below).

**`content` is not a child of the master.** A component copy refuses structural children
(`appendChild` on an instance or on an instance's child board throws `Cannot change the structure
of a component copy`), and the six bodies differ (96–127 nodes each), so the per-frame `content`
stays the frame's own board at the shell's slot: `264, 64`, `leftright` + `topbottom` (right inset
24, bottom inset 10 / 12) — 1152 @ 1440, 992 @ 1280, 736 @ 1024. The shell is the chrome; the
content slot rule is one constraint pair on each of the six frames, not a master child.

**Adoption — 6 of 6, each frame carries one instance as its first child.**

| frame | root box | children after (order) | content | subtitle |
| --- | --- | --- | --- | --- |
| `DSN-10 · Cluster — read-only — laptop` | `438, 44880` 1440 × 900 | `cmp / laptop-shell`, `content` | 1152 × 826 | `controlled by Pixel 8 · phone` |
| `DSN-10 · Cluster — take over — laptop` | `438, 48672` 1440 × 900 | `cmp / laptop-shell`, `content` | 1152 × 826 | hidden |
| `DSN-10 · Cluster — failover — laptop` | `438, 38244` 1440 × 900 | `cmp / laptop-shell`, `content` | 1152 × 824 | hidden |
| `DSN-10 · Cluster — reconverged — laptop` | `438, 45828` 1440 × 900 | `cmp / laptop-shell`, `content` | 1152 × 826 | `reconverged 2 s ago · FTP 292 W replaced 285 W from Pixel 8` |
| `DSN-10 · Cluster — proposal — laptop` | `438, 43932` 1440 × 900 | `cmp / laptop-shell`, `content` | 1152 × 826 | `FTP edit proposed by this device · held for Pixel 8 · Main` |
| `DSN-10 · Cluster — claim conflict — laptop` | `438, 36348` 1440 × 900 | `cmp / laptop-shell`, `content` | 1152 × 826 | `Tab S6 claimed the trainer · refused 17:38:22 · Tab S6 reads now` |

Each shell instance is `0, 0` 1440 × 900, `leftright` + `topbottom`; its nested `screen-header`
carries the frame's subtitle text/visibility and (on `read-only`, `take over`, `proposal`) the
`menu-slot/dot` opacity 0.35 the frames drew. The old `cmp / nav-rail` and `cmp / screen-header`
instances are gone; `content` blocks are `fill` on all six (4 were `fix` on `read-only` /
`take over`). **7 links per frame** on the instance's nested children: nav items → `L03 Ride`,
`L01 Workouts`, `L12 History`, `L08 Devices`, `L07 Settings`; `back` → `DSN-10 · Cluster —
laptop`; `menu-slot` → open-overlay `menu / Overflow — laptop`. Page **170 roots**, **625
interactions** (506 / 85 / 34), **0 dangling**, no export; **no existing master edited**.

**Proof.** Drawn-size delta 0 on all six (991 nodes snapshotted and path-diffed: 0 geometry, 0 ink,
0 text/fill/visibility/interaction diffs). Clones at `1280 × 900` and `1024 × 900` (12, deleted):
rail 240 × 900 unchanged, header 1280 / 1024 × 64 with `bottom-rule` 1280 / 1024 × 1, `title-block`
876 / 620, `menu-slot` 1216 / 960, content 992 / 736 wide. Height clone `1440 × 1200`: rail
240 × 1200, `nav-edge` 1 × 1200, `spacer` 768, `rail-foot` y 1024, content 1152 × 1126. Open items
(body rows still 1152 wide, menu-dot opacity 0.35 vs 1.0 across the six) and the API traps are in
`responsive.md`.

## `cmp / sheet-shell` — added 2026-12-15

The **overlay sheet shell**: the frame anatomy shared by the six `sheet / …` frames and the four
`DSN-07` phone sheet states (background content + `scrim` + `sheet`). Library entry `sheet-shell`,
path `cmp`, id `0f2eba59-225c-804c-8009-1a00d5b91667`. Master board `cmp / sheet-shell` at
`COMPONENTS`-local `1560, 5420` (page `3966, 5512`), **390 × 844** base. Board read back live
2026-12-15: **2600 × 6500 at page `2406, 92`** (unchanged), `COMPONENTS` **74** children (73 + 1),
library **66** components (65 → 66), 0 bounding-box overlaps with the 73 other children or any page
root.

| child | type | box at 390 × 844 | constraints |
| --- | --- | --- | --- |
| `scrim` | rectangle | `0, 0` 390 × 844 | `leftright` + `topbottom`; fill `#000000` op 1, shape opacity 0.6, no stroke |
| `sheet` | nested instance of `cmp / sheet`, variant `Breakpoint: phone` | `0, 464` 390 × 380 | **`leftright` + `bottom`** — width fills, bottom edge pinned, height fixed |

Board: `fills = []`, `clipContent = true`, **no layout** (layered: the scrim covers the frame and
the sheet sits on its edge). The shell master carries **0 prototype links**; the per-frame links sit
on each shell instance's nested sheet children. The nested `sheet` is switched per frame with
`sheet.switchVariant(0, 'laptop')` (variant group `Breakpoint`; the library list shows only the
phone main variant) and resized (`406 × 276` / `406 × 324`, `center` + `center` on the laptop four).

**Adoption — 10 of 10 frames carry one `sheet-shell` instance filling the frame
(`leftright` + `topbottom`); the old `scrim` rectangle and the old `cmp / sheet` instance are gone.**
Frame roots keep their ids, page positions and incoming links.

| frame | root box | nested sheet | nested box | nested constraints | lifted / slot |
| --- | --- | --- | --- | --- | --- |
| `sheet / Export — phone` | `0, 64432` 390 × 844 | `sheet` phone | `0, 572` 390 × 272 | `leftright` + `bottom` | lifted `section-format`, `segmented`, `fmt-caption` `leftright` + `bottom` |
| `sheet / Pair as control — phone` | `0, 65300` 390 × 844 | `sheet` phone | `0, 464` 390 × 380 | `leftright` + `bottom` | lifted 5 children `leftright` + `bottom` |
| `sheet / Export — laptop` | `438, 67496` 1440 × 900 | `sheet` laptop | `517, 312` 406 × 276 | `center` + `center` | lifted 3 children `center` + `center` |
| `sheet / Add device — laptop` | `438, 68444` 1440 × 900 | `sheet` laptop | `517, 288` 406 × 324 | `center` + `center` | lifted 4 children `center` + `center` |
| `sheet / Pair as control — laptop` | `438, 69392` 1440 × 900 | `sheet` laptop | `517, 312` 406 × 276 | `center` + `center` | lifted 3 children `center` + `center` |
| `sheet / Change role — laptop` | `438, 70340` 1440 × 900 | `sheet` laptop | `517, 312` 406 × 276 | `center` + `center` | lifted 3 children `center` + `center` |
| `DSN-07 · Conflict — phone` | `0, 48116` 390 × 844 | hidden | — | — | `sheet-slot` flex, card `16, 279` 358 × 286 |
| `DSN-07 · Upload failed — retry and repair — phone` | `0, 51084` 390 × 844 | hidden | — | — | `sheet-slot` flex, card `16, 264` 358 × 316 |
| `DSN-07 · Disconnect — queue — phone` | `0, 49852` 390 × 844 | hidden | — | — | `sheet-slot` flex, card `16, 264` 358 × 316 |
| `DSN-07 · Credential rejected — phone` | `0, 48984` 390 × 844 | hidden | — | — | `sheet-slot` flex, card `16, 264` 358 × 316 |

Per-frame overrides on the nested sheet: `head/title`, `line`, `btn-action/label` (phone) /
`actions/btn-primary/label` (laptop); links phone `head/cancel`, `head/close` close-overlay +
`btn-action` navigate-to, laptop `head/close`, `actions/btn-cancel` close-overlay +
`actions/btn-primary` navigate-to. **The four DSN-07 frames** keep their hand-built `sheet` card
(two anatomies, no library component: a copy refuses structural children): the card moved into a
frame-level **`sheet-slot`** flex board (`0, 0` 390 × 844, `fills = []`, `clipContent = false`, flex
column centred, padding 16, `leftright` + `topbottom`; card `horizontalSizing fill`, `maxWidth 406`,
`verticalSizing fix`) — the dialog-shell rule `min(frameW − 32, 406)` — and the shell instance's
nested `sheet` is hidden (`visible = false`, not removed). Direct children: `background`,
`sheet-shell`, `sheet-slot`.

**Proof.** Drawn-size delta: six `sheet /` frames 0 geometry / ink / text / fill / visibility /
interaction diffs (one 0.01 px re-flow of `Export — laptop` `sheet/spacer`); four DSN-07 frames 0
text / fill / visibility / interaction diffs, card y 279 / 263.999 / 264 / 263.998 and text ink
within 0.031 px. Clones at 320 / 480 (phone + DSN-07) and 1280 / 1024 (laptop) — 20, deleted:
scrim fills; phone sheets fill width and stay bottom-pinned (chrome 288 / 448, grabber centred);
laptop sheets stay 406 and re-centre (`437` / `309`) with the lifted block 24 px inside; DSN-07
cards 288 at 320 and 406 at 480 (centred at 37). Page **170 roots**, **625 interactions**
(506 / 85 / 34), **0 dangling**, **0 `TMP-`**, no export; **no existing master edited**. Open items
and API traps (`switchVariant(pos, value)`, same-call constraint drop on a new shell instance,
`indexOf` → −1, copy refuses hidden→removed) are in `responsive.md`.

## `cmp / cluster-block` — added 2026-12-15

The **cluster block**: the body shared by five DSN-10 laptop frames, hand-built identical in all
five (36 children: `sec-members`, `rule-sec-members`, `cap-members-0..5`, `member-0..2`,
`sec-quorum`, `rule-sec-quorum`, `cmp / chip-status`, `store-line`, `sec-leases`,
`rule-sec-leases`, `cap-leases-0..5`, `lease-0..2`, `sec-replica`, `rule-sec-replica`,
`cap-replica-0..3,5`, `replica-0..2`). Library entry `cluster-block`, path `cmp`, id
`0f2eba59-225c-804c-8009-1a0352dfb4b1`. Master board `cmp / cluster-block` at `COMPONENTS`-local
`60, 6420` (page `2466, 6512`), **1152 × 774** base. Board read back live 2026-12-15: **2600 ×
7400 at page `2406, 92`** (grown from 6500), `COMPONENTS` **75** children (74 + 1), library **67**
components (66 → 67), 0 bounding-box overlaps with the other 74 children or any page root.

Board: `fills = []`, `clipContent = false`, flex **column**, gap 0. 19 flow children + 17 absolute
caption texts (`layoutChild.absolute = true` at the drawn grid):

| child | type | local box at 1152 × 774 | layoutChild |
| --- | --- | --- | --- |
| `sec-members` | text | `0, 0` 400 × 20 | fix, `topMargin` 0 |
| `rule-sec-members` | rectangle | `0, 24` 1152 × 1 | **fill**, `topMargin` 4 |
| `member-0` / `-1` / `-2` | nested instance of `cmp / cluster-row-wide` | `0, 52` / `108` / `164`, 1152 × 56 | **fill**, `topMargin` 27 / 0 / 0 |
| `sec-quorum` | text | `0, 230` 400 × 20 | fix, `topMargin` 10 |
| `rule-sec-quorum` | rectangle | `0, 254` 1152 × 1 | **fill**, `topMargin` 4 |
| `cmp / chip-status` | nested instance | `0, 268` 120 × 24 | fix, `topMargin` 13 |
| `store-line` | text | `0, 292` 1152 × 20 | **fill**, `topMargin` 0 |
| `sec-leases` | text | `0, 322` 1152 × 20 | **fill**, `topMargin` 10 |
| `rule-sec-leases` | rectangle | `0, 346` 1152 × 1 | **fill**, `topMargin` 4 |
| `lease-0` / `-1` / `-2` | nested instance of `cmp / cluster-row-wide` | `0, 378` / `434` / `490`, 1152 × 56 | **fill**, `topMargin` 31 / 0 / 0 |
| `sec-replica` | text | `0, 550` 760 × 20 | fix, `topMargin` 4 |
| `rule-sec-replica` | rectangle | `0, 574` 1152 × 1 | **fill**, `topMargin` 4 |
| `replica-0` / `-1` / `-2` | nested instance of `cmp / cluster-row-wide` | `0, 606` / `662` / `718`, 1152 × 56 | **fill**, `topMargin` 31 / 0 / 0 |

Captions (absolute, y 36 / 360 / 588): x **24 / 336 / 448 / 676 / 908 / 1024** for members and
leases, x 24 / 336 / 448 / 676 / 1024 for replica (no `cap-replica-4`). Columns 0–3 `left`;
trailing `cap-members-4/-5`, `cap-leases-4/-5`, `cap-replica-5` `right` — box insets 44 / −72
reproduce the row cells: at width W the caption sits at `W − 244` / `W − 128` = the `fence` / `state`
cell x. The nine rows are pristine `cmp / cluster-row-wide` instances (`rule` + `dot` + `name`,
`role`, `owns`, `controls`, `fence`, `state`) with per-row text overwritten from the drawn frame
and **5 dot fill overrides** (`member-1` `#a7b1c0`, `member-2` `#f5a524`, `lease-2` `#ff6b6b`,
`replica-1` `#a7b1c0`, `replica-2` `#f5a524`; the other four stay the row master's `#3dd68c`).
**No existing master edited.**

**Adoption — 5 of 5 frames carry one `cluster-block` instance at `264, 124`, 1152 × 774,
`leftright` + `top` (right inset 24).** Frame roots keep their ids, positions and links; children
after: `cmp / nav-rail`, `cmp / screen-header`, `cluster-block`, `notice-band`; the 36 old
hand-built children are removed.

| frame | root box | per-frame text overrides |
| --- | --- | --- |
| `DSN-10 · Cluster — controller change — laptop` | `438, 37296` 1440 × 900 | `member-0/controls` = `—`, `member-1/controls` = `controls Trainer`, `lease-0/controls` = `Pixel 8 · control` |
| `DSN-10 · Cluster — link step — laptop` | `438, 40140` 1440 × 900 | `lease-0/name` = `Trainer · Tacx NEO 2T · ●●○ · −71 dBm` |
| `DSN-10 · Cluster — pairing request — laptop` | `438, 42036` 1440 × 900 | none (donor) |
| `DSN-10 · Cluster — peripheral lost — laptop` | `438, 42984` 1440 × 900 | none |
| `DSN-10 · Cluster — share blocked — laptop` | `438, 47724` 1440 × 900 | `sec-replica`, `lease-0/name` = `Trainer · Tacx NEO 2T · ●●○ · −71 dBm`, `replica-1/state` = `blocked`, `replica-2/controls` = `snapshot stops 1.2/1.8 MB`, `replica-2/state` = `blocked` |

**Proof.** Drawn-size delta against a pre-edit snapshot of the five subtrees (167 nodes each):
**0 geometry, ink, text, fill, visibility or interaction diffs** (max box / ink delta **0.002 px**,
164 unique paths + the 3 `screen-header/menu-slot/dot` compared by index). Page **170 roots**,
**625 interactions** (506 / 85 / 34), **0 dangling**, **0 `TMP-`**, no export. Clones at
`1280 × 900` / `1024 × 900` (10, deleted) measure the block at 992 / 736 wide with rules and rows
filling and captions tracking; the row master breaks below 1152 — numbers, findings and the
rebuild traps are in `responsive.md`.
