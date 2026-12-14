# Ride bars: one weight for the `next-block` slot — 2026-12-14 (measured)

File `V01.1`, page `Page 1`, 167 roots, `Dark` active. The laptop ride bar's block-action slot
`bottom-bar/next-block` is 144×48 at `400,20`. Its `label` read **15/400** on eight frames and
**15/600** on `DSN-04 · Target in SIM — laptop ride`. The eight are raised to 15/600; only
`fontWeight` changed.

## 1 · Decision from the file: 15/600 is the 48-high ramp, no 15/400 secondary exists

Read before the write, over all 167 roots:

- A sweep of every text layer inside a 48-high button/control found **no 15/400 secondary**:
  `pause` 168×48 is 15/600 on all 19 laptop bars; the 48-high dialog/sheet buttons
  (`btn-full` 358×48, `btn-1`/`btn-2` 171×48 and their row copies) are 13/600; the desktop
  secondary master `cmp / button-secondary` is 200×40 13/600 and the phone twin
  `button-secondary / Free ride` 358×56 is 13/600.
- The only 48-high controls at 15/400 in the whole file were the eight `next-block/label` copies
  named on the card. No documented 15/400 secondary style exists; the ramps recorded in the file
  and skill are 40 → 13/600, 48 → 15/600, 56 → 18/600, and `fixes-2026-12-13-four.md` §1 already
  fixed `DSN-04`'s `Next` from 15/400 to 15/600 as the slot's ramp size.
- Verdict: ramp defect, not a secondary style. `DSN-04` is the correct frame and was not touched;
  the other eight were wrong.

## 2 · The eight `next-block/label` weights

Every slot reads `next-block` 144×48 at `400,20`, label box 144×48 at `0,0`, `ha=center`,
`va=center`; `Pause` beside it was already 15/600 on all eight. Only `fontWeight` was written.

| frame | before | after | ink |
|---|---|---|---|
| `L03 Ride` | 15/400 | 15/600 | `#f2f5f9` |
| `L03 Ride — 10 min` | 15/400 | 15/600 | `#f2f5f9` |
| `DSN-10 · No eligible Main — laptop ride` | 15/400 | 15/600 | `#f2f5f9` |
| `DSN-10 · Record only — laptop ride` | 15/400 | 15/600 | `#f2f5f9` |
| `DSN-10 · Cluster — peer catching up — laptop ride` | 15/400 | 15/600 | `#f2f5f9` |
| `DSN-10 · Cluster — read-only ride — laptop ride` | 15/400 | 15/600 | `#6b7686` |
| `DSN-14 · Paused — laptop` | 15/400 | 15/600 | `#f2f5f9` |
| `DSN-14 · Resuming — laptop` | 15/400 | 15/600 | `#f2f5f9` |

`DSN-04 · Target in SIM — laptop ride` already read 15/600 at the same box (unchanged).

## 3 · Verification (re-read in a later call)

- All nine frames read back `next-block/label` **15/600**, box 144×48 at `0,0`, `ha=center`,
  `va=center`, same ink; `Pause` 15/600 on all nine. `next-block` remains 144×48 at `400,20` on
  all nine.
- Page **167 roots** before and after; **626 interactions, 0 dangling** before and after; no frame
  moved, resized, renamed or re-linked.
- Baseline vs after PNG diff per touched frame: identical 1440×900 images except one bbox
  **(458, 850)–(487, 861)** — the `Next` glyph ink only (inside the 400,832–544,880 button), boxes,
  borders and fills untouched.
- Re-exports in `docs/penpot/exports/`, one per touched frame:
  `weight-bar-l03-ride-after.png`,
  `weight-bar-l03-ride-10min-after.png`,
  `weight-bar-dsn10-no-eligible-main-laptop-after.png`,
  `weight-bar-dsn10-record-only-laptop-after.png`,
  `weight-bar-dsn10-peer-catching-up-laptop-after.png`,
  `weight-bar-dsn10-read-only-ride-laptop-after.png`,
  `weight-bar-dsn14-paused-laptop-after.png`,
  `weight-bar-dsn14-resuming-laptop-after.png`.

## 4 · Docs corrected in the same pass

- `coverage-matrix.md`: WKT-12 row and §14.1 — the slot's label is 15/600 on all nine laptop ride
  bars.
- `fixes-2026-12-14-ride-bar-next.md` §5.1 — the weight split open item is closed by this pass.
