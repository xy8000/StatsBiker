# DSN-04 family — docked bottom zone, then a real flow layout — 2026-12-13 (measured)

File `V01.1`, page `Root Frame`, **165 roots** · **443 links** (403 navigate / 29 open-overlay /
11 close-overlay, **0 dangling** — the 11 close-overlay actions carry no destination by design) ·
page shapes **17 880 → 17 901** (+21 boards, nothing deleted) · **no exports**.

Task t_d4eb55de, after t_4345840d (phone frame flow) and t_dafafe52 (card internals below 358).

Two passes per frame: **dock** the primary button to the documented bottom inset with the
description line 8 px above it, then **flow** — every content child in the flex column, only real
overlays absolute, bottom anchoring by a fill spacer.

## Frames in scope

| frame | canvas | layout before | layout after |
|---|---|---|---|
| `DSN-04 · Detail — repeat 4` | 390×844 | none (7 absolute children) | column, gap 8, pad 16 |
| `DSN-04 · Planned — one tap to detail` | 390×844 | none (7) | column, gap 16, pad 16, 1 overlay |
| `DSN-04 · Pre-start — plan agrees` | 390×844 | none (41) | column, gap 8, pad 16, 9 blocks |
| `DSN-04 · Detail — laptop` | 1440×900 | none (11) | column, gap 8, T104 L264 R24 B40, 2 chrome overlays |
| `DSN-04 · Target in SIM — laptop ride` | 1440×900 | none (11) | column, gap 0, body row inside |
| `DSN-04 · Detail — phone` | 390×844 | column gap 16 (done) | gap 8 — **reconciled**, see below |

## The 8 px gap, and the phone's drift

`fixes-2026-12-13-meta.md` docks the phone's description line **8 px** above the bar (rowGap 8,
meta 748, bar 772). The later full-flow pass (`t_4345840d`) set the frame to the family gap **16**
and the line drifted to 740 → **16 px** above the bar, with nobody re-reading the earlier record.
The card names 8 px as the treatment, so the value is restored family-wide:

- base gap is now `rowGap 8` + `topMargin 8` on every middle child (16 between blocks),
- `0` on the header and on the bar, so description → bar is **8**,
- the phone's own line moved **740 → 748**; bar unchanged at 772.

## Per frame

| frame | primary button (frame-local) | description line | notes |
|---|---|---|---|
| `Detail — phone` | `start-bar` 16,**772** 358×56, inset 16 | 16,**748** 358×16, gap 8 | reconciled to 8 px |
| `Detail — repeat 4` | `start-bar` 16,**772** 358×56, inset 16 | `footer-note` 16,**748** 358×16, gap 8 | was `start`/`start-label` loose at 736 |
| `Planned — one tap` | `start-bar` 16,**772** 358×56, inset 16 | **none exists** | see “no description” below |
| `Pre-start — plan agrees` | `action-bar` 16,**772** 358×56, inset 16 | **none exists** | `cmp / segmented` 16,**722** 176×40 = the documented **10 px** above the row |
| `Detail — laptop` | `action-row` 264,**820** 1152×40, bottom 860 | `source-line` 264,**796** 700×16, gap 8 | inset 40 = as drawn, see deviation 1 |
| `Target in SIM — ride` | `bottom-bar` 0,**812** 1440×88, **inset 0** | **none exists** | full-bleed ride bar = documented exception |

### `Detail — repeat 4`

| child | before | after |
|---|---|---|
| header | 16, 16 48 | 16, 16 48 |
| profile | 16, **84** 240 | 16, **80** 240 |
| plan-controls | 16, 336 182 | 16, 336 182 |
| estimate | 16, **526** 160 | 16, **534** 160 |
| spacer-bottom | — | 16, 710 358×22, `fill` |
| footer-note | 16, **704** 16 | 16, **748** 16 |
| start-bar (new board, holds `start` + `start-label` at 0,0) | 16, **736** 56 | 16, **772** 56 |

The 84/526 were ragged gaps (20 / 12 / 8); flow normalises them to the family 16 and 80/336/534.

### `Planned — one tap to detail`

Same skeleton; `phase-label` (`TODAY`) stays an **absolute frame child** at 300, 22 because
`header` is a component instance and an instance cannot gain children — it is drawn over the
header's own `phase-chip` slot, which is now right-anchored so the pair moves together below 358.

### `Pre-start — plan agrees` — 41 flat children into 9 blocks

A flat column cannot hold rows of five shapes, so the drawn rows were grouped **without moving a
pixel** (each block is a fill-less, non-clipping board; every child keeps its parent-relative box):

| block | box | children |
|---|---|---|
| `header` | 16,16 358×52 | `back`, `title`, `subtitle`, `header-rule` (rule on the bottom edge, 1 px overhang) |
| `plan-card` | 16,84 358×120 | unchanged (already a board) |
| `devices` | 16,220 358×254 | `devices-label` + `device-row-1…4` |
| `device-row-1…4` | 0, 22/82/142/202 358×52 | row rect, name, role, status dot, status |
| `numbers` | 16,494 358×84 | `numbers-label` + `numbers-row` |
| `numbers-row` | 0,20 358×64 | 3 × (`num-cell` + `num-k` + `num-v`) |
| `action-bar` | 16,772 358×56 | `Back` 120 + `GO · 60:00` 226 (gap 12) |

