# `LIVE-05` leftovers removed — 2026-12-14 (measured)

File `V01.1`, page `Page 1`, **170 roots**, `Dark` active, **626 interactions, 0 dangling** before and
after. The operator withdrew `LIVE-05` (manual split) entirely on 2026-12-14 (`t_6a7b62ad`): an
athlete can never split a block; `WKT-12` stands and `Next` is the only block action. This pass
removes the drawn leftovers of the withdrawn feature from the canvas.

## 1 · What was drawn before the pass

- **50 `split-*` shapes on ten laptop frames**, five per interval queue: `split-mark` (2×18 at `-6,y`),
  `split-num` (`6`), `split-name` (`Split · manual`, or `Split · from Pixel 8` on the read-only ride),
  `split-target` (`206 W`; `103 W` on `DSN-15 · Scale at min — laptop`), `split-duration` (`4:12`),
  all at queue `y 127`. In the eight frames named on the card plus the read-only ride — and on a
  **tenth frame**, `DSN-15 · Scale at min — laptop`, cloned from the template before the withdrawal
  landed and caught by the sweep (`split-target` `103 W`, following the 50 % scale). The split row
  pushed the planned `7 Cool-down` row down to `y 159`; the ten untouched laptop ride queues (e.g.
  `DSN-01 · Source switch — laptop ride`, `L09 Notice rail`, `DSN-03 · Rail — laptop ride`) carry
  that row at `y 127` and no split row.
- **`DSN-10 · Parity — laptop`** `parity · what must agree > line-3`:
  `Interval boundaries — a split made on any member lands at the same elapsed time on all three; none is re-derived.`
- **Four `Foundations` copy lines**: `bars, split-marks, ticks, QR digits`;
  `code cells, count badges, split buttons`; `16/400 (33) vs 16/600 (127) · 18/400 (257) vs 18/600 (255) — a split with no rule`;
  `lh splits: 11/400 1.2 (1,462) vs 1.25 (624) · …`.
- **31 dialog action-row names** containing split — `row-split`, `row-split-rev`, `void-row-split-rev`
  on the `cmp / dialog` instances and `COMPONENTS` masters — are the two-button action row of the
  dialog, not `LIVE-05`. They are unchanged (31 names in 16 roots).

## 2 · The edit — ten interval queues

The split row is not a planned interval: the plan is 10 / 10 / 3 / 10 / 3 / 10 / 4 and at `INTERVAL 6
/ 7`, `5/7 done` the current card is `SWEET SPOT` `203 W · 90 % FTP` `10:00` (the 6th interval) and
the only upcoming row is `7 Cool-down 113 W 4:00`. The split entry (`6 · Split · manual · 206 W ·
4:12`) was a duplicate of the current interval boundary, not a planned block.

On each frame: the five `split-*` children were deleted and the four `row-0-*` texts moved up
`159 → 127` with their x, width, height, font and fill untouched. That restores the exact queue of
the ten untouched laptop ride frames: header `INTERVALS` / `5/7 done`, `cmp / current` at `0,28`
360×72, `row-0` at `0/24/200/288,127` (`20×18 / 160×18 / 80×18 / 56×18`).

| frame | queue path | removed | symbol | moved | export |
|---|---|---|---|---|---|
| `L03 Ride` | `interval-queue` | 5 (`split-*`) | `Split · manual` | `159 → 127` | `split-removal-l03-ride-after.png` (before: `split-removal-l03-ride-before.png`) |
| `L03 Ride — 10 min` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-l03-ride-10min-after.png` |
| `DSN-04 · Target in SIM — laptop ride` | `ride-body > ride-left > interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn04-target-in-sim-laptop-after.png` |
| `DSN-10 · No eligible Main — laptop ride` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn10-no-eligible-main-laptop-after.png` |
| `DSN-10 · Record only — laptop ride` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn10-record-only-laptop-after.png` |
| `DSN-10 · Cluster — peer catching up — laptop ride` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn10-peer-catching-up-laptop-after.png` |
| `DSN-10 · Cluster — read-only ride — laptop ride` | `interval-queue` | 5 | `Split · from Pixel 8` | `159 → 127` | `split-removal-dsn10-read-only-ride-laptop-after.png` |
| `DSN-14 · Paused — laptop` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn14-paused-laptop-after.png` |
| `DSN-14 · Resuming — laptop` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn14-resuming-laptop-after.png` |
| `DSN-15 · Scale at min — laptop` | `interval-queue` | 5 | `Split · manual` | `159 → 127` | `split-removal-dsn15-scale-at-min-laptop-after.png` |

