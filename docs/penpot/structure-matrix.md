# Structural consistency matrix — 24 screens

Read-only inventory of `Page 1`, 2026-12-06. One frame per MCP call, 24 frames read, nothing changed.
Mobile = 390 × 844, laptop = 1440 × 900. All numbers are measured (`parentY`, `height`, `fontSize`/`fontWeight`,
first fill, `borderRadius`), not estimated.

## Matrix

| # | Screen | Top area | Footer / bottom bar | Primary action | List / row pattern | Section headers |
|---|---|---|---|---|---|---|
| 1 | `01 Home` (m) | `header` 48: title 24/600 (athlete `Xy8000`) + 44 gear hit — **title+menu**, no back | `tab-bar` **56**, 4 nav slots (Home/Workouts/Ride/History), 90×56 each, top 1 px rule; **no action slot** | `Start workout` **358×56**, `#5B8CFF`, r8, 15/600 — sits in content at y80, not in the footer. Second brand fill `Resume` 84×36 in `session-footer` | **146 tile**: name 15/600 y14 · meta 13/400 y36 · preview 72 y56; pitch 162. `session-footer` 56 | `Planned` **18/600**, no rule |
| 2 | `02 Choose workout` (m) | `header` 48: back 44 + title 24/600 — **title+back** | **none** — content fades at y796 (33 high) | **none** (row tap only) | **146 tile** (name 15/600 · desc 12/400 · meta 12/600 · preview 72); group rhythm **170** = heading 16 + rule + 32 + row | `YOUR WORKOUTS`, `30/60/90/120 MINUTES` — **11/400 + 1 px rule** |
| 3 | `03 Pre-ride check` (m) | `header` 48: back + title `Ready to ride` | **none** (no bar); `GO` 358×56 floats at y772 | `GO` **358×56**, `#5B8CFF`, r8, 15/600 | **44 pref row** (dot 8 · status 12/600 right · cat 15/600 · who 13/400), pitch 60; steppers 56; duration stepper 76 | `Devices` **18/600**, no rule |
| 4 | `04 Workout (gauge)` (m) | **ride topbar** 48, no back: block 15/600 + `INTERVAL 6 / 7` 12/600 + `TARGET 203 W` 32/600 | **bar 44** (y784), 4 slots: `‹` 56 hit · `›` 56 hit · `Pause` **128×44** · `ERG\|SIM` 116 | `Pause` **128×44**, `#5B8CFF`, r8, 15/600 — **left of centre** | **stat row 52**: label 11/400 · value 24/600 · unit 13/400; `NOW`/`AVG` captions 12/600; 5 metric groups at 22/71/120/177/226 | none (target lives in the header) |
| 5 | `05 Summary` (m) | `header` 48: title + `Details ›` text action 120×44, 13/600 — **title+action** | **bar 56** (y772), 2 slots: `Quit` 132 outline · `Done` **210** primary | `Done` **210×56**, `#5B8CFF`, r8, 15/600 — **right** | **stat row 52** ×6 (24/600 values); zone bar 12; graph 164 | none |
| 6 | `07 Free ride` (m) | `header` 48: title 24/600 + sub 11/400 — **title+subtitle** | **bar 44** (y784), 3 slots: `End` 44 · `Pause` **128×44** · `ERG\|SIM` 116 | `Pause` **128×44**, `#5B8CFF`, r8, 15/600 | **stat row 52** ×5 (power · hr · cadence · elapsed · resistance — the resistance value is the SIM gear `n / 9` since 2026-12-23, design record); gauge 280 (64/700) | none |
| 7 | `08 Setup` (m) | `header` 48: title + sub, **no back** | **none**; `Continue` 358×56 floats at y772 | `Continue` **358×56**, `#5B8CFF`, r8, 15/600 | **72 tile**: bg · dot 6 · name 13/400 · meta 11/400 · status 12/600; pitch **88** | `PERMISSIONS`, `YOUR NUMBERS` — **12/600**, no rule |
| 8 | `09 Settings` (m) | `header` 48: back + title | **none**; version 11/400 at y812 | **none** | **48 pref row**: label 15/600 + value 13/400 right, pitch **64**, **no dividers** | `ATHLETE`/`DEVICES`/`SIGNALS`/`SYNC`/`WORKOUTS` — **12/600**, no rule |
| 9 | `10 Pair device` (m) | `header` 48: back + title `Add device` | **none**; `Scan again` 358×56 **outline** at y772 | **none** — three `Pair` text links 12/600 in the rows | **72 tile**, same anatomy as 08 (dot · name · meta · status), pitch 88 | `NEARBY` **12/600**, no rule |
| 10 | `11 Notice dialog` (m) | **dialog card** 358×194: severity 16 + title 18/600 + body 15/400. Backdrop = a stale copy of 04 | **none in the card**; two actions side by side 159×44 | `Pause` **159×44**, `#5B8CFF`, r8, 15/600 | n/a (body text 66) | none |
| 11 | `12 Sync` (m) | `header` 48: title + back (**back on the right**) | **none**; `Disconnect` 358×56 floats at y772 | `Disconnect` **358×56 `#FF6B6B`** (destructive), r8, 15/600 | **56 pref row**: label 15/600 + 44 toggle hit, pitch **56**, no dividers | `SYNC PER CATEGORY` **12/600**, no rule |
| 12 | `13 History` (m) | `header` 48: **title only** | `tab-bar` **56**, 4 nav slots, 1 px rule | **none** | **72 tile** + **1 px divider**, pitch 76–80: when 13/400 + duration 15/600 + sync dot/word 11/400 | `DECEMBER 2026` — **11/400**, no rule |
| 13 | `L01 Workouts` | `topbar` **64**: title 24/600 + `New workout` outline 160×40 | **none** — no bar, no button, **no primary anywhere** | **none** | **108 tile**: name 18/600 · desc 13/400 · meta 12/600 · preview 420×68; rhythm **124** | `YOUR WORKOUTS`, `30 MINUTES` … — **11/400 + 1 px rule** |
| 14 | `L02 Ready to ride` | `topbar` **64**: title only | **none**; `Back` 120×40 + `GO` 200×40 at **y820** (bottom edge **860**) | `GO` **200×40**, `#5B8CFF`, r8, 15/600 — right | **56 table row**, 3 columns (category 13/400 · device 13/400 · status dot+word), **1 px divider**; stepper 96 | table header 40: `CATEGORY·DEVICE·STATUS` 12/600 — no rule, no fill |
| 15 | `L03 Ride` | **ride topbar 56**: exit 40 + workout name 18/600 | **bar 88** (y812): 3 actions — `Pause` **128×48** primary · `Lap` 96 outline · `End` 96 outline — + 3 device chips + `ERG\|SIM` 176×40 | `Pause` **128×48**, `#5B8CFF`, r8, 15/600 — **left** | **queue**: header 16, current card 72 at y28 (15/600 + 12/400 + 18/600), upcoming row 18 high from y127; session strip 104 with 5 cells 196 wide | `INTERVALS` 11/400 + `5/7 done` 11/400 |
| 16 | `L04 Summary` | `topbar` 64: title + `Details ›` 13/600 text action | **none**; `Done` 200×40 at y812 (**edge 852**) | `Done` **200×40**, `#5B8CFF`, r8, 15/600 — right | **stat block 96** (3×2, 368 wide, 16 gap) 32/600; **zone table** header 40 + rows **36**, 5 columns | table header 40 on `#212936`, 12/600 |
| 17 | `L05 Free ride` | **ride topbar 56** + `SIM · MANUAL` chip 124×24 + `12:41` 24/600 + device dot + menu | **bar 88**: `Pause` **128×48** · `End` 96 · 3 chips + `ERG\|SIM` 176×40 | `Pause` **128×48**, `#5B8CFF`, r8, 15/600 | **stat cell 100** (2×2, 288 wide, 12 gap), 32/600; elapsed block 152 (64/700) | none |
| 18 | `L06 Setup` | `topbar` 64: title only | **none**; `Continue` 200×40 at **y820** (edge **860**) | `Continue` **200×40**, `#5B8CFF`, r8, 15/600 | **64 perm row**, flat (no tile bg, **no status dot**, no status word), pitch 72; stepper 96 | `YOUR NUMBERS` 12/600 only — **permissions have no header** |
| 19 | `L07 Settings` | `topbar` 64: title only | **none** | **none** | **56 pref row** + **1 px divider**, two 560 columns; toggles absent (label only) | `ATHLETE`/`SIGNALS`/`WORKOUTS`/`SYNC` — 12/600, no rule |
| 20 | `L08 Devices` | `topbar` 64: title + `Add device` **160×40 primary in the header** | **none** | `Add device` **160×40**, `#5B8CFF`, r8, 15/600 — in the topbar, not the footer | **56 table row**: category 13/400 · device 15/600 · connection 13/400 · priority 13/400 — **4 cells under 5 headers** (`SIGNAL` empty, no dot) | table header 40, 12/600 |
| 21 | `L09 Notice rail` | **ride topbar 56** (same as L03) + **reserved rail 984×56** at the top of the chart panel (424,88) | ride bar 88, **no scrim** | `Pause` **96×32** (primary) and `Sim` **96×32** in the rail, 772 and 876 | n/a — rail row: dot 8 + label 13/400 + cause 11/400 | none |
| 22 | `L10 Sync` | `topbar` **92**: title 24/600 + status dot 8 + subtitle 13/400 | **none**; `Disconnect` 200×40 at y812 | `Disconnect` **200×40 `#FF6B6B`**, r8, 15/600 | **56 pref row** + 1 px divider; switch **44×24 r999** | `SYNC PER CATEGORY` 12/600 |
| 23 | `L11 Summary details` | `topbar` **40**: back 40 + title 24/600 + ride meta 13/400 | **none** | **none** | chart 520 + one facts line 13/400 + one device line 12/400 | none |
| 24 | `L12 History` | `topbar` 64: title only | **none** | **none** | **56 table row**, 6 columns, 1 px dividers; `15/600` for the workout name against `13/400` for the rest | table header 40, 12/600 |

