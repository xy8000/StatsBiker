# Penpot component inventory — `COMPONENTS` board

Status: current as of 2026-12-09 (page `Page 1`, whose root frame is `Root Frame`).
Source of truth: the `COMPONENTS` board and `penpot.library.local.components` in the
StatsBiker Penpot file.

## Board geometry and layout rules

| Property | Value |
| --- | --- |
| Board origin | `-2600, 0` |
| Board size | `2600 × 2796` (was `2600 × 1400`) |
| Gutter | `32 px` horizontal and vertical |
| Masters | 31 (was 33; two deleted, see below) |
| Board children | 39 = 31 masters + 7 `caption / …` strips + `Text` |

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
| 29 | `empty-state` | cards and dialogs | -1820 | 1564 | 358 | 180 | 8 |
| 30 | `notice-row` | cards and dialogs | -1430 | 1564 | 358 | 44 | 10 |
| 31 | `chart-frame` | charts | -2600 | 2496 | 464 | 300 | 0 |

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
- **`empty-state`'s hidden `disc-removed`** child cannot be deleted and was left alone.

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
