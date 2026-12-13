# Foundations — what the file actually uses

Board `Foundations` on `COMPONENTS`, page `Root Frame`, file **V01.1**
(`00e9f26f-4723-80b4-8009-1257d78cb557`). `5054, 92` · `1180 × 4514`, 48 px right of
`COMPONENTS` (its right edge is `5006`). Measured 2026-12-13, theme `Dark`.

Every number below is a page-wide read, not a value copied from the style guide:
7,235 text layers on the 163 screen roots (plus 854 inside `COMPONENTS`), 6,457
shapes carrying a radius, 13,864 token-bound fills, 18 raw fills, 1,586 spacing
values, 0 shadows. Board children 507, **0 overlapping boxes**, 0 children outside
the board, page roots **164 → 165** (the new board is the only addition; the 164
existing roots are byte-identical in bounds: page extent `0…5006` unchanged),
library components 62.

Read it as: *this is the ramp the screens are built on, and here is where it
drifts.* The style guide's declared palette, type tokens and space tokens are in
`docs/style-guide.md`; this page is the measurement of the same file.

## Type — 28 size/weight pairs

`px` and `line-height` are the shape's own (`fontSize`, `lineHeight × fontSize`).
All 8,037 Latin layers are `sourcesanspro`; 52 layers are `Noto Emoji` glyphs.

| size/weight | px | lh (px) | uses | note |
|---|---|---:|---:|---|
| 11/400 | 11 | 13.2 | 1,922 | caption, axis, unit — the floor |
| 13/400 | 13 | 15.6 | 1,173 | table / secondary row |
| 12/600 | 12 | 14.4 | 830 | chip, tab, overline |
| 12/400 | 12 | 14.4 | 513 | small body |
| 11/600 | 11 | 13.2 | 429 | overline in caps |
| 15/600 | 15 | 18 | 414 | button label, bar title |
| 24/600 | 24 | 28.8 | 331 | screen title |
| 13/600 | 13 | 15.6 | 312 | dense label |
| 15/400 | 15 | 18 | 311 | body |
| 18/400 | 18 | 21.6 | 257 | body large |
| 18/600 | 18 | 21.6 | 255 | section title |
| 16/600 | 16 | 19.2 | 127 | **no token** |
| 32/600 | 32 | 38.4 | 109 | summary metric |
| 26/400 | 26 | 31.2 | 101 | **no token** (ride chart) |
| 64/700 | 64 | 76.8 | 37 | display metric |
| 16/400 | 16 | 19.2 | 33 | **no token** |
| 24/400 | 24 | 28.8 | 32 | TV headings |
| 17/600 | 17 | 20.4 | 14 | emoji glyph size |
| 20/600 | 20 | 24 | 10 | **no token** |
| 22/600 | 22 | 26.4 | 8 | **no token** (code entry) |
| 44/600 | 44 | 52.8 | 6 | workout metric |
| 10/400 | 10 | 12 | 3 | **below the 11 floor** |
| 10/600 | 10 | 12 | 2 | **below the 11 floor** |
| 14/400 | 14 | 16.8 | 2 | notice |
| 28/600 | 28 | 33.6 | 1 | one heading, `01 Home` |
| 40/600 | 40 | 48 | 1 | one heading, `L05 …` |
| 34/600 | 34 | 40.8 | 1 | one heading, `DSN-13 · Pair a device` |
| mixed | — | — | 1 | one text with two sizes, `TV2 Workout` |