Flow: `header` 16 → `plan-card` 84 → `devices` 220 → `numbers` 494 → spacer **586…712** →
`cmp / segmented` **722** → `action-bar` **772**. The drawn action row sat at 736 (52 px inset)
and moves to 772; the toggle follows from 686 → 722, keeping the documented **10 px** above it.

Constraints (33 writes, no pixel change at base): `header-rule`, `device-row-*`, `numbers-row`
`leftright`; names/roles `left`; status dot and word `right`; `Back` `left`, `GO` `right`.

### `Detail — laptop`

Chrome stays absolute: `nav` 240×900 (`topbottom`, so it follows a taller canvas) and
`cmp / screen-header` 1440×64 (`leftright`). Content column: pad T104/L264/R24/B40.

| child | box |
|---|---|
| `panels` (new board) | 264,104 1152×460 — `profile-panel` 736 at 0, `plan-panel` 392 at 760 |
| `before-start` | 264,588 1152×96 |
| spacer-bottom | 264,692 1152×88, `fill` |
| `source-line` | 264,**796** 700×16 (**was 724**) |
| `action-row` (new board) | 264,820 1152×40 — `Back` 120, `Pre-ride check` 176 at 760, `cmp / button-primary` 200 at 952 |

### `Target in SIM — laptop ride`

`ride-topbar` 0,0 1440×64 → `ride-body` 0,64 1440×748 (`fill`) → `bottom-bar` 0,812 1440×88.
The bar is a **flow child** now, so it stays on the canvas edge at any height; the ride bar running
to the edge is the documented full-screen exception, not a 16 px inset.

`ride-body` is a row (pad 32/32, top 24, gap 32): `ride-left` 360 and `ride-right` 984.

- left column, gap 16 (`interval-queue` `+8`): `stat-power` 128, `stat-target` 68 (144),
  `stat-trio` 96 (228), `interval-queue` 376 (348, `fill`)
- right column, gap 0, pad bottom 24: `graph` 484, `cmp / overview` 64 (+24 → 508),
  spacer `fill`, `session` 104 (596, bottom-anchored)
- `btn-split` + label were frame siblings at 400,832 and are now children of `bottom-bar` at 400,20.

## Growth tests — 21 clones, measured, deleted (0 exports)

| frame | clone | primary button | description | rest |
|---|---|---|---|---|
| `Detail — phone` | 390×927 | y 855, inset 16 | y 831, gap 8 | 0 overlaps, 0 outside |
| | 390×1200 | y 1128, inset 16 | y 1104, gap 8 | 0 / 0 |
| | 320×927 | y 855, **w 288**, inset 16 | y 831, gap 8 | cards 288, 0 / 0 |
| `Detail — repeat 4` | 390×927 | y 855, inset 16 | y 831, gap 8 | 0 / 0 |
| | 390×1200 | y 1128, inset 16 | y 1104, gap 8 | 0 / 0 |
| | 320×927 | y 855, w 288 | y 831, gap 8 | cards 288, 0 / 0 |
| `Planned` | 390×927 | y 855, inset 16 | — | 0 / 0 |
| | 390×1200 | y 1128, inset 16 | — | 0 / 0 |
| | 320×927 | y 855, w 288 | — | chip 214, label 230, 0 / 0 |
| `Pre-start` | 390×927 | y 855, inset 16 | — | toggle 805 (= −10 −40) |
| | 390×1200 | y 1128, inset 16 | — | toggle 1078 |
| | 320×927 | y 855, w 288 | — | toggle 72 (centred), 0 / 0 |
| `Detail — laptop` | 1440×1000 | y 920, inset **40** | y 896, gap 8 | nav 1000, 0 / 0 |
| | 1440×1080 | y 1000, inset 40 | y 976, gap 8 | nav 1080, 0 / 0 |
| | 1920×1000 | y 920, **w 1632** | y 896 | nav 1000, 0 / 0 |
| `Target in SIM` | 1440×1000 | y 912, bottom 1000, inset 0 | — | body 848, 0 / 0 |
| | 1440×1080 | y 992, bottom 1080 | — | body 928, queue 556, 0 / 0 |
| | 1920×1000 | y 912, **w 1920** | — | right column 984 → **1464** |

“0 / 0” = **0 overlaps** and **0 children outside the frame** among the flow children. The only
overlaps anywhere in these frames are the pre-existing intentional ones (chart furniture over its
data layer, progress track under its fill, the rail under the screen header) — **0 new**.

## Deviations and open items

1. **Laptop bottom inset 40 vs the shell's 852.** `laptop-shell.md` says “every bottom bar ends at
   y=852” (a 40-high footer at 812); this frame's action row is drawn at 820 (bottom **860** — 40 px
   from the edge, and exactly 16 px above the content column's documented end at 876). The family
   itself splits 3/3 (L04 Summary, L11 details, DSN-11 Export at 852; L02 Ready to ride, L06 Setup ×2
   at 860). The drawn value was kept and only *anchored*; moving one frame to 852 while three stay
   at 860 is a decision, not a fix.
