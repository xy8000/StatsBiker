# DSN-03 · Notice expanded — laptop: the popover goes, the screen becomes a flow column

**Decision (operator, 2026-12-13).** The ERG target-not-taken popup on this screen is not necessary —
the reserved notice row already states it. Remove the popup, keep the notice row and keep the
expanded notice content; then make the whole screen a flow layout.

## What was removed

The `cmp / notice-card` instance (Tone = warning), 288 × 236 at graph-local `12, 64` — 12 shapes:

| # | Layer | Box (parent-relative) |
| ---: | --- | --- |
| 1 | `cmp / notice-card` (instance root) | 288 × 236 |
| 2 | `severity-stripe` | `0, 0` · 3 × 236 |
| 3 | `severity-icon` | `16, 20` · 16 × 16 |
| 4 | `ERG target not taken` (title text) | `40, 18` · 232 × 20 |
| 5 | `phase` — `PHASE · WARM-UP` | `16, 46` · 256 × 14 |
| 6 | `body` — `The trainer took 203 W but power did not follow for 28 s.` | `16, 68` · 256 × 74 |
| 7 | `action-pair` | `16, 156` · 256 × 32 |
| 8 | `action-pause` + 9 `label` (`Pause`) | `0, 0` · 124 × 32 |
| 10 | `void-sim` (hidden) + 11 `label` (`Sim`) | `132, 0` · 124 × 32 |
| 12 | `caption` (hidden) — `cleared automatically in 8 s` | `16, 200` · 256 × 14 |

The component master `cmp / notice-card` (`COMPONENTS`, 4 `Tone` variants) is untouched and back at
0 instances — the popover home recorded in `component-inventory.md` §`cmp / notice-card` is withdrawn,
not deleted.

## What was kept

- The reserved band `rail` 984 × 48 at graph `0, 0` with `rail-rule` and `notice-row · warning`
  (740 × 44 at `12, 6`: `state-hit` 44 × 44 with the 8 px amber dot, `text-block` with label + cause)
  and its `action-pause` 96 × 32 at `772, 12`.
- **The expanded content, moved into the row** (no new text — the card's own strings): label
  `ERG target not taken`, cause `The trainer took 203 W but power did not follow for 28 s.`
  Before this pass the row still carried the clone's stale copy (`Stale · 18 s` /
  `last sample 18 s ago`), which is why the screen seemed to say two different things; the four
  sibling laptop rail frames keep that copy unchanged.
- `phase` (`PHASE · WARM-UP`) is gone with the card: it is a caption the visual does not need, and
  the card was its only home.

## Flow layout

Frame → column, 3 children:

| Layer | Sizing | Box at 1440 × 900 |
| --- | --- | --- |
| `cmp / ride-topbar` | fix 64 / fill w | `0, 0` · 1440 × 64 |
| `ride-body` (new) | fill h / fill w | `0, 64` · 1440 × 748 |
| `bottom-bar` | fix 88 / fill w | `0, 812` · 1440 × 88 |

`ride-body` → row, padding 32/32/24/0, column gap 32:

| Column | Box | Sizing |
| --- | --- | --- |
| `stats-column` (new) | `32, 24` · 360 × 724 | fix w, fill h |
| `chart-column` (new) | `424, 24` · 984 × 724 | fill w, fill h |

- `stats-column` → column: `stat-power` 0, `stat-target` +16, `stat-trio` +16, `interval-queue` +24
  (top margins, no gap) → page `88 / 232 / 316 / 436`, unchanged.
- `chart-column` → column: `graph` 0, `overview` +24 at 508, `session` +24 at 596,
  `spacer-chart` (new) last, vertical fill — 24 high at 900, 124 at 1000.
- `bottom-bar` → row, padding 32/24, column gap 16, `alignItems: center`:
  `pause` `32, 20` 168 × 48, `spacer-bar` (new) `216, 44` 688 × 1 fill, `device-chips`
  `920, 28` 304 × 32, `cmp / segmented` `1240, 24` 176 × 40. `top-border` is the bar's only
  absolute child (real overlay, 1440 × 1 at `0, 0`) and stays absolute.

Absolute layers left in the frame tree: `bottom-rule`, `unit`, `zone-bar`, `progress-fill`,
`state-hit`, `top-border` — all hairlines/suffixes/hit areas that belong to their masters.

## Verification (read back in calls after the writes)

- **Delta 0 at 1440 × 900**: every content box matches its pre-edit page coordinate — stats
  `470,9700 / 9844 / 9928 / 10048`, graph `862,9700`, overview `862,10208`, session `862,10296`,
  bar `438,10424`; frame box unchanged (1440 × 900.00002, height moved by the resize round-trip only).
- **Grown height 1440 × 1000**: bar `0, 912` (bottom-anchored), `ride-body` 848, columns 824,
  `spacer-chart` 700 → 824 (124 high); nothing clipped, no child outside the frame.
- **Overlaps**: 0 among the frame's children, `ride-body`'s columns, the stats column, the chart
  column and the bar's row — before and after.
- **Links**: 443 page interactions before and after (443 shapes, 0 in this frame). The card's `488`
  does not match the file; that deficit predates this task (`t_4a698e2d`).
- **No export** was taken for this pass.
