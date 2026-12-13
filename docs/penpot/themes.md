# One palette, two themes

File **V01** (`00e9f26f-4723-80b4-8009-1257d78cb557`), page `Page 1`, `Root Frame`,
164 roots (152 boards + 12 loose text). Measured 2026-12-13.

The design ships **dark**. Light is the same frames under a second theme — no
duplicated boards, no second file.

## 1. The 13 role tokens

Both sets carry the same token names; only the values differ.

| Role | Token | Dark (shipped) | Light |
|---|---|---|---|
| canvas | `color.bg.canvas` | `#0E1116` | `#F7F8FA` |
| surface | `color.bg.surface` | `#161B22` | `#FFFFFF` |
| raised | `color.bg.raised` | `#1F2630` | `#FFFFFF` |
| subtle | `color.bg.subtle` | `#212936` | `#EEF1F5` |
| border | `color.border.subtle` | `#2A3340` | `#E3E6EB` |
| border strong | `color.border.strong` | `#46536A` | `#B9C0CC` |
| text | `color.text.primary` | `#F2F5F9` | `#12161C` |
| text secondary | `color.text.secondary` | `#A7B1C0` | `#5A6472` |
| brand | `color.accent.brand` | `#5B8CFF` | `#1F5EFF` |
| on-brand | `color.accent.on-brand` | `#0B1020` | `#FFFFFF` |
| success | `color.status.success` | `#3DD68C` | `#1A7B4E` |
| warning | `color.status.warning` | `#F5A524` | `#9C5E00` |
| danger | `color.status.danger` | `#FF6B6B` | `#C22B2B` |

Four further tokens live in the same sets and are unchanged: `color.status.info`
`#57B6E8`/`#1C6FA8`, `color.text.disabled` `#6B7686`/`#9AA3B0`,
`color.focus.ring` (= brand), `color.text.inverse` `#0E1116`/`#FFFFFF`.
The brand hue stays blue in both modes (`#5B8CFF` → `#1F5EFF`, H 220° → 224°);
only its lightness is pulled down to reach 4.5:1 on white.

## 2. Contrast (WCAG 2.1, sRGB relative luminance)

Ink tones on the three light surfaces and on the two dark ones:

| Tone | Light canvas `#F7F8FA` | Light surface `#FFFFFF` | Light subtle `#EEF1F5` | Dark canvas `#0E1116` | Dark surface `#161B22` |
|---|---|---|---|---|---|
| `text.primary` | 17.08 | 18.15 | 16.02 | 17.29 | 15.82 |
| `text.secondary` | 5.65 | 6.00 | 5.30 | 8.73 | 7.98 |
| `accent.brand` | 4.82 | 5.12 | 4.52 | 5.98 | 5.47 |
| `status.success` | 4.96 | 5.27 | 4.65 | 10.08 | 9.22 |
| `status.warning` | 4.92 | 5.23 | 4.62 | 9.27 | 8.48 |
| `status.danger` | 5.38 | 5.72 | 5.04 | 6.81 | 6.23 |

Worst body tone in Light: **4.62** (`status.warning` on `bg.subtle`); worst in
Dark: **5.47** (`accent.brand` on `bg.surface`). Every ink tone clears 4.5:1 on
every surface of its mode.

Two light values were darkened for this and differ from the previous set:
`status.success` `#1E8E5A` → `#1A7B4E` (4.14 → 5.27 on white) and
`status.warning` `#B26B00` → `#9C5E00` (4.20 → 5.23). Both were under 4.5 before.

On-brand text: `#0B1020` on `#5B8CFF` = 5.99 (dark), `#FFFFFF` on `#1F5EFF` = 5.12
(light). `#12161C` on `#1F5EFF` would be 3.55, so body text never sits on brand.

Surfaces and borders are not text: their pairs run 1.00–2.44 by design (a canvas
must read as a canvas). `color.text.disabled` `#9AA3B0` on white is 2.55 — WCAG
1.4.3 exempts inactive controls; it is never used for live copy.

## 3. How the implementation switches

- Sets: `theme.dark` (17 colour tokens), `theme.light` (the same 17), plus the
  shared `core` (25: type, space, radius) and `zone` (8 chart band colours).
- Themes: `Dark` and `Light`, both in group `Colour scheme`. A theme is a preset
  of active sets; only one theme per group can be active.
- A shape carries the **token name**, not a hex: `shape.tokens = {fill:
  "color.text.secondary"}` (written with `shape.applyToken(token, ['fill'])`).
  The painted value is resolved from whichever set is active.
- Switching is one call:
  `penpot.library.local.tokens.themes.find(t => t.group === 'Colour scheme' && t.name === 'Light').toggleActive()`.
  The other theme in the group deactivates; the new hex is on the canvas at the
  next read. In the UI: *Tokens* panel → `Colour scheme` → `Dark` / `Light`.