## Summary

### Bottom bars — 4 designs, 8 frames

| Design | Height | Slots | Screens |
|---|---|---|---|
| `tab-bar` | **56** | 4 × 90 navigation, 1 px top rule, no primary | `01`, `13` |
| ride bar, phone | **44** | 3–4: prev/skip or end · **Pause primary 128** · `ERG\|SIM` 116 | `04`, `07` |
| summary bar, phone | **56** | 2: `Quit` 132 outline · `Done` 210 primary (right) | `05` only |
| ride bar, laptop | **88** | 3 actions + 3 device chips + `ERG\|SIM` 176 | `L03`, `L05`, `L09 Notice rail` |

Three more conventions coexist, and they are not bars:

- **floating single button, no bar** (8): `03` GO, `08` Continue, `10` Scan again, `12` Disconnect, `L02` GO, `L04` Done, `L06` Continue, `L10` Disconnect.
- **nothing at all** (7): `02`, `09`, `L01`, `L07`, `L08`, `L11`, `L12`.
- **modal** (1): `11`, actions inside the card.

The primary is **not in the same slot**: left third in both ride bars, right edge in every page footer (`05`, `L02`, `L04`, `L06`, `L10`). Laptop footer bottom edges also differ: **852** on `L04`/`L10`, **860** on `L02`/`L06` — an 8 px split in the one rule the shell was supposed to fix.

