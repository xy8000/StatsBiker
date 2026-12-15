# Six two-line phone frames — frame-level constraints, header at 288 (2026-12-15)

File `V01.1`, page `Root Frame`, **170 roots**, **625 interactions** (506 navigate-to · 85
open-overlay · 34 close-overlay), **0 dangling**. Task `t_0f3da8d8`, follow-up to
`t_a8d34c33` (`fixes-2026-12-14-dsn04-phone-header-siblings.md` §4). All six frames still read
`390 × 844` at their drawn `x/y`; no master edited, no export files, **0 new canvas roots**.

Frames: `DSN-12 · Library error — phone`, `08 Setup · Continue — phone`,
`DSN-13 · Pair a device — phone`, `DSN-13 · Enter the code — phone`,
`DSN-13 · Incompatible peer — phone`, `DSN-10 · Cluster — phone`.

## 1 · Mechanism — constraints on the layout-less frames, not flex

`frame.flex` was `null` on all six and every child was absolute with
`constraintsHorizontal = left`. The frames are now **constraint-driven** (still `flex === null`):
each direct child that spanned the 16 px column is `leftright` (right inset 16 kept), full-bleed
surfaces are `leftright`, vertical anchors are `bottom` (bars, fade) or `topbottom` (scrims), and
the header instance is `leftright`. Inside the header the flex row does the rest once
`title-block` is `fill` / `fill`.

