# Ride bars: the block action reads `Next` everywhere — 2026-12-14 (measured)

File `V01.1`, page `Page 1`, 167 roots, `Dark` active. WKT-12 allows one block action on every ride
screen, `Next`, and forbids `Previous`; `Split` is not a control anywhere (the §8 plan structure is a
repeat group). Three frames were named by the card; a page-wide sweep found **six** laptop ride bars
that still carried the older label on the same `bottom-bar/next-block/label` text, plus one stray
`Split` control on `DSN-04 · Target in SIM`. All six labels and the control are fixed.

## 1 · The six `next-block` labels

Every bar already had the family geometry — `pause` 168×48 at `32,20`, `next-block` 144×48 at
`400,20` — except `DSN-04 · Target in SIM`, where `next-block` sat at `584,20` behind the `Split`
placeholder. Only the `label` text was written; box, size, weight and ink are as they were.

| frame | before | after | label ink |
|---|---|---|---|
| `L03 Ride — 10 min` | `Skip` at `400,20`, 15/400 | `Next`, same box | `#f2f5f9` on `#0e1116` |
| `DSN-04 · Target in SIM — laptop ride` | `Skip` at `584,20`, 15/600 | `Next` at `400,20`, 15/600 | `#f2f5f9` |
| `DSN-10 · No eligible Main — laptop ride` | `Skip` at `400,20`, 15/400 | `Next`, same box | `#f2f5f9` |
| `DSN-10 · Record only — laptop ride` | `Skip` at `400,20`, 15/400 | `Next`, same box | `#f2f5f9` |
| `DSN-10 · Cluster — peer catching up — laptop ride` | `Skip` at `400,20`, 15/400 | `Next`, same box | `#f2f5f9` |
| `DSN-10 · Cluster — read-only ride — laptop ride` | `Skip` at `400,20`, 15/400, dimmed | `Next`, same box, dim unchanged | `#6b7686` on `#1b222c` |

`L03 Ride` already read `Next` (unchanged); `DSN-14 · Paused` / `· Resuming — laptop` already read
`Next` (unchanged). `Pause` labels, `pause` fills (`#5b8cff`, or `#1b222c` on the read-only frame),
the `device-chips` row and the `cmp / segmented` ERG/SIM instance were not touched.

## 2 · `DSN-04 · Target in SIM` — `Split` placeholder removed, `Next` into the 400 slot

Read before the write: `btn-split` rectangle `400,20` 168×48 `#212936`, `btn-split-label` text
`400,20` 168×48 15/600 `#f2f5f9`, `next-block` at `584,20` 144×48 — i.e. the 400 slot carried a
button of its own, not an `End` (no `End` exists in any laptop ride bar since the 2026-12-12 sweep, see
`dsn-14-paused.md` §"The phone has no back control"). Both `Split` shapes had no interaction. Deleted
them and moved `next-block` `584 → 400`: the bar is now `top-border` · `pause` 168×48 at `32,20` ·
`device-chips` 304×32 at `920,28` · `cmp / segmented` 176×40 at `1240,24` · `next-block` 144×48 at
`400,20` — identical to `L03 Ride`, `DSN-14` and the four `DSN-10` ride frames.

## 3 · Verification

- Page **167 roots** before and after; **596 interactions, 0 dangling** before and after; no frame
  moved, resized or re-linked.
- Text sweep of all 167 roots after the pass: **0 `Skip`**, **0 `Split` controls**. Remaining `Split`
  strings are data and design-system copy: `interval-queue/split-name` = `Split · manual` (7 laptop
  frames) or `Split · from Pixel 8` (read-only ride), and two `Foundations` lines.
- Remaining `skip` in the file: `DSN-07 · Audit log — laptop` `Skipped — already at destination … ·
  skipped` (SYNC-04 upload log) and the read-only ride's rail cause line (open item 3).
