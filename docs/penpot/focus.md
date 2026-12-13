# Focus — `cmp / focus-ring`

Status: 2026-12-13. File `V01.1`, page `Root Frame`, theme `Dark`.
Before this pass the file had **no focus state anywhere**: every control shipped default only.

## The rule

| # | Rule |
| --- | --- |
| R1 | The ring is **drawn outside the control's box and the control is never resized, moved or re-filled**. A focus state that changes the box shifts the row under the pointer and re-flows the list. |
| R2 | `2 px` stroke, colour `color.focus.ring` (resolved `#5B8CFF`, same value as `accent.brand`), offset `2 px` outside the box. |
| R3 | The ring is an **overlay instance** appended to the frame that owns the control, last in z-order — never a change to the control and never a child of a component copy (`Cannot change the structure of a component copy`). |
| R4 | Corner radius = the control's own radius `+ 3` (`11` on the 8 px rail item and the 8 px chip, `3` on square rows and buttons). |
| R5 | `Enter` activates the focused control; `Escape` closes an overlay (sheet, menu, dialog) and returns focus to the control that opened it. Tab order is the list below, top to bottom. |

## The master

`cmp / focus-ring` on `COMPONENTS`, page `4700, 3400` · `206 × 46` — one board, one child `ring`
(`fills: []`, stroke `#5B8CFF` 2 px, radius 11), flex row with the child at `fill/fill` so an
instance resize stretches the ring. Caption strip `caption / focus-ring` at `4700, 3376`:
`2 px · offset 2 · outside box`. Library component `cmp/focus-ring`; **5 instances**, all overlays.

Placement arithmetic: `ring.x = target.x − 3`, `ring.y = target.y − 3`,
`ring.w = target.w + 6`, `ring.h = target.h + 6`. Centred 2 px stroke → the band sits 2–4 px
outside the box, the control keeps its exact geometry.

## Applied — five laptop screens

| Screen | Target | Target box | Ring box | Δ (x, y, w, h) | Radius |
| --- | --- | --- | --- | --- | ---: |
| `L01 Workouts` | `nav-item-2` (rail, "Workouts") | `450, 108, 216 × 40` | `447, 105, 222 × 46` | −3, −3, +6, +6 | 11 |
| `L02 Ready to ride` | `action-go` (primary) | `1654, 4600, 200 × 40` | `1651, 4597, 206 × 46` | −3, −3, +6, +6 | 3 |
| `L07 Settings` | `row-sync` (pref row, "Intervals.icu") | `702, 39907, 1152 × 56` | `699, 39904, 1158 × 62` | −3, −3, +6, +6 | 3 |
| `L10 Sync` | `field-map` (field row) | `702, 61708, 1152 × 56` | `699, 61705, 1158 × 62` | −3, −3, +6, +6 | 3 |
| `L12 History` | `cmp / interval-chip` #1 ("30 days") | `910, 33100, 140 × 40` | `907, 33097, 146 × 46` | −3, −3, +6, +6 | 11 |

No laptop screen carries a text input. The only field surface is `L10 field-map`; the editable
inputs themselves exist on the phone frames only (`DSN-07 · Field mapping` → `field-name`,
`358 × 56`), and they take the same ring when the phone pass reaches them.

## Focus order

`L01 Workouts` — rail `Workouts` → `New` (`action-new`) → workout rows top → bottom → rail devices.
`L02 Ready to ride` — rail → mode `segmented` → FTP stepper `−` / `+` → device list → `Back` → `GO`.
`L07 Settings` — rail → FTP `−` / `+` → Max HR `−` / `+` → `Restore starter workouts` → 3 signal toggles → `Intervals.icu` row → `Cluster` row.
`L10 Sync` — `back` → `field-map` row → 4 per-category toggles → athlete `segmented` → `Sync now` → `Disconnect`.
`L12 History` — rail → `30 days` / `All` → template chip → sort chip → table rows top → bottom → `Clear filters`.

`Enter` activates the focused item. `Escape` closes the top overlay (`L10` sync sheet, header `⋯`
menu, any dialog) and restores focus to its opener.

## Verification (2026-12-13, this pass)

- Ring box read back on all five: Δ exactly `−3, −3, +6, +6`; stroke `#5b8cff / 2`.
- **0 shapes resized or moved**: every target box and every frame box identical to the baseline read before the first instance.
- **0 new overlaps** among pre-existing shapes — `focus-ring` children of the five frames: `19 / 7 / 11 / 33 / 5` (18 / 6 / 10 / 32 / 4 before, +1 ring each).
- Ring crossings of neighbours, unavoidable with an outside ring in a 56 px stack: `L07` × `div-sync` + `cmp / pref-row` (void), `L10` × `overline-fields` — 3 boxes, none resized.
- Roots **164** before and after; library components **62**; `COMPONENTS` board children **70** (68 + master + caption).
- The ring ships as hex: `applyToken` records nothing on a shape created this session, so
  `color.focus.ring` is documented, not bound.
