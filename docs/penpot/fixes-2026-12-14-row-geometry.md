# Row geometry on the five laptop frames — 23 value boxes re-cut, 32 boxes read back (2026-12-14)

File `V01.1`, page `Page 1`, **167 roots / 17 905 shapes**, `Dark` active (no toggle issued; the
closing pixel reads `#0E1116`). Follow-up to `fixes-2026-12-14-row-copy.md`, which restored the copy
and left the boxes alone. This run touches **box, size and alignment only** — no `characters`, no
frame, no master, no shape added or removed.

## What was broken, measured

The card said 13 rows lose their value (`L07` ×4, `DSN-08` ×9). The file measures **12**:

| frame | rows whose value ink fell outside the clip | why |
|---|---:|---|
| `L07 Settings` | 3 | `row-restore`, `row-hr-zones`, `row-privacy` are 560-wide rows (in `col-athlete` / `col-signals`, both `clipContent`) carrying the master's `value-block` 852 wide at `+300` → ink at 564…1416, of which only 300…560 is inside |
| `DSN-08 · Data & privacy — laptop` | 9 | same geometry in both 560 columns |
| `L07 Settings` | 0 of 2 | `row-sync` and the Cluster row are **1152** wide, and `300 + 852 = 1152` exactly — their values did paint (`Connected` and `Pixel 8 · phone` are visible in the before export at frame x 1284…1416) |

The card's `L07 ×4` counts `row-sync` as clipped; it is not. Row boxes that were read back: **32**
in the five frames (5 + 4 + 9 + 5 + 9), not 22 — every one of them was re-measured below.

Second defect, `DSN-13`: `Unpair` is a frame-level text, 100 wide at frame **x 1316…1416**, on
exactly two rows (`y 168` Pixel 8, `y 224` Tab S6). The row's value box was 852 ending at 1416, so
`paired 4 Dec · key pinned` ran under it — the before export shows the word `pinned` struck through
by `Unpair`.

Third defect, `DSN-11`: values sat right-aligned at 1416 inside the 852 box; `dsn-11-export.md`
documents `value 13/400, left-aligned from 644, 772 wide`.

## What was changed

| frame | rows | value box before → after | text | label block |
|---|---:|---|---|---|
| `L07 Settings` | 3 (`row-restore`, `-hr-zones`, `-privacy`) | 852 @300 → **200 @300** | 200, right | 300 (unchanged) |
| `L07 Settings` | 2 (`row-sync`, Cluster) | 852 @300 (unchanged, fits exactly) | 852, right | 300 |
| `L10 Sync` | 4 | 852 @300 (unchanged, fits exactly) | 852, right | 300 |
| `DSN-08 · Data & privacy` | 9 | 852 @300 → **240 @320** | 240, right | 300 → **320** |
| `DSN-13 · Trusted devices` | 2 (`y 168`, `y 224`) | 852 @300 → **720 @300** | 720, right | 300 |
| `DSN-13 · Trusted devices` | 3 | 852 (unchanged — no link on the row) | 852, right | 300 |
| `DSN-11 · File` | 9 | 852 @300 → **772 @380**, text left | 772, left | 300 |

- `L07`'s three 560 rows now match `component-inventory.md:612` (`value 200 × 56 @300`), `DSN-08`'s
  nine match `value 240 × 56 @320` with the `320 × 56` label box the record gives them, `DSN-13`
  carries `dsn-13-pairing.md` decision 5's `852 → 720`, and `DSN-11` carries `dsn-11-export.md`'s
  `13/400, left-aligned from 644, 772 wide`.
- **Only the two `Unpair` rows are narrowed on `DSN-13`.** Decision 5 narrows *the row's* box so the
  value and the link cannot collide; the other three rows carry no link, and reserving the action
  slot there would move `this device · Main · current`, `… · Refused …` and an empty `Pair another
  device` value 132 px left for no reading gain. Recorded as the decision, not as an omission.
- `DSN-11`'s `@380` is a `layoutChild.leftMargin` of 80 on the value block (300 label + 80 = 380),
  so `300 + 80 + 772 = 1152` closes the row exactly; the ink starts at frame 644, as documented.