Constraints rather than a frame flex column because the six frames hold hand-built absolute
bodies (DSN-12's 5 chart previews with ~115 shapes, the 6-cell code card, the fixed rows):
constraints answer only the resize and leave every drawn box untouched at 390. No layout child,
no flow order and no `rowGap` changed.

Per-frame writes (all property writes, no `resize`):

| frame | frame children | inside blocks |
|---|---|---|
| `DSN-12 · Library error — phone` | `header`, `lib-label`, `lib-rule`, `row-own`, `workout-list`, `dialog` `leftright`; `fade-bottom` `leftright` + `bottom`; `scrim` `leftright` + `topbottom` | header `title-block` `fill`/`fill`; row cards `name`/`desc`/`meta`/`preview` `leftright`; in each `preview` the `seg-*` / `seg-top-*` bars and `axis-y` **`scale`** (`axis-max`/`axis-zero` stay `left`); `workout-list` headings/rules/rows `leftright`; dialog `title`/`count`/`rule`/`action` and the action `label` `leftright` |
| `08 Setup · Continue — phone` | header `leftright`; 3 rows `leftright`; `bottom-bar` `leftright` + `bottom` | header `title-block` `fill`/`fill`; each row's `status` `right` (keeps 20 px right inset; ink right edge 284 at 320); `bar-edge` `leftright`; `slot-primary` `right` (104…304 at 320, 200 wide, 16 inset) |
| `DSN-13 · Pair a device — phone` | header `leftright`; `pair-card` `leftright`; `pair-what-label` / `pair-what-3` `leftright` | header `title-block` `fill`/`fill`; `qr` **`center`** (95 → 60, 168 wide); `code-label` / `pair-code` / `code-meta` `leftright` (326 → 256) |
| `DSN-13 · Enter the code — phone` | header `leftright`; `code-card` `leftright`; `code-scan-link` `leftright`; `cmp / bottom-bar-2` `leftright` + `bottom` | header `title-block` `fill`/`fill`; `code-cell-1…6`, `code-caret`, `code-attempts` **`scale`**; `code-digit-1…4` `leftright` (centred in the 32.2-wide cells); bottom-bar `bar` `leftright` (slots are flex children already) |
| `DSN-13 · Incompatible peer — phone` | same as Enter, plus `scrim` `leftright` + `topbottom`, `cmp / notice-dialog` `leftright` | same as Enter, plus notice-dialog `action-primary` / `action-secondary` `layoutChild.horizontalSizing = 'fill'` (they shrank 326 → 256 with the dialog) |
| `DSN-10 · Cluster — phone` | header `leftright`; `notice-band` `leftright`; `sec-members` / `sec-leases` / `sec-replica` / `store-line` `leftright`; 7 `cmp / cluster-row-phone` `leftright` | header `title-block` `fill`/`fill`; `band-rule` and `cmp / notice-row` `leftright` (the notice-row is a flex row; its text block fills) |

`cmp / screen-header-phone`: **all 52 copies now carry `title-block` `fill`** (0 `fix` blocks
remain; the 12 wider-block copies plus the six two-line frames). `title`/`subtitle` already
`leftright` from `t_a170dc5b` (`fixes-2026-12-15-phone-header-master-constraints.md`).

## 2 · Restored at pass start — the six headers' `title-block` spans were missing on four frames

When the pass began (after `t_a170dc5b`'s master edit at 07:25) `DSN-12` and the three `DSN-13`
frames read `title-block` at the master's 30-high box, centered in the taller header
(`60, 9 · 246 × 30` in the 48; `60, 21 · 246 × 30` in the 72), while the per-frame `title` /
`subtitle` offsets (5/27, 23/50) were still overrides. The rendered result: titles 9 / 21 px low
and **the `DSN-13` subtitles clipped away** — subtitle box at header-local +71 in a 72-high
clipped header, its `textBounds` bottom `46097.57` against a header floor `46084.00`
(+13.57 px); a 390 export showed no subtitle at all. That contradicts
`fixes-2026-12-14-header-sizes.md` (`title-block` `60, 0` 246 × 48 and `60, 0` 298 × 72) and the
card's "preserve every per-frame box".

`title-block` `fill` / `fill` on the four headers restores the documented boxes — 246 × 48
(`DSN-12`) and 298 × 72 (`DSN-13` ×3) at `60, 0`, `08 Setup` stays 290 × 48 at `16, 0`, `DSN-10`
stays 246 × 80 at `60, 0`. **390 deltas, complete list** (baseline snapshot before the write,
read back in a later call; 299 + 26 + 106 + 31 + 49 + 73 descendants):

| frame | changed nodes at 390 | before → after |
|---|---|---|
| `DSN-12` | `title-block` | header-local `y 9 → 0`, `h 30 → 48`; `w 246` kept |
| | `title`, `subtitle` | `y −9` (frame-local 30 → 21, 52 → 43); box width 246, ink width/copy unchanged |
| `DSN-13` ×3 | `title-block` | header-local `y 21 → 0`, `w 246 → 298`, `h 30 → 72` |
| | `title`, `subtitle` | `y −21`; box width `246 → 298`; ink x 76 and ink widths unchanged |
| `08 Setup`, `DSN-10` | — | **0 diffs** on every descendant |

Every other descendant in the four restored frames also reads **delta 0**; nothing else moved.

## 3 · Read-back at 390 (header-local boxes, frame-local inks)

| frame | header | `title-block` | `title` | `subtitle` | inks (x × y) |
|---|---|---|---|---|---|
| `DSN-12 · Library error — phone` | `16, 16` 358 × 48 | `60, 0` 246 × 48 | 246 × 18 @ `0, 5` 15/600 | 246 × 13 @ `0, 27` 11/400 | title 76–137.74 × 20–40.04; subtitle 76–130.06 × 42.28–56.52 |
| `08 Setup · Continue — phone` | `16, 16` 358 × 48 | `16, 0` 290 × 48 | 290 × 18 @ `0, 5` 15/600 | 290 × 13 @ `0, 27` 11/400 | 32–142.51 × 20–40.05; 32–142.64 × 42.28–56.52 |
| `DSN-13 · Pair a device — phone` | `16, 16` 358 × 72 | `60, 0` 298 × 72 | 298 × 24 @ `0, 23` 20/600 | 298 × 14 @ `0, 50` 12/400 | 76–184.30 × 37.65–64.35; 76–186.04 × 65.03–80.57 |
| `DSN-13 · Enter the code — phone` | `16, 16` 358 × 72 | `60, 0` 298 × 72 | 298 × 24 @ `0, 23` 20/600 | 298 × 14 @ `0, 50` 12/400 | 76–200.39 × 37.64–64.34; 76–217.41 × 65.03–80.57 |
| `DSN-13 · Incompatible peer — phone` | `16, 16` 358 × 72 | `60, 0` 298 × 72 | 298 × 24 @ `0, 23` 20/600 | 298 × 14 @ `0, 50` 12/400 | 76–200.40 × 37.65–64.35; 76–217.41 × 65.03–80.57 |
| `DSN-10 · Cluster — phone` | `16, 16` 358 × 80 | `60, 0` 246 × 80 | 246 × 24 @ `0, 23` 20/600 | 246 × 28 @ `0, 50` 12/400 | 76–137.27 × 37.65–64.35; 76–308.49 × 65.03–94.57 (2 lines) |

The documented type pairs hold: 15/18 + 11/13 (`DSN-12`), 20/24 + 12/14 (×3 `DSN-13`),
20/24 + 12/28 (`DSN-10`); `08 Setup` keeps 15/18 + 11/13. All subtitles render.

## 4 · 320 × 927 clones — six clones created, measured, deleted

Clones at `6000, 25000 + 2000·i`, resized `320 × 927`, measured in a separate call, removed;
page back to **170 roots**, 0 `TMP-`. Header in every frame: `16, 16` **288** wide (frame
right inset 16; `back-block` 0…44, `action-slot` 244…288 when shown, `title-block` to the right
edge where the slot is hidden).

| frame | header | `title-block` | title / subtitle box w | 320 audit vs 390 | overlaps (390 → 320) |
|---|---|---|---|---|---|
| `DSN-12 · Library error — phone` | 288 × 48 | `60, 0` 176 × 48 | 176 / 176; ink 76–137.74 / 76–130.06, inside | 3 shapes / 7 inks = **same as 390** (below) | 546 → 547 (+1, below) |
| `08 Setup · Continue — phone` | 288 × 48 | `16, 0` 220 × 48 | 220 / 220; ink 32–142.51 / 32–142.64, inside | **0 / 0** | 0 → 0 |
| `DSN-13 · Pair a device — phone` | 288 × 72 | `60, 0` 228 × 72 | 228 / 228; ink 76–184.30 / 76–186.04, inside | **0 / 0** | 9 → 9 |
| `DSN-13 · Enter the code — phone` | 288 × 72 | `60, 0` 228 × 72 | 228 / 228; ink 76–200.39 / 76–217.41, inside | **0 / 0** | 3 → 3 |
| `DSN-13 · Incompatible peer — phone` | 288 × 72 | `60, 0` 228 × 72 | 228 / 228; ink 76–200.40 / 76–217.41, inside | **0 shapes**; 2 inks = same as 390 (`mark` +0.21, `notice-title` +0.18 metric) | 20 → 20 |
| `DSN-10 · Cluster — phone` | 288 × 80 | `60, 0` 176 × 80 | 176 / 176; title 76–137.27 inside; **subtitle 3-line overflow, see §5** | 0 shapes; 1 pre-existing metric ink + subtitle +5.57 | 0 → 0 |

- **Body blocks follow the frame at 320**: `pair-card` 288 (qr centred 60…228, code boxes
  256), `code-card` 288 (6 cells scaled 32.2 wide at x 23.3 / 65.2 / 107.0 / 148.8 / 190.7 /
  232.5, caret 1.6 at 205.9, attempts 236.5 at 12.9; digits 32.2 centred), 3 Setup rows 288
  (`status` 128…268, right-aligned ink ends 284, 20 inset), notice band 288, cluster rows 288
  (master's `name`/`meta` fill, `state` right), DSN-12 rows/cards 288 with previews 256
  (`seg-*` compressed by the width factor, `axis-y` at 21.2).
- **Height 927**: `scrim` 320 × 927 (DSN-12, Incompatible); bottom bars at `0, 839` 320 × 88
  flush to the floor (Setup, Enter, Incompatible); `fade-bottom` at `16, 879` 288 × 33 (15 px
  inset kept). No block overflowed the 320 × 927 frame.
- **Painted shapes / text inks outside their blocks**: `0 / 0` on Setup, Pair, Enter;
  `0 / 2` metric-only on Incompatible (0.21 and 0.18 px font-box overshoot, identical at 390);
  `3 / 7` on DSN-12, identical to 390 — the 3 are `row-sweet-spot`, `rule-120`, `row-long-ride`
  extending past the 546-high `workout-list` box (clipped list rows by design at 390), the 7
  are 0.72 px metric overshoots of 11 px axis/heading text in 12/14 boxes; `0 / 1` pre-existing
  metric on DSN-10 left, plus §5. No new overhang was introduced on any frame.
- **Overlaps** (visible painted pairs, ancestors excluded): counts above, **0 lost**. The one
  new pair on DSN-12 is `scrim ~ workout-list/rule-120`: a clipped list child below y 844 that
  the taller 927 clone brings into the frame under the full-bleed scrim. No content-vs-content
  new pair.
- **Links**: each frame carries 0 interactions (before and after; on the clones too). Page
  625 interactions / 0 dangling, unchanged.

## 5 · `DSN-10` subtitle needed 3 lines at 176 and clipped 5.57 px — resolved 2026-12-15

At 320 the header gives `title-block` 176 px (`288 − 44 back − 16 − 8 − 44 slot`). The 97-char
subtitle `on WLAN via mDNS · no server, no internet · a peer leaves the list 3 s after it
stops advertising` is 461 px single-line at 12/400 and drew 2 lines in 246; at 176 it wraps to
**3 lines** — `textBounds` frame-local `(76, 58.03)` 170.63 × 43.54, bottom **101.57** against
the 80-high title-block floor **96** (+5.57 px). `cmp / screen-header-phone` clips its content,
so the third line is cut by the header floor (the 390 render is unaffected and keeps its 2
lines, ink 65.03–94.57 inside 96).

Not fixable inside this card's rules: type size is fixed at 12/400 (R5), the 80 header / frame
box is preserved, and Penpot has no ellipsis/line-clamp on a text layer. Options for the
operator: shorten the copy (the 4-line clamp is ~120 chars; dropping `no server, ` or the
trailing sentence gets 2 lines at 176), give `DSN-10` a taller header at Compact, or accept
the 3-line cut. **Follow-up card filed**; everything else on the frame passes.

**Resolved 2026-12-15 (`t_47a4b460`):** the operator chose option **A2** — shorten the copy to
`on WLAN via mDNS · no server, no internet`, no header-height change. Measured back: 1 line at 390
(ink `72.03–87.57`, 210.57 wide) and 2 lines at 176 on a 320 × 927 clone (ink `65.03–94.57`,
1.43 px inside the 96 floor, 0.68 px below the title ink). Rule and full numbers:
`fixes-2026-12-15-dsn10-phone-subtitle.md`; rule in `responsive.md` §8.

**Also measured and closed 2026-12-15 (`t_54cda024`)**: `cmp / bottom-bar-2`'s `slot-primary` was
the flex `fill` term, so at 320 it read 130 wide (16 | 132 | 26 | 130 | 16) instead of 200. The
master now keeps `slot-primary` `fix` 200 and lets `slot-secondary` (`fill`, `maxWidth 132`) absorb
the below-390 shrink — 16 | 62 | 26 | 200 | 16 at 320, floor 320 — with the 390 read delta 0; see
`fixes-2026-12-15-bottom-bar-2-below-390.md`.

## Verification

- Baseline snapshot of all six subtrees (584 descendants) taken before the write; diffed in a
  **later** call: only the §2 restoration nodes moved at 390.
- All six frames' headers and bodies re-measured on fresh 320 × 927 clones in calls separate
  from the write and from the clone creation; clones deleted; 170 roots, no `TMP-`.
- Page 625 interactions (506 / 85 / 34), 0 dangling; six frame boxes `390 × 844` unchanged at
  `0, 11504 / 66168 / 45996 / 44260 / 45128 / 43392`; 0 frames resized; 52 phone header copies
  all `title-block` `fill`.
- No export files written to `docs/penpot/exports`.