- `next-block` geometry read back on every one of the six bars: `400,20`, `144×48`, label 15/600
  (`DSN-04`) / 15/400 (the five `L03`-family copies — see open item 1), `va = center`.
- Re-exports in `docs/penpot/exports/`, one per touched frame, read as `Pause` + `Next`:
  `next-bar-l03-ride-10min-after.png`,
  `next-bar-dsn04-target-in-sim-laptop-after.png`,
  `next-bar-dsn10-no-eligible-main-laptop-after.png`,
  `next-bar-dsn10-record-only-laptop-after.png`,
  `next-bar-dsn10-peer-catching-up-laptop-after.png`,
  `next-bar-dsn10-read-only-ride-laptop-after.png`.

## 4 · Docs corrected in the same pass

- `coverage-matrix.md`: WKT-12 row and §14.1 (L03 bar reads Pause · Next, no `End` in any laptop
  ride bar; `07` carries `Pause` only; the 2026-12-14 rename); CLU-10 row and §17.2 (two ride
  controls, `Next` dimmed, no `End`); §25 table (peer catching up `Pause` `Next`); §14.3 (the open
  `Split` covering the phone switch is gone from the file).
- `dsn-10-cluster.md`: the read-only ride table row and the peer-catching-up table row.
- `fixes-2026-12-13-four.md` §1: label column reads `Next`, the removed placeholder is marked
  removed, and a dated note records the 2026-12-14 pass; every 2026-12-13 box/size/ink number kept.

## 5 · Open, recorded rather than hidden

1. **Weight split in the slot — closed 2026-12-14 (`t_e7ed43d7`).** `DSN-04`'s `Next` was 15/600
   (the 48-high ramp, `fixes-2026-12-13-four.md` §1), while the other eight laptop ride bars —
   `L03 Ride`, `L03 Ride — 10 min`, the four `DSN-10` ride frames and `DSN-14 · Paused` /
   `· Resuming` — drew the same `next-block/label` at **15/400** next to a 15/600 `Pause`. The file
   sweep found no 15/400 48-high secondary button, so 15/600 is the ramp: all eight were raised to
   15/600 (`fixes-2026-12-14-ride-bar-weight.md`).
2. **`LIVE-05` evidence cell.** `coverage-matrix.md` LIVE-05 still says `04` and `L03 Ride` carry a
   `Split` button and cites the interval-list row as its evidence. No frame carries a `Split` control
   (sweep above), so the row's `shown` status rests on a control that does not exist; the conflict
   between LIVE-05 (`must`, manual split action) and WKT-12 (one block action) needs an operator
   decision — filed as a follow-up rather than rewritten here.
   **Closed 2026-12-14 (`t_6a7b62ad`):** the operator withdrew `LIVE-05` entirely — an athlete can
   never split a block; `WKT-12` stands (`Next` only, more repeats `WKT-06`, a scale change `WKT-29`
   is not a block split). The matrix row is `withdrawn`; the split rows and copy still drawn then
   were removed in `t_fc55c07f`.
3. **Rail cause line on the read-only ride — closed 2026-12-15 (`t_4f9d2049`).** `pause, skip and
   target arrive within 1 s · last: skip to interval 6, 0.4 s ago` named the mirrored block action
   `skip` in lower-case prose. Left as drawn by this pass: it is a log sentence, not a control label,
   and `Next` has no verb form. **Closed 2026-12-15 (`t_4f9d2049`):** the operator chose
   `pause, Next and target arrive within 1 s · last: Next → interval 6, 0.4 s ago` (no quotes);
   written on the `cause` text only — box 700×14 at `24,25`, 11/400 `#a7b1c0`
   (`color.text.secondary`) untouched, ink 330.63 wide. Page sweep after the write: the only `skip`
   left is `DSN-07 · Audit log — laptop` (SYNC-04 upload log). Export
   `exports/cause-next-dsn10-read-only-ride-laptop-after.png`; the three quotes read the new wording.
