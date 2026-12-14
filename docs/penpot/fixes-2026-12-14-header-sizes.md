# The per-frame header sizes and the `DSN-10` subtitle box — restored 2026-12-14

File `V01.1`, page `Page 1`, 167 roots before and after, `Dark` active. Follow-up to
`fixes-2026-12-13-header-copy.md`: the copy came back on 91 headers, the geometry that died with it
did not. Nothing was drawn; five header instances, one notice band and the thirteen siblings below it
moved, and 0 frames changed box.

| # | item | read | written | export |
|---|---|---|---|---|
| 1 | per-frame type sizes, 5 phone frames | `dsn-12-library-errors.md:89`, `dsn-13-pairing.md:51`, `dsn-10-cluster.md:146` + the 91 header layers | 5 headers: 15/18 + 11/13 (×1), 20/600 + 12/400 (×4) | `exports/header-sizes-dsn-12-phone-after.png`, `…-dsn-13-pair-phone-after.png` |
| 2 | `DSN-10 · Cluster — phone` subtitle box | the 15 frame children, the band's anatomy, the string's wrap at 12/400 | header 48 → **80**, subtitle shown at `+50`, band 64 → **96**, 13 siblings **+12** | `exports/header-sizes-dsn-10-phone-before.png` / `…-after.png` |
| 3 | the `title-block` wrapper in both masters | both masters' trees, `responsive.md` §8 | **no master edit** — the wrapper is recorded as untouchable in `component-inventory.md` | — (3 instances re-read) |

## 1 · Per-frame type sizes — 5 phone frames, 4 documents

**Read.** Three records quote numbers, and they are the only numbers in the file:

| record | what it fixes |
|---|---|
| `dsn-12-library-errors.md:89` | *"the frame sets the title to 15/18 px and the subtitle to 11/13 px at `y 5`/`y 27`, the same pair `DSN-04 · Detail — phone` uses"* |
| `dsn-13-pairing.md:51` | *"the instance is now 20/600 at 47 623 and 12/400 at 47 650 — the pair `DSN-13 · Pair a device` was built with"* (header top 47 600 → **+23 / +50**) |
| `dsn-10-cluster.md:146` | *"the instance is now 20/600 at +23 and 12/400 at +50"* |

