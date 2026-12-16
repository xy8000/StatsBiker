# `04 Workout (gauge)` carried two `bottom-bar-2` instances — duplicate removed (2026-12-15)

File `V01.1`, page `Page 1`, **170 roots**, `Dark` active (the export's background reads `#0e1116`).
Card `t_7c2f5439`, found 2026-12-14 while reading `04` for `t_6a7b62ad`. The card's baseline — 167
roots, 596 interactions — is the 2026-12-14 morning reading; the three `DSN-15` state frames
(`t_dad467fb`) landed later that day, so this pass started from **170 roots / 626 interactions**
(507 `navigate-to`, 85 `open-overlay`, 34 `close-overlay`).

## 1 · What was there

`04 Workout (gauge)` (`69e29dba-c200-800d-8009-0c92aab82e55`, 390 × 844 at `0, 1956`, flex column)
had 7 direct children; the last two were both `bottom-bar`, both component instances of
`bottom-bar-2` (`8adcd522-75af-8031-8009-0e7e7414df0d`), both visible, both
`layoutChild.absolute = true`, both at frame-local `0, 756` · 390 × 88:

| copy | id | order in children | node series | `slot-primary` link |
| --- | --- | --- | --- | --- |
| original | `17874b21-de4a-80fc-8009-164caaeb439e` | first (below) | `17874b21…` — the frame's own 2026-12-12/13 batch (same series as `DSN-14 · Paused — phone` = `17874b21-de4a-80fc-8009-1647e1896526`, `DSN-13` and the sheets) | `navigate-to → DSN-14 · Paused — phone` |
| later copy | `57ba5785-8ac5-80e5-8009-159bd90dcbf3` | second (topmost) | `57ba5785…` — the later `DSN-11` export pass (its four phone frames carry the same series) | `navigate-to → DSN-14 · Paused — phone` |

Both carried the same anatomy: `bar` 390 × 88 with `bar-edge` 390 × 1, `slot-secondary` 132 × 56 at
`16, 16` with label `Next` (18/600, `va = center`), `slot-primary` 200 × 56 at `174, 16` with label
`Pause` (18/600, `va = center`).

**Diff of the two copies:** all 7 descendant nodes (`bottom-bar`, `bar`, `bar-edge`,
`slot-secondary`, `slot-secondary-label`, `slot-primary`, `slot-primary-label`) compared on name,
type, visibility, box, fills, strokes, radius, constraints, `layoutChild`, tokens, font
family/size/weight/line-height, alignment, characters and interactions — **identical on every
property**; the only difference was their order in the frame (the later copy drawn on top).

**Page-wide sweep before the edit:** three frames carried two direct-child `bottom-bar`s, not one.
Both `DSN-15` phone state frames cloned from `04` in the `t_dad467fb` pass inherited the duplicate:

- `DSN-15 · Scale after block boundary — phone` (`89889fc9-a668-8022-8009-18b47231c599`) — 2 copies
  (`…c59b` below, `…c59a` on top), 0 interactions on either;
- `DSN-15 · Scale at max — phone` (`89889fc9-a668-8022-8009-18b44d13bc60`) — 2 copies
  (`…13bc62` below, `…13bc61` on top), 0 interactions on either (their inherited links were removed
  in the scale-stepper pass).

`DSN-15 · Scale at min — laptop` carries one laptop `bottom-bar` (not `bottom-bar-2`). The card's
167-root sweep predates the clones.

## 2 · The edit — which copy kept, which deleted

Kept the original `17874b21…` on `04` — older node series, the frame's own batch, already carrying
the documented `Pause` link — and deleted the later `57ba5785…`. Deleted the second (topmost) copy
on each `DSN-15` phone clone as well, same rule (the lower/first copy kept):

| frame | kept | deleted |
| --- | --- | --- |
| `04 Workout (gauge)` | `17874b21-de4a-80fc-8009-164caaeb439e` | `57ba5785-8ac5-80e5-8009-159bd90dcbf3` |
| `DSN-15 · Scale after block boundary — phone` | `89889fc9-a668-8022-8009-18b47231c59b` | `89889fc9-a668-8022-8009-18b47231c59a` |
| `DSN-15 · Scale at max — phone` | `89889fc9-a668-8022-8009-18b44d13bc62` | `89889fc9-a668-8022-8009-18b44d13bc61` |

`remove()` on the three frame-level instance boards succeeded cleanly (no hidden corpse): each
frame went from 7 direct children to 6 and from 91 to 84 subtree nodes — exactly the removed 7-node
bar subtree — read back in a separate call.

## 3 · Read-back (later call, not the write call)

- `04 Workout (gauge)` direct children: `header`, `gauge`, `progress-bar`, `stats`, `spacer`,
  `bottom-bar` (6). One `bottom-bar`, id `17874b21-de4a-80fc-8009-164caaeb439e`, at `0, 756` ·
  390 × 88, visible, `layoutChild.absolute = true`, master `8adcd522-75af-8031-8009-0e7e7414df0d`;
  `slot-secondary` 132 × 56 at `16, 16` (`Next`), `slot-primary` 200 × 56 at `174, 16` (`Pause`),
  both labels 18/600 `va = center`.
- Both `DSN-15` phone clones: 6 direct children, 1 `bottom-bar` at `0, 756` · 390 × 88.
- Page sweep: **170 roots**, **0 frames** with more than one direct-child `bottom-bar`.
- **No other shape moved:** all 170 root boxes identical to the pre-edit snapshot (max delta 0),
  and all 84 remaining nodes per frame identical in `parentX/parentY/width/height` (max box delta
  **0** across 3 × 84 boxes; the only missing nodes are the three deleted 7-node subtrees).
- **Links:** 626 → **625** interactions (506 `navigate-to` + 85 `open-overlay` + 34 `close-overlay`),
  **0 dangling** — every `navigate-to` destination resolves among page shape ids. The one removed
  interaction is the duplicate `slot-primary → DSN-14 · Paused — phone` on the deleted copy; `04`
  keeps its documented 2 links — `cmp / notice-badge → 11 Notice dialog` and `bottom-bar/slot-primary
  → DSN-14 · Paused — phone`. The two clones had 0 interactions before and after. (The card's
  "interactions unchanged (596)" assumed the duplicate carried no link; 625 is 626 minus that one
  duplicate link, nothing else changed.)
- **Pixel proof:** `exports/dup-bar-04-workout-gauge-after.png` is the post-pass export of `04`
  (390 × 844). For a same-run before-baseline, a temporary clone of `04` had the deleted bar
  re-created as an instance clone at `0, 756` (the pre-edit two-bar state) and was exported as
  `exports/dup-bar-04-workout-gauge-preedit-clone.png`; `ImageChops.difference` gives **bbox `None`,
  extrema all 0 — 0 differing pixels** at 390 × 844. The clone frame was deleted afterwards (roots
  170, no `TMP` shape). The duplicate instance was pixel-invisible; the frame renders identically.
- `bottom-bar-2` instances: **24 on frames** (+ the 1 sample in `COMPONENTS` = 25 instance roots)
  after the pass; 27 on frames before (3 duplicate copies deleted).

## 4 · Docs in this pass

- `fixes-2026-12-14-scale-stepper.md` §8: the open finding about the two `bottom-bar-2` copies is
  marked closed with a dated note.
- `component-inventory.md`: dated note on the `bottom-bar-2` instance count (18 is the 2026-12-12
  reading; now 24 on frames + 1 `COMPONENTS` sample).
- No other doc lists `04`'s children as a list; `coverage-matrix.md`'s `WKT-12` / `LIVE-05` rows
  already describe `04` as the two-slot `bottom-bar-2`, which the file now actually is.