- Nothing is duplicated per mode: 152 boards serve both themes, so a copy change
  lands in both. The cost is that a layout fix must be checked in both.

**Shipped state: `Dark`.** A file saved with `Light` active opens light — the theme
is document state, not a viewer preference. (The conversion was run in `Dark`, then
switched to `Light` for the exports; the closing `Dark` toggle was issued on
2026-12-12 while the tab suspended. On 2026-12-13 the theme list read back `Dark`
active and `theme.dark` the only active colour set — the toggle had landed — and
`01 Home` exported `#0E1116`. See §7 and §8.)

## 4. Conversion record

Every fill of the 13 roles was bound to its token, largest role first inside each
block, 10 frames per block, read back in a later call.

| Block | Frames | Shapes | Fills bound | Dangling | Shapes moved |
|---|---|---|---|---|---|
| 0 | 10 | 1,056 | 495 | 0 | 0 |
| 1 | 10 | 967 | 547 | 0 | 0 |
| 2 | 10 | 1,473 | 1,182 | 0 | 0 |
| 3 | 10 | 1,434 | 1,106 | 0 | 0 |
| 4 | 10 | 1,484 | 1,105 | 0 | 0 |
| 5 | 10 | 978 | 367 | 0 | 0 |
| 6 | 10 | 1,024 | 515 | 0 | 0 |
| 7 | 10 | 861 | 497 | 0 | 0 |
| 8 | 10 | 784 | 112 | 0 | 0 |
| 9 | 10 | 1,551 | 159 | 0 | 0 |
| 10 | 10 | 858 | 135 | 0 | 0 |
| 11 | 10 | 1,115 | 357 | 0 | 0 |
| 12 | 10 | 1,301 | 303 | 0 | 0 |
| 13 | 10 | 574 | 256 | 0 | 0 |
| 14 | 10 | 82 | 13 | 0 | 0 |
| 15 | 10 | 748 | 126 | 0 | 0 |
| 16 | 4 | 397 | 198 | 0 | 0 |

**7,473 fills** written in the 13-role pass, **356** more in the follow-up pass
(`#6B7686` → `color.text.disabled` 435, `#8CD0F5` → `color.status.info` 48,
`#E6EDF3` folded into `color.text.primary`, and the last warning/danger fills):
**7,829 in total**. A page-wide read-back finds **12,599 shapes with
`tokens.fill`** — the surplus over the written count is instance children that
inherit a bound master fill and report the token themselves.

Per token after the pass: text.secondary 5,435 · text.primary 1,921 ·
border.subtle 1,246 · success 825 · brand 649 · text.disabled 435 ·
surface 427 · canvas 365 · on-brand 236 · raised 226 · warning 172 ·
border.strong 142 · subtle 137 · danger 103 · info 48.
Dangling token names 0, dangling colour refs 0, moved shapes 0, over all 164 roots.

Binding is pixel-neutral: `01 Home` (390 × 844) exported identically before and
after its 512 fills were bound — `ImageChops` bbox `None`, 0 differing pixels,
text layers included. The glyph re-rasterisation recorded in `tokens.md` §7 came
from the `fillColorRefId` path, not from `applyToken`.

## 5. What stays raw (1,301 of 13,900 fills, 9.4 %)

| Fills | What | Why |
|---|---|---|
| 1,225 | zone bands `#7BA76B` `#5D9E99` `#6E7A8A` `#B56764` `#C4A55F` `#C58A63` `#8C7BBD` `#B27A9E` | chart bands, not the 13 roles; the `zone` set already holds these values and is shared by both themes, so binding changes nothing. 232 of them are bound, 1,225 are not — partially applied, no visual difference. |
| 45 | `#000000` scrims at 0.6 opacity | overlay, dims either canvas correctly |
| 3 | gradient / image fills | no `fillColor` to key on |
| 14 | group fills under an already-bound child path | group fill is not painted; the child carries the tone |
| 12 | `#FFFFFF` 4, `#1B222C` 2, `#4DA3D9` 1, `#F5A524`/`#FF6B6B` leftovers | single decorative fills |

## 6. Light evidence

Five core screens exported with `Light` active (`docs/penpot/exports/`):

| File | Screen | Size |
|---|---|---|
| `light-01-home.png` | `01 Home` | 390 × 844 |
| `light-04-workout-gauge.png` | `04 Workout (gauge)` | 390 × 844 |
| `light-05-summary.png` | `05 Summary` | 390 × 844 |
| `light-13-history.png` | `13 History` | 390 × 844 |
| `light-l03-ride.png` | `L03 Ride` | 1440 × 900 |
| `dark-01-home.png` | `01 Home`, before the pass (reference) | 390 × 844 |