### Primary buttons — 6 designs, 16 screens

| # | Geometry | Screens |
|---|---|---|
| P1 | 358×56 r8, full width, 15/600 | `01`, `03`, `08`, `12` (danger) |
| P2 | 210×56 r8 | `05` |
| P3 | 128×44 r8 (in a 44 bar) | `04`, `07` |
| P4 | 159×44 r8 (dialog) | `11` |
| P5 | 200×40 r8 | `L02`, `L04`, `L06`, `L10` (danger) |
| P6 | 128×48 r8 (in an 88 bar) | `L03`, `L05`, `L09 Notice rail` |

`L08`'s `Add device` is P5 with a 160 width override in the topbar. Eight screens have no primary at all: `02`, `09`, `10`, `13`, `L01`, `L07`, `L11`, `L12`. Only the height ladder is coherent (40 / 44 / 48 / 56 follow one 4 px scale); width, slot and container are decided per screen.

### Top bars — 5 geometries, 8 content patterns

- **mobile header 48** (9 frames): title-only `13`; back+title `02 03 09 10 12`; title+subtitle `07 08`; title+action `01 05`.
- **mobile ride header 48** (1): `04` — block name + interval counter + target, no back.
- **laptop topbar 64** (7): title-only `L02 L06 L07 L12`; +outline action `L01`; +text action `L04`; +primary `L08`.
- **laptop topbar 92 with subtitle** (1): `L10`.
- **laptop compact 40** (1): `L11`.
- **ride topbar 56** (3): `L03` minimal (exit + name), `L05` maximal (exit + name + mode chip + clock + device dot + menu), `L09 Notice rail` = L03.
- **dialog card header** (1): `11`.

### No footer at all — 7 screens

`02`, `09`, `L01`, `L07`, `L08`, `L11`, `L12`. Six are defensible: a picker (`02`), a settings list (`09`, `L07`), a table whose action lives in the header (`L08`), and two read-only screens (`L11`, `L12`). **`L01` is not**: it is the workout library, its rows carry no start control, and the frame has no primary on the row or in the footer — the library is a dead end, while the phone's `02` → `03` path has a GO.

### The three fixes, in order

1. **`button-primary`** — 6 designs for one role on 16 screens. One component: heights 40/48/56 on the 4 px ladder, tones brand/danger/outline, label fixed at 15/600; full-width vs fixed-width is a layout property, not a new button. Kills P1–P6 and the width override in `L08`.
2. **`bottom-bar`** — 4 bars + 8 bare floating rectangles. One bar with 2 / 3 / 4 slots, 56 on the phone and 88 on the laptop ride, one slot order with the primary in the **same** slot everywhere (today it is left in ride bars, right in page bars), bottom edge pinned to one number per client (852 or 860, not both). The floating button is that bar with one slot at 16 px margin, not a rectangular shape at y772/y820.
3. **`screen-header` + `ride-topbar`** — the two roles are mixed. `04`'s `INTERVAL 6 / 7` duplicates the queue counter; `L05`'s topbar carries a live clock and a `SIM · MANUAL` chip while its bottom bar carries the real `ERG|SIM` switch, so the mode is stated twice and the clock twice (topbar + elapsed block). Screen header = back? / title / subtitle / one action, 48 / 64. Ride topbar = exit / workout name / device dot / menu, and no second counter, clock or mode.

Fourth, smaller: **`section-header`** — four styles for one job (11/400 + rule on the two workout lists, 18/600 on `01`/`03`, 12/600 on `08 09 10 12 L06 L07 L10`, 11/400 on `13`). The rule should follow the style: today only the 11/400 variant has one, so "30 MINUTES" reads as a different class of heading from "PERMISSIONS".

Data-level, same pass: `L08` declares five columns and fills four — every row is missing its `SIGNAL` cell — so the table component is already broken on the one screen that is a pure table.