`DSN-15 · Scale at min — laptop` keeps its scaled figures: `row-0-target` is `56 W` (50 % of
`113 W`) and the current card reads `101 W · 90 % FTP`; only the split row is gone.

## 3 · Parity sheet and Foundations copy

- `DSN-10 · Parity — laptop > parity · what must agree > line-3`:
  **before** `Interval boundaries — a split made on any member lands at the same elapsed time on all three; none is re-derived.`
  **after** `Interval boundaries — fixed by the plan before Start; every member reads the same boundaries and none is re-derived.`
  Box `0,128` 1128×20 unchanged; the other four lines and the three statement blocks untouched.
  Export: `split-removal-dsn10-parity-laptop-after.png`.
- `Foundations` four text layers (boxes unchanged — 540 wide at x 140; 1094 wide at x 22):

| line | before | after |
|---|---|---|
| radius 1 px row | `bars, split-marks, ticks, QR digits` | `bars, ticks, QR digits` |
| radius 10 px row | `code cells, count badges, split buttons` | `code cells, count badges, segmented buttons` |
| weight pair note | `16/400 (33) vs 16/600 (127) · 18/400 (257) vs 18/600 (255) — a split with no rule` | `16/400 (33) vs 16/600 (127) · 18/400 (257) vs 18/600 (255) — no rule says which` |
| line-height note | `lh splits: 11/400 1.2 (1,462) vs 1.25 (624) · …` | `lh varies: 11/400 1.2 (1,462) vs 1.25 (624) · …` |

Export: `split-removal-foundations-after.png`. The matching rows in `foundations.md` (§Radii 1 px /
10 px, §Inconsistent 7 and 11) were reworded with the copy.

## 4 · Verification (read back after the pass)

- Page **170 roots** before and after; **626 interactions · 0 dangling** before and after; no
  interaction sat on a `split-*` shape (checked before deletion; 0 hits).
- All-root text + shape sweep: **0 `Split` text strings**, **0 `split-*` shapes**. The 31 remaining
  names containing split are the dialog action rows `row-split` / `row-split-rev` /
  `void-row-split-rev` (§1), untouched.
- All ten queues: 7 children each, 0 pairwise overlaps among their visible children, max bottom
  145 px inside the 376-high queue, `header-progress` `5/7 done` and `cmp / current` unchanged
  (`SWEET SPOT`, `203 W · 90 % FTP`, `10:00`); `row-0` reads `7 Cool-down 113 W 4:00` (`56 W` on
  `DSN-15`).
- No root moved, resized or re-linked; the touched frames are the ten queues, the parity sheet and
  `Foundations` (12 exports read back).

## 5 · Documents updated in the same pass

- `coverage-matrix.md`: `LIVE-05` row, `PLT-03` row (`fixed by the plan before Start; …`),
  `CLU-10` row (planned queue; rail reads `Next`), §14.3, §17.2, §25 mid-ride row and §35 (before
  and after readings, `DSN-15` frame).
- `dsn-10-cluster.md` row 169 (read-only ride: planned queue, rail `Next`, split row removed).
- `dsn-01-cap01-cap02-states.md` (item 7 correction and the Edited-in-place note: removed, not
  remaining).
- `page-order.md` (2026-12-11 night bullet: leftovers removed, 170 roots / 626 interactions).
- `foundations.md` (four copy rows above).