The pixels are the proof that the switch repaints, not arithmetic on the tokens:
`light-01-home.png` carries `#F7F8FA` 180,038 px, `#FFFFFF` 99,405, `#1F5EFF`
20,727, `#12161C` 576 (body ink) and `#5A6472` 214 (secondary ink) — the exact light
token values, where the same file was `#0E1116` / `#161B22` / `#5B8CFF` / `#F2F5F9` /
`#A7B1C0` under `Dark`. Measured on screen: primary ink 17.08 on canvas and 18.15 on
surface, secondary ink 5.65 / 6.00, success 5.27, warning 5.23, brand 5.12 — all
≥ 4.5:1.

Strokes were converted too (487 shapes carry `tokens.strokeColor`), because the
palette also paints gauge arcs and rails through strokes: `04 Workout (gauge)`
rendered `#3DD68C` / `#F5A524` (= 2.1:1 on white) before that pass and `#1A7B4E` /
`#9C5E00` after. 14 palette strokes on multi-stroke shapes stay raw.

## 7. The closing switch — resolved, then suspended again

The 2026-12-12 tab stop came right after the `Dark` toggle was issued, while the
browser was re-painting 12,599 fills + 487 strokes; the toggle call itself timed out
at 120 s. Both the light exports and every read-back before that point are real.
**Resolved on 2026-12-13**: the theme list reads `Dark` active (only `theme.dark` of
the two colour sets live) and `01 Home` exports `#0E1116` — the toggle had landed
and the file was saved dark.

A second suspend hit on 2026-12-13, on the `Light` toggle that was meant to re-read
the light side of §8: the call timed out at 120 s, the next call answered
`no heartbeat for 127 s`. The toggle may or may not have applied. **Read the theme
list on the next connection; if `Light` is active, toggle `Dark` and re-export
`01 Home` for `#0E1116`.** No canvas write is pending — the label sweep is read-only
and changed nothing.

## 8. Button-label contrast in Light and Dark

The operator switched the file to `Light` on 2026-12-13 and reported labels that
do not read on the light canvas. Swept every button-like label (`button-*`,
`btn-*`, `slot-*`, `action-*`, `segmented-*`, `chip`), 10 roots per call: label
fill, the opaque fill actually painted behind it (z-order **and** bounds
overlap — a covering sibling, not the nearest ancestor), WCAG ratio. Hidden
`void-*` variant boards are excluded, otherwise their stacked rows read as
false failures (a `Cancel` label "on brand" at 3.55 was a hidden copy under a
visible row).

**525 label/background pairs.** Light: **524 at or above 4.5:1**; the one
exception is `COMPONENTS · slot-hint` "Body slot · 358 × 13"
(`text.disabled` `#9AA3B0` on `#FFFFFF`, **2.55**) — a disabled placeholder in
the catalogue, WCAG 1.4.3 exempt, left as is. Worst real label pair: **5.12**
(`on-brand` on `accent.brand`).

Three causes, 14 label inks rewritten (all `applyToken(..., ['fill'])`):

| Cause | Where | Was | Now |
|---|---|---|---|
| override pointing at the wrong token | `segmented-3` in `DSN-09 · Connection log` phone + laptop: active `All` had the *inactive* role (**1.17**), inactive `Setpoint` had `on-brand` on white (**1.00**) | `text.secondary` / `on-brand` swapped | `on-brand` / `text.secondary` |
| label bound to a background role | 9 × `Disconnect · 2…` (`12 Sync`, `L10 Sync`, DSN-07 ×4), `Pair as control` (`DSN-01`, `Add device`, `sheet / Pair as control`) — ink was `bg.canvas` `#F7F8FA` on brand, 4.82 | `color.bg.canvas` | `color.accent.on-brand` (5.12) |
| label never bound | `action-go-label` "GO · 60:00", `DSN-04 · Pre-start` — raw `#FFFFFF` | raw hex | `color.accent.on-brand` |

No fill had failed to switch: every brand pill read `#1F5EFF` and every surface
`#FFFFFF` before the fix. 0 shapes moved (bounds hash identical on all 12
touched roots), 12,600 token-bound fills, **0 dangling token names**.

**Dark: 525 pairs, 524 at or above 4.5:1.** Same single exception —
`COMPONENTS · slot-hint` "Body slot · 358 × 13" (`text.disabled` `#6B7686` on
`bg.raised` `#1F2630`, **3.31**) — disabled placeholder, exempt. Worst real
label pair **5.99** (`on-brand` `#0B1020` on `accent.brand` `#5B8CFF`); all
**182** `on-brand` labels sit on brand at exactly 5.99. Zero real defects, so
the Dark pass rewrote nothing: 0 shapes moved, all 164 roots unchanged, 0
dangling token names.

Theme at the start of that run: `Dark` active, `Light` inactive; `01 Home`
exported `#0E1116` at (0,0), (389,0) and (5,838) — dark. So the Light sweep
(524/525, worst 5.12) and the Dark sweep (524/525, worst 5.99) both clear 4.5:1
on every live label. The closing theme state was then hit by the suspend in §7
and has to be read back on the next connection.

