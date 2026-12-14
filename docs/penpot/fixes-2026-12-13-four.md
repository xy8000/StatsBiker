# Four operator fixes — 2026-12-13 (measured)

File `V01.1`, page `Page 1`, 165 roots, `Dark` active. No frame moved horizontally; no frame resized.

## 1 · `DSN-04 · Target in SIM — laptop ride` — block-action label

**The label is `Next` (WKT-12 — one block action, no `Previous`, no `Split`); this frame still carried
the older label and a `Split` placeholder beside it until 2026-12-14 — see the note at the end of
this section. The table is the 2026-12-13 box measurement, kept as the record of the weight fix.**

| label | button box (frame-local) | label box before | label box after | ink centre → button centre |
|---|---|---|---|---|
| `Next` | 584,832 144×48 *(moved to 400,832 on 2026-12-14)* | 584,832 **168×48**, 15/**400** | 584,832 144×48, 15/**600** | was +12.0 px right; now −0.5 px |
| *(removed)* | 400,832 168×48 | 400,832 168×48, 15/600 | removed 2026-12-14 | −0.5 px, −0.5 px |

Both are `ha=center / va=center`; the defect was the block-action label box 24 px wider than its
button (168 in 144), which put the ink 12 px right of centre, plus a weight split (400 vs 600)
between the pair. The label is now the button box and 15/600, the slot's ramp size.

Ink colour measured in the export: **#F2F5F9** on both labels (pixel max 242,245,249). No black fill
exists on either shape (`fills` = `#f2f5f9`, opacity 1) — the "fully black" reading did not reproduce
in this file state. Phone bar twins for the same slots: `04 Workout (gauge)` `Next` 18/600
#F2F5F9 and `07 Free ride` `Pause` 18/600 #0B1020 (filled primary). Ink colour matches the outline
twin; the phone bar carries no second control in that slot.

**2026-12-14 (`t_ed117041`).** `Split` is not a control anywhere — the §8 plan structure is a repeat
group, not a split — so the placeholder at `400,832` (surface `btn-split` 168×48 `#212936` and its
label `btn-split-label`, 15/600) was deleted and `Next` moved from `584,832` into that gapless
`400,832` slot, matching `L03 Ride` (`Pause` 168×48 at `32,20`, `Next` 144×48 at `400,20`). Box
(144×48), weight (15/600) and ink (`#F2F5F9`) are unchanged; only the word and its x moved. Export:
`exports/next-bar-dsn04-target-in-sim-laptop-after.png`. The same pass renamed the block action on
the other five laptop ride bars that still carried the older label; record in
`fixes-2026-12-14-ride-bar-next.md`.

## 2 · `DSN-01` laptop headers

Both frames already ran `cmp / screen-header`; the title block was identical (`Devices`, 24/600 at
324,6) and the subtitle sat at 324,38 in both. **`DSN-01 · Device fault — laptop` was the one
carrying the wrong copy** — `Missing characteristics, read-only and disabled — decided before Start`.
It now reads `Roles, transports and fallbacks — decided before Start`, the string already on
`DSN-01 · Devices — roles and states`; that frame's subtitle child was renamed from the sentence to
`subtitle` so both headers have the same anatomy. Read back: title `Devices` 324,6; subtitle at
324,38; child name `subtitle` on both.

## 3 · Page rhythm

Rule applied per column, order preserved, `y` only:
phone **24** between frames and heading→stack, **96** before a new group heading;
laptop **48** between frames, **96** between groups. 96 = 2 × the laptop gap = 4 × the phone gap,
the "larger between groups" step.

| column | gaps before | gaps after |
|---|---|---|
| phone (x 0) | 24 × 75 · 0 × 5 · 48 × 1 · 948 · 1188 · 4832 · 8404 | **24 × 75 · 96 × 10** |
| laptop (x 438) | 48 × 66 · 0 × 5 · 468 · 708 · 2872 · 6624 | **48 × 64 · 96 × 11** |

Groups no longer force a shared start `y`: with one phone frame against 21 laptop frames a joint
start left an 8 500 px hole in the phone column, which is the inconsistency being fixed. Headings
stay in the phone column (`h-TV` at x 438) and each column now flows on its own.
159 roots got a new `y` (3 kept their place: `h-Home` 36, `L01 Workouts` 36, `01 Home` 92). Page extent per
column: phone 92…81 472 → 92…67 012, laptop 36…81 900 → 36…72 188.

## 4 · `01 Home` — header title

`title` is a child of the `cmp / screen-header-phone` instance, header box 16,108 358×48. The master
ships the title at local **60,9** (9 px top, 9 px bottom in the 48 band, 16 px after the 44 back
control). `01 Home` carried a stale instance override at **0,0** — title box 0…30 in the band, ink
running into the back zone. Delta applied: **x +60, y +9** (0,0 → 60,9). The master needed no edit;
the same override was on 9 siblings (`05 Summary`, `13 History`, `DSN-06 ×3`, `DSN-11 ×4`), all reset
to the master value. Eight more headers (`DSN-10 ×5`, `DSN-13 ×3`) sat at 60,7 with the subtitle at
60,34 — set to 60,9 / 60,30 — and `DSN-07 · Field mapping — Strava — phone` had its subtitle at
470,−540 (off-frame), now 60,30. All 36 phone headers read 60,9.

## Verification

- Root boards: **165**; pairwise bounding boxes: **0 overlaps**.
- Size multiset unchanged against the pre-run snapshot: **0 frames resized**.
- Prototype interactions: **488**, none touched.
- Header read-back after the writes: both `DSN-01` headers identical; 36/36 phone titles at 60,9.
- Exports: `DSN-04 · Target in SIM — laptop ride` (labels centred, ink #F2F5F9) and `01 Home`.