2. **The ride screen's right column does not grow internally.** `graph` is a 984×484 drawing whose
   plot is absolute; a taller canvas cannot stretch it. The growth therefore lands in the interval
   queue (376 → 556 at 1080) and in the right column's spacer (0 → **204** px between the overview
   strip and the session strip). A height-responsive ride chart is a `chart-panel` variant, a separate
   task — reported, not faked.
3. **Ride width.** `ride-right` fills (984 → 1464 at 1920) so the overview/session strips follow the
   canvas, but `graph` keeps its drawn 984. Same chart-variant task as (2).
4. **`Detail — repeat 4` / `Planned` carried a 20 / 12 / 8 px gap rhythm** and 84 / 526 offsets; they
   are normalised to the family 16 gap and 80 / 336 / 534. Box-only, inside the frame.
5. **`Pre-start`'s header, device rows and numbers are hand-built**, while `cmp / screen-header-phone`
   and `cmp / device-row-tile` exist. Adoption is a separate pass (it rewrites the drawn boxes) —
   flagged, not done. → card `t_55d0c002`.
   **Adopted 2026-12-14** (`fixes-2026-12-14-dsn04-prestart-adoption.md`): the header is the
   `screen-header-phone` instance at `16,16` 358 × **48** (two-line override 15/18 + 11/13 in a
   `title-block` that spans the header) and the four rows are `device-row-tile` instances 358 × 48
   inside their unchanged 52-high cards; **0 hand-built copies of either master left**. The column below
   the header moves up 4 px (`plan-card 84 → 80`, `devices 216`, `numbers 490`), the bottom zone stays.
   The numbers strip has **no master** (`stat-trio` is 360 × 96, a different control) and stays with
   `t_3201ef16`.
6. **Below 358 the `Pre-start` frame is only partly adaptive.** Device rows adapt (status cluster
   right-anchored), but the numbers strip keeps 3 × 112 + 2 × 10 = 356 (cell 3 ends 68 px outside a
   288-wide card) and `plan-card`'s internals keep their widths (`plan-rule` 342, `plan-edit` ink 338).
   The estimate-strip recipe from t_dafafe52 (equal `fill` columns) is the known fix. → card `t_3201ef16`.
   The rows no longer carry a right-anchored status cluster — since 2026-12-14 they are 48-high
   `device-row-tile` instances (dot in the left gutter, `state` right-aligned at 246…342), so the
   adaptation noted here for the strip is the only part left.
   **Fixed 2026-12-14** (`fixes-2026-12-14-dsn04-prestart-below358.md`): the strip is a flex row of
   three equal `fill` columns (`columnGap 10`, `rightPadding 2` → 112 per cell at 390, delta 0;
   88.67 at a 288 card), `plan-card`'s five inner children are `leftright`/`right` so the card keeps
   its 20/16 insets at any width, and `action-go` is `leftright` — at 288 it had overlapped `Back`
   by 58 px. At 320 × 927 the `numbers` and `plan-card` blocks measure 0 shapes / 0 inks outside
   their card. Two overhangs remain in the masters adopted by `t_55d0c002` (the four tile instances
   keep 358 in a 288 card and clip their `state` word; the header's `title-block` override pins 246
   at a 288 instance) — filed as their own card, master-level, delta 0 at 358.
7. **The phone family's chart x-labels do not rescale below 358.** In the chart's data layer the rects
   scale (`segment` 11.5 → 8.9 at 320 ✓) but text boxes do not: `axis-end` (“60 MIN”) keeps its drawn
   x, so its ink ends at 310.5 in a 242-wide plot — 56.5 px outside the 288-wide card. Pre-existing
   from t_dafafe52, measured on a fresh clone, **not** touched here. → card `t_476972bb`.
   **Not reproducible 2026-12-14** (`fixes-2026-12-14-dsn04-chart-xlabels.md`): all three phone cards
   carry `scale` on every axis text and the labels do follow the plot — at 320 `axis-end` reads
   194.3 · 46.5 with its ink ending **13.7 px inside** the 288 card (at 288: 168.6 · 40.4, 13.4 px
   inside). `310.5` is the drawn, unscaled box edge (`250.5 + 60`), i.e. the base copy read as if it
   were the clone's; `0` text inks and `0` painted shapes outside the card at 320 and 288, 0 new
   overlaps, no canvas change, 167 roots / 596 interactions. The card `t_476972bb` is closed by
   measurement, not by an edit.

## Verification

- Coordinates read back in calls **separate** from the writes (base values above).
- 21 clones created at the sizes in the growth table, measured, deleted; page back to **165 roots**.
- Frame boxes unchanged: 390×844 (×4) and 1440×900 (×2) — **0 resized**.
- Prototype links **443** before and after, destinations resolved against the page (0 dangling).
- **No exports** — all numbers read from the canvas.