**Measured on the canvas, not inferred from names.** A full-tree walk finds **91** header instances
(40 `screen-header-phone`, 51 `screen-header`) and exactly **5** phone headers whose subtitle is
written — 1 `DSN-12 · Library error — phone`, 3 `DSN-13`, 1 `DSN-10 · Cluster — phone`. The other 35
hide their `subtitle` (single-line header, master 24/600 at `0`), so no size override is recorded or
owed for them. The card's `DSN-12 ×2` is one frame here; its laptop twin is `DSN-12 · Library error —
laptop` and its header sits at master geometry like all 51 laptop headers (`24/600` at `0` + `13/400`
at `32` in a 52-high block at `6` — the `master-gaps.md` rule "title `y 6`, subtitle `y 38`"), so no
laptop header lost a documented size.

**The reference the `dsn-12` record points at.** `DSN-04 · Detail — phone` is a hand-built header, not
an instance: `title` 15/600 in an 18-high box at `4`, `subtitle` 11/400 in a 14-high box at `26`
inside its own 358×48 board — the 15/18 + 11/13 pair, 8 px above the board's floor.

**What was written.** The offset is the *block's* offset, and the block now spans the header, so the
documented header offsets are the block offsets:

| frame | header | `title-block` | `title` | `subtitle` |
|---|---|---|---|---|
| `DSN-12 · Library error — phone` | 358×48 (unchanged) | `60,0` 246×48 (was `60,9` 246×30) | **15/600** `y 5` h 18 | **11/400** `y 27` h 13 |
| `DSN-13 · Pair a device — phone` | 358×**72** (was 48) | `60,0` 298×72 | **20/600** `y 23` h 24 | **12/400** `y 50` h 14 |
| `DSN-13 · Enter the code — phone` | 358×**72** | `60,0` 298×72 | 20/600 `y 23` h 24 | 12/400 `y 50` h 14 |
| `DSN-13 · Incompatible peer — phone` | 358×**72** | `60,0` 298×72 | 20/600 `y 23` h 24 | 12/400 `y 50` h 14 |
| `DSN-10 · Cluster — phone` | 358×**80** (was 48) | `60,0` 246×80 | 20/600 `y 23` h 24 | 12/400 `y 50` h 28 |

- **Why the block spans the header.** The block is a `flex row` child with `verticalSizing: fill`, and
  the row's `alignItems: center` re-centres a shorter block: leaving it at 30 put it at `y 21` in a
  72-high header and the title 21 px too low (first attempt, measured). Resizing the block to the
  header's height puts it at `y 0` exactly, so `title.y = 23` *is* header `+23`.
- **Why 72 and 80.** The recorded pair ends at 64 (`50 + 14`) and a 48-high header cannot hold it. 72
  is `64 + 8`, the 8 px bottom pad `DSN-12` uses (content `5…40` in 48); it also restores the frame's
  own 16 px gutter — the pair card starts at `104` = `16 + 72 + 16`. `DSN-10`'s subtitle needs **two**
  lines: the string is 461 px on one line at 12/400 and wraps to 28 px in a 246 box (measured with the
  renderer, see §2), so its box is `50…78` and the header 80.
- `back-block` and `action-slot` are `alignItems: center` children, so they follow the taller header by
  themselves: `back-block` `y 12` in the 72-high and `y 16` in the 80-high header (measured).

## 2 · `DSN-10 · Cluster — phone` — the subtitle is written and now has a box

**Read.** `coverage-matrix.md` §17.3 quotes the CLU-01 discovery sentence; the layer holds
`on WLAN via mDNS · no server, no internet · a peer leaves the list 3 s after it stops advertising`
— **97 characters**, not the card's 103 (the string is otherwise byte-identical to the row).
`dsn-10-cluster.md:146` fixes the pair at `+23` / `+50`. Frame `390×844` at `0, 43392`, header
`16,16`, `notice-band` `16,64` 358×56 (`band-rule` 1 px at `55`, one `cmp / notice-row` 358×44 at
`6`), `MEMBERS` `148`, rows `172 / 236 / 300`, `LEASES` `380`, `REPLICATION` `612`, chip `776`,
`store-line` `806…822` — **22 px to the 844 floor**.

**The string's box, measured.** At 12/400 the renderer wraps it to **2 lines (28 px)** in a 246 box and
the same in 326 — so the master's 246 width is enough and the box, not the width, was the problem. At
the master's 13/400 it needs 3 lines in the same box, which is what the 22:38 inspection saw: the ink
ran over the title and into the band.

**What was written.** Header `358×80` (`16…96`), `title` 20/600 at `+23` (`y 43431…43455`),
`subtitle` **shown**, 12/400, 28 high at `+50` (`y 43458…43486`); header floor `43488`, i.e. the
2 px left under the second line. `notice-band` `64 → 96` (`96…152`), and the thirteen siblings below
it by the header's own delta, so no gap is invented and none is closed:

```
sec-members 148→160 · rows 172→184, 236→248, 300→312 · sec-leases 380→392 · rows 404→416,
468→480, 532→544 · sec-replica 612→624 · rows 636→648, 700→712 · chip 776→788 · store-line 806→818
```

Read-back: band `96…152`, `MEMBERS` `160…176` (8 px), last row `712…776`, chip `788…812`,
`store-line` `818…834` — 10 px to the floor, **0 overlapping pairs**, nothing else on the frame moved.

## 3 · The cause is still in both masters — recorded, not rebuilt

**Read.** `cmp / screen-header` 1440×64: `title-block` `324,6` 1036×52 (flex column) holding `title`
1036×32 at `0,0` (24/600) and `subtitle` 1036×20 at `0,32` (13/400). `cmp / screen-header-phone`
358×48: `title-block` `60,9` 246×30 (no layout) holding `title` 246×30 at `0,0` (24/600) and
`subtitle` 246×16 at `0,21` (13/400, `visible: false`). `responsive.md` §8 names this exact move as
the way per-instance overrides die.

**Decision: no rebuild.** Moving the text out of `title-block` is a structural edit of both masters —
the same event that dropped 91 overrides, and it would now also drop the five size pairs above. The
wrapper is instead **recorded as untouchable** in `component-inventory.md` (both master entries), with
the rule that the block spans the header and that `title`/`subtitle` offsets are header offsets.

**Re-read, 3 instances** (one phone one-line, one phone two-line, one laptop) after the pass:

| frame | `title-block` | `title` | `subtitle` |
|---|---|---|---|
| `01 Home` (phone, one line) | `60,0` 290×48 | 24/600 `Xy8000` at `0` | `Sub-line` at `21`, **hidden** |
| `DSN-13 · Pair a device — phone` (phone, two lines) | `60,0` 298×72 | 20/600 `Pair a device` at `23` | 12/400 `no account · no server` at `50`, shown |
| `L01 Workouts` (laptop) | `718,42` 1080×52 | 24/600 `Workouts` at `0` | 13/400 `5 sessions · 30 to 120 min` at `32`, shown |

## Verified, and what stayed open

- **167 roots** before and after; the eight frames in play keep their boxes byte for byte
  (`DSN-10 · Cluster — phone` `0, 43392 · 390×844`, `DSN-13` at `45996 / 44260 / 45128`,
  `DSN-12` at `11504`, `01 Home` `0, 92`, `L01 Workouts` `438, 36`). **0 frames resized**.
- **5 of 40** phone headers carry a subtitle; all five now carry a documented pair and every one
  renders. 51 laptop headers keep the master's 24/600 + 13/400.
- **Header heights by signature** (measured after the write): `48` ×35 phone (single-line, unchanged),
  `48` ×1 (`DSN-12`, 15/18 + 11/13), `72` ×3 (`DSN-13`), `80` ×1 (`DSN-10`); laptop `64` ×51.
- **Resolved in `t_9cd87488`:** both `DSN-12` headers read the title `Workouts` and the subtitle
  `8 templates` — which is what the operator decided on 2026-12-12 (the count lives in the dialog,
  `4 of 8 templates`). The *"Both headers read `8 templates · 4 could not load`"* line was the
  record's, not the canvas's: `dsn-12-library-errors.md` §Frames and §Rules now say `8 templates`. The
  canvas was not touched, so no geometry moved.
- **Open, recorded before:** `DSN-04 · Detail — phone`'s header is still hand-built (15/600 + 11/400 at
  `4`/`26`) instead of an instance of `cmp / screen-header-phone`; it is the frame the `dsn-12` record
  compares against, and adopting it would decide whether the phone header's one-line default is 24/600
  or 15/600.