- The `chevron` on every row sits at the row's right edge − 24 — `536` on the 560-wide rows, `1128`
  on the 1152-wide ones (the master's own position) — and at `996`, inside the text column, on the
  two `DSN-13` link rows, where the trailing slot belongs to `Unpair`. It stays **hidden on all 32
  rows**; all chevron moves are pixel-neutral (re-exported: 0 px), see open item 3.

## The divider decision — one anatomy, two documented exceptions

The card asked which of the two states is right. The record already answers it:
`component-inventory.md:660` — *"`divider` `0, 55` · 1152 × 1 · hidden on rows whose frame already
draws the rule"*. So the rule is **the row owns its bottom rule**, and it is hidden only where the
frame draws that same line as a sibling. Applied to all 32 rows:

- **Position and width normalised**: every divider is `layoutChild.absolute` at `+55`, width = the
  row's own width (560 / 1152). Nine `DSN-08` dividers sat at **`+56`** — the flow position a flex
  host gives a 1 px child under a 56 px row — and were pulled back to the master's `+55`. The
  position had to be made absolute: on a flex host the layout re-places a visible divider (the first
  flip during this run landed at 56 again before it was pinned).
- **Two rows changed state**: `row-hr-zones` and `row-privacy` (both on `L07`) showed no rule at
  all — nothing above or below them in `col-signals` draws one — so their dividers were switched on.
  Thirty of the 32 rows now draw their own rule.
- **Two stay hidden, with the sibling that replaces them**: `L07` `row-restore` is closed by
  `div-workouts` at `381` (1 px under the row's own `+55`), `row-sync` by `div-sync` at `603`.
  Switching the row's copy on there would paint a second hairline 1 px from the first.
- `L10`'s four dividers were already at `+55` / visible / 1152: normalising them produced **0
  differing pixels**, which is the proof that the rule is a no-op where the row was already right.

## Verification

- **Roots 167, shapes 17 905 — identical before and after**; nothing added, nothing removed, no
  frame moved or resized, no master touched (all 32 rows are `cmp / pref-row*` **instances**; the
  edits are per-instance overrides).
- **The 32 row boxes, read back after the write** (frame-relative; `value` is the box, `ink` its
  text layer):

| frame | row | y | row | label | value | ink | align | divider |
|---|---|---:|---:|---:|---|---:|---|---|
| L07 | row-restore | 429 | 560 | 300 | 200 @300 | 200 | right | +55 · 560 · off (sibling `div-workouts`) |
| L07 | row-hr-zones | 344 | 560 | 300 | 200 @300 | 200 | right | +55 · 560 · **on** |
| L07 | row-privacy | 400 | 560 | 300 | 200 @300 | 200 | right | +55 · 560 · **on** |
| L07 | row-sync | 547 | 1152 | 300 | 852 @300 | 852 | right | +55 · 1152 · off (sibling `div-sync`) |
| L07 | Cluster | 603 | 1152 | 300 | 852 @300 | 852 | right | +55 · 1152 · on |
| L10 | dest-intervals / -strava / -garmin / field-map | 112 / 168 / 224 / 312 | 1152 | 300 | 852 @300 | 852 | right | +55 · 1152 · on |
| DSN-08 | row-rides-stored / -retention / -migrated / -last-backup / -backup-copy | 120 / 176 / 232 / 288 / 344 | 560 | 320 | 240 @320 | 240 | right | +55 · 560 · on |
| DSN-08 | row-intervals-icu / -planned-workouts / -templates / -ride-upload | 120 / 176 / 232 / 288 | 560 | 320 | 240 @320 | 240 | right | +55 · 560 · on |
| DSN-13 | (LP-XPS 15) | 112 | 1152 | 300 | 852 @300 | 852 | right | +55 · 1152 · on |
| DSN-13 | (Pixel 8) | 168 | 1152 | 300 | **720 @300** | 720 | right | +55 · 1152 · on |
| DSN-13 | (Tab S6) | 224 | 1152 | 300 | **720 @300** | 720 | right | +55 · 1152 · on |
| DSN-13 | (ThinkPad) | 344 | 1152 | 300 | 852 @300 | 852 | right | +55 · 1152 · on |
| DSN-13 | (Pair another device) | 670 | 1152 | 300 | 852 @300 | 852 | right | +55 · 1152 · on |
| DSN-11 | all nine (`120…680`) | 120…680 | 1152 | 300 | **772 @380** | 772 | **left** | +55 · 1152 · on |

- **Pixels** (`ImageChops.difference`, each frame exported before and after in this run, `Dark`):

| frame | size | changed bbox | differing px |
|---|---|---:|---:|
| `L07 Settings` | 1440 × 900 | 700,366 – 1416,464 | 2 244 |
| `L10 Sync` | 1440 × 1172 | — | **0** |
| `DSN-08 · Data & privacy — laptop` | 1440 × 900 | 264,142 – 1417,401 | 11 819 |
| `DSN-13 · Trusted devices — laptop` | 1440 × 900 | 1150,190 – 1415,259 | 2 552 |
| `DSN-11 · File — laptop` | 1440 × 900 | 644,142 – 1416,715 | 19 817 |

  Every bbox is the value band plus, where applicable, the row's own bottom rule. `DSN-13`'s bbox
  covers only the two link rows (`y 190…259`) — the three rows without `Unpair` did not move a
  pixel. `L10`'s 0 px is the divider normalisation being pixel-neutral.
- **Control frame**: `01 Home` exported now against `exports/dark-01-home-after-light-pass.png`
  (commit `ea48ec5`) — `bbox None`, **0 differing pixels**, so the renderer is stable and nothing
  outside the five frames changed. Canvas pixel `(14,17,22)` = `#0E1116` on both `01 Home` and
  `L07`, i.e. `Dark`.
- Exports (10 files): `exports/row-geometry-{l07-settings,l10-sync,dsn08-data-privacy,dsn13-trusted-devices,dsn11-file}-{before,after}.png`.
- **A second card writes the same file during this pass** (`t_0e12a35f`, `DSN-08 · Heart-rate zones —
  laptop`, its first export at 08:31). The page-wide shape count therefore reads 17 913 at the
  closing read against the 17 905 measured inside this pass's write call; the delta is not this
  card's. The 32 row boxes re-read unchanged after that card started, and `L07` / `DSN-13`
  re-exported at 08:31 against their own after-images with `bbox None`, 0 differing pixels.

## Open, reported not fixed

1. **`row-migrated` still paints `Label` / `Value`.** It now has the correct `240 @320` box; only the
   string is missing, and it is on the veto list of `fixes-2026-12-14-row-copy.md` (no document
   defines it, and the only quoted string would re-introduce the version statement §29 removed).
   Delete the row or confirm the string.
2. **The Cluster row's content board is 55 high with `clipContent`, its children 56** — the label and
   value boxes are clipped by 1 px at the bottom. No ink is affected at 13/400 with
   `verticalAlign: center`, and a row height is neither a box nor an alignment, so it was not touched
   here. It is the one remaining 1 px anatomy difference between the Cluster row and `row-sync`.
3. **The record's chevron note is stale.** `component-inventory.md` records the `chevron` as *shown*
   on `row-hr-zones`, `row-privacy` and the Cluster row; the file has it hidden on all 32 rows since
   the 2026-12-13 button audit. This pass only moved it to the row's right edge − 24 (`536` / `1128`,
   `996` on the two link rows), it did not unhide it. Rendering a `›` is a visibility decision for the
   operator, not a geometry fix.
4. ~~`DSN-08 · Heart-rate zones — laptop`'s two rows at one `y` behind hidden boards — separate card
   (`t_ac48499c`), not touched here.~~ Both halves are closed: the unhide by `18cdfd0`
   (`t_ac48499c`) and the 464 → 1152 row replacement by `fixes-2026-12-14-hr-row-geometry.md`
   (`t_0e12a35f`), which also re-measured the divider rule of the section above page-wide (57 copies,
   55 visible, the 2 sibling exceptions, 0 doubles).