Weights in use: 400, 600, 700 (no 500, none above 700 — the guide's rule holds).
Line-height: **6,008 of 8,089 at 1.2 (74 %)**, then 1.25 (1,750) and 331 at
1.0 / 1.35 / 1.4 / 1.45 / 1.467 / 1.5. Tracking 0 on 8,007; 82 labels carry
0.4–1.4, one carries 6.

## Spacing — 1,586 values, 16 steps

Flex gap + padding + layout margins + the gap between adjacent siblings in every
non-flex board. Declared `space.*`: **0, 4, 8, 12, 16, 24, 32, 48, 64**.

| step | uses | | step | uses |
|---|---:|---|---|---:|
| 0 | 823 | | 20 | 3 |
| 2 | 12 | | 24 | 81 |
| 4 | 10 | | 28 | 4 |
| 8 | 290 | | 32 | 22 |
| 10 | 9 | | 40 | 25 |
| 12 | 28 | | 48 | 15 |
| 16 | 164 | | 56 | 18 |
| | | | 64 | 4 |

17 further values (17–80, 78 uses) are chart and tick geometry, not a step.
`8` is the real workhorse (290) — the 4-unit base is declared but the file runs
on 8. `40` and `56` are control pitches (40 button / 56 row) used as gaps, and
neither is a token.

## Radii — 6,457 shapes, 15 values

| value | uses | shape it belongs to |
|---:|---:|---|
| 0 | 4,987 | dividers, section fills, ticks, chart segments |
| 8 | 734 | buttons, rail items, list rows, cards |
| 1.5 | 168 | dots, chart marks |
| 1 | 115 | bars, split-marks, ticks, QR digits |
| 12 | 107 | sheets, panels, cards |
| 2 | 98 | chips, active bars, zone chips |
| 999 | 94 | pill — `chip-status` |
| 4 | 68 | badges, role cells, small tiles |
| 6 | 38 | rows, pause actions, check boxes |
| 3 | 17 | focus ring on a 0-radius row, status dots |
| 10 | 17 | code cells, count badges, split buttons |
| 20 | 6 | phone sheets |
| 16 | 4 | cards (`DSN-02`, `DSN-13`) |
| 11 | 3 | focus ring on an 8-radius control |
| 9 | 1 | `gap-token`, `DSN-02` — used once |

467 of the 6,457 are off the declared five (0 / 4 / 8 / 12 / 999).
The focus ring's radii (11, 3) are the documented `control + 3`.

## Colour — 18 roles + 8 bands, read from both sets

`theme.dark` and `theme.light` each carry 27 tokens; names identical, only the
value differs. `uses` is the count of fills carrying that token.

| role | dark (shipped) | light | uses |
|---|---|---|---:|
| `color.bg.canvas` | `#0E1116` | `#F7F8FA` | 356 |
| `color.bg.surface` | `#161B22` | `#FFFFFF` | 423 |
| `color.bg.raised` | `#1F2630` | `#FFFFFF` | 229 |
| `color.bg.subtle` | `#212936` | `#EEF1F5` | 137 |
| `color.border.subtle` | `#2A3340` | `#E3E6EB` | 1,244 |
| `color.border.strong` | `#46536A` | `#B9C0CC` | 142 |
| `color.text.primary` | `#F2F5F9` | `#12161C` | 1,919 |
| `color.text.secondary` | `#A7B1C0` | `#5A6472` | 5,426 |
| `color.text.disabled` | `#6B7686` | `#9AA3B0` | 435 |
| `color.text.inverse` | `#0E1116` | `#FFFFFF` | 0 |
| `color.accent.brand` | `#5B8CFF` | `#1F5EFF` | 643 |
| `color.accent.on-brand` | `#0B1020` | `#FFFFFF` | 244 |
| `color.status.success` | `#3DD68C` | `#1A7B4E` | 825 |
| `color.status.warning` | `#F5A524` | `#9C5E00` | 176 |
| `color.status.danger` | `#FF6B6B` | `#C22B2B` | 105 |
| `color.status.info` | `#57B6E8` | `#1C6FA8` | 48 |
| `color.focus.ring` | `#5B8CFF` | `#1F5EFF` | 0 |
| `scrim` | `#000000` | `#000000` | 45 |
| `zone.z1` | `#6E7A8A` | `#707D8D` | 224 |
| `zone.z2` | `#5D9E99` | `#487C78` | 372 |
| `zone.z3` | `#7BA76B` | `#537348` | 479 |
| `zone.z4` | `#C4A55F` | `#705D33` | 164 |
| `zone.z5` | `#C58A63` | `#704D36` | 17 |
| `zone.z6` | `#B56764` | `#6B3B39` | 199 |
| `zone.z7` | `#8C7BBD` | `#3F3758` | 7 |
| `zone.zss` | `#B27A9E` | `#3E2836` | 5 |

Contrast and the switch procedure: `themes.md`. `text.inverse` and
`focus.ring` carry 0 fills — the first is unused, the second is drawn as hex on
the five rings (`focus.md` §Verification).

## Focus — the ring

`cmp / focus-ring`: 2 px stroke `#5B8CFF`, offset 2 px outside the control's box
(ring = target `−3 x/y`, `+6 w/h`, centred stroke), radius = control radius + 3
(0 → 3, 8 → 11). Overlay instance, last in z; the control is never resized,
moved or re-filled. 5 instances: `L01` rail, `L02` GO, `L07` pref row, `L10`
field row, `L12` interval chip. Full record: `focus.md`.

## Elevation / borders

**0 shadows in 164 roots.** Depth is one background step (`bg.canvas` →
`surface` → `raised`) plus a 1 px border; the guide's `elevation.1–3` are not
implemented anywhere. Stroke widths are literals — there is no `borderWidth`
token: `1` (283 shapes: border.subtle 134, border.strong 112, brand 11, danger
12, warning 7, success 4, black 3), `1.5` (84 icon strokes), `2` (43: ring 5,
trace-power 34, code-cell 3, trace-hr 1), `1.2` (1), `10` (40 notice-badge
dot rings).

## Inconsistent — the list

Dead values (used once or twice):

1. `28/600` — 1 use, `01 Home`.
2. `40/600` — 1 use, `L05 …` heart-rate zones.
3. `34/600` — 1 use, `DSN-13 · Pair a device`.
4. `9 px` radius — 1 use, `gap-token` on `DSN-02`.
5. `1.2 px` stroke — 1 use, `waves`.

Near-duplicates with no role rule:

6. `13/400` (1,173) vs `13/600` (312) — same size, two weights, nothing says which.
7. `16/400` (33) vs `16/600` (127); `18/400` (257) vs `18/600` (255) — a 1:1 split.
8. `26/400` vs `24/600` vs `28/600` — three near-identical headings (one of each).
9. `20/600` (10) vs `22/600` (8) — both only in `DSN-13` / `DSN-07` dialogs.
10. Radius `8` (734) vs `9` (1) vs `10` (17) vs `11` (3); `1` (115) vs `1.5` (168) vs `2` (98) vs `3` (17).
11. Line-height splits at equal size/weight: `11/400` 1.2 (1,462) vs 1.25 (624);
    `15/400` 1.2/1.25; `18/400` 1.0 (260) vs 1.2 (14); `64/700` 1.2 (18) vs 1.25 (20).

Off-palette / off-token:

12. `#6B7688` — 1 fill, a typo of `color.text.disabled` `#6B7686`.
13. `#4DA3D9` — 34 strokes + 1 fill (power trace); `#F07A2E` — 33 strokes (HR trace). Data-series colours with no token in either set.
14. `#1B222C` — 2 fills (read-only surfaces, `DSN-10`); `#000000` — 3 strokes (speaker glyph).
15. `#F5A524` ×13 and `#FF6B6B` ×1 stay raw — group fills; a token writes nothing on a group.
16. 301 uses at sizes with no type token: 10, 16, 17, 20, 22, 26, 28, 34, 40 px (16 px alone: 160).
17. 82 labels carry letter-spacing (0.4–6); there is no tracking token.
18. Spacing `40` (25) and `56` (18) are in use but not declared; `2` (12), `10` (9), `20` (3), `28` (4) sit under the ramp.
19. `space.0` — 823 uses; the zero gap is the most common spacing value in the file.

Spec drift (guide vs file):

20. §3 declares a line height per token (1.06–1.25); 6,008 of 8,089 layers run 1.2 (74 %) — the 68 / 48 / 36 / 30 values never appear.
21. §6 declares four shadows; the file has none.
22. §3 names the platform UI stack; 8,037 layers are `sourcesanspro`.

## Verification (2026-12-13)

- `Foundations` at `5054, 92`, `1180 × 4514`; 507 children; pairwise overlap over
  all children: **0**; children outside the board: **0**.
- 48 px clear of `COMPONENTS` (`5006` → `5054`), the gutter `page-order.md` uses
  between the board and the laptop column; no other root intersects it.
- Page roots **165** (164 + this board); the 164 existing roots keep their bounds
  (page extent `0…5006` unchanged); library components **62**; **13,864**
  token-bound fills and **18** raw fills unchanged.
- Values live on the board as hex and literal numbers, not token bindings —
  `applyToken` records nothing on a shape created in this session
  (`penpot-plugin-api.md`), so the board is a *record*, not a styled surface.
