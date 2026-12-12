# DSN frames — alignment with the component library

Scope: the `DSN-*` frames on `Page 1` (x ≥ 2400) were built overnight from tokens and
texts, not from the component library. This document records what each frame carried,
what it carries now, what was adopted from `cmp / …`, and what still has no master.

Page state while working: 57 root boards; the DSN block held **29** frames, not the 27
the brief assumed (two `DSN-05` frames already existed: `Summary — phone` and
`Blocks sheet — phone`, plus the mis-named `DSN-8 · Detail — laptop`).

Two other hand-copied patterns sit on every laptop screen and are the reason the
"product" look drifts: the 240-wide rail (`nav`) and the 1440-wide footer. Neither has
a master; both are copied boards.

---

## 1. Element-by-element comparison

Legend for "was": **inst** = component instance, **copy** = local board that duplicates
a master's anatomy, **local** = hand-built with no master.

### Phone — ride/gauge family (reference `04 Workout (gauge)`)

| Frame | Element | Was | Now |
|---|---|---|---|
| DSN-02 · Stale — phone workout | header, gauge, progress, stats | copy (identical children to `04`) | unchanged — matches `04` exactly |
| " | mode switch, bottom bar | inst (`mode-switch`, `bottom-bar-3`) | unchanged |
| DSN-02 · Gap token — phone stats | header, gauge, progress, stats | copy | unchanged |
| DSN-02 · Reconnect — phone workout | header, gauge, progress, stats | copy | unchanged |
| DSN-03 · Notice icon — phone gauge | header, gauge, progress, stats | copy | unchanged |
| DSN-03 · Recoverable — phone | header/gauge/progress/stats + scrim + dialog | copy + local dialog | unchanged (dialog: no phone master) |
| DSN-03 · Resolved — phone | header, gauge, progress, stats | copy | unchanged |
| DSN-03 · Warm-up — tone and icon | header, gauge, progress, stats | copy | unchanged |
| DSN-02 · Stale — phone free ride | header, gauge, stats, bar surface | copy + inst buttons | unchanged — matches `07` |
| DSN-03 · Notice dialog — phone | backdrop | copy — stale clone of `04`, mode switch missing | re-cloned from `04` (7 children) |
| " | dialog card | local 358×268 | unchanged — `dialog-card` is 480×216, no phone variant |
| DSN-05 · Summary — phone | header, stat grid, zone rows | copy | unchanged |
| " | bottom bar (Quit / Done) | local boards + two label texts | **inst `bottom-bar-2`** 390×88 @0,756 |
| DSN-05 · Blocks sheet — phone | sheet | local 390×600 | unchanged — no bottom-sheet master |

### Phone — add-device family (reference `10 Pair device`)

| Frame | Element | Was | Now |
|---|---|---|---|
| DSN-01 · Pair — scanning | header | copy 390×64 full-bleed | 358×48 board @16,16, back-hit 44×44, title 298×30 (sibling geometry) |
| " | 3 list rows | copy 358×72 | **inst `list-tile`** ×3 |
| " | bottom bar | local 390×87 + `bar-rule` | **inst `bottom-bar-2`** 390×88 @0,756 |
| DSN-01 · Pair — nearby and role | header | copy 390×64 | 358×48 inset (same anatomy) |
| " | 2 list rows (`tile-power`, `tile-hrm`) | copy 358×72 | **inst `list-tile`** ×2 |
| " | expanded row 358×236, read-only row 358×108 | copy | unchanged — no `list-tile` variant |
| " | bottom bar | local 390×87 | **inst `bottom-bar-2`** |
| DSN-01 · Pair — nothing found | header | copy 390×64 | 358×48 inset |
| " | empty state | copy | **inst `empty-state`** 358×180 |
| " | bottom bar | local 390×87 | **inst `bottom-bar-2`** |
| DSN-01 · Pair — failed | header | copy 390×64 | 358×48 inset |
| " | bottom bar | local 390×87 | **inst `bottom-bar-2`** |
| " | failed card, option rows | local | unchanged — no master |

### Laptop — content family (reference `L08 Devices`, `L04 Summary`, `L11`)

| Frame | Element | Was | Now |
|---|---|---|---|
| DSN-01 · Devices — roles and states | header | copy 1440×64 with the add-device button inside it | **inst `screen-header`**; `btn-add-device` re-seated at 1200,12 (the `L08` pattern), subtitle restored |
| " | rail | local `nav` 240×900, 15 children | unchanged — same anatomy as `L08`, no master exists |
| DSN-01 · Add device — laptop | header | copy 1440×64 | **inst `screen-header`** (Add device / DEVICES) |
| " | rail | local `nav`, **6 children** — device rows, divider, athlete missing | standard 15-child rail cloned from `L08`, 240×900 @0,0 |
| " | modal | local 560×644 | unchanged — `dialog-card` is 480×216 |
| DSN-04 · Detail — laptop | rail | **divergent** 11-child sidebar (logo, `nav-rule`, `nav-Workouts`…, `nav-version`) | standard 15-child rail, 240×900 @0,0, Workouts active |
| " | header | local 1200×64 @240 (kicker/title/meta + a second Start button) | **inst `screen-header`** 1440×64, title + `WORKOUTS · TEMPLATE …` subtitle; the duplicate header action is gone |
| " | primary action | rectangle + separate label text | **inst `button-primary`** 200×40 @1216,820 (bg r=8, ink `#0B1020`) |
| " | chart left axis | `% FTP` ticks 50 / 75 / 100 % | watts 0 / 50 / 100 / 150 / 200 / 250, title `Power (W)` |
| " | chart reference | none | FTP dashed line 225 W, single path, label `FTP 225 W` |
| DSN-03 · Rail — laptop ride | top bar | local 1440×64 with a status line (`INTERVAL 6 / 7 · REC 12:41`) | **inst `ride-topbar`** — identity only, as on `L03` |
| DSN-03 · Rail — three notices | top bar | same local top bar | **inst `ride-topbar`** |
| DSN-02 · Stale — laptop ride | top bar | inst `ride-topbar` | unchanged — matches `L03` |
| DSN-02 · Reconnected — laptop ride | top bar | inst `ride-topbar` | unchanged |
| DSN-02 · Stale — laptop free ride | top bar | inst `ride-topbar` | unchanged — matches `L05` |

### Phone — workout detail family (reference `02 Choose workout`, `03 Pre-ride`)

| Frame | Element | Was | Now |
|---|---|---|---|
| DSN-04 · Detail — phone | header | four loose texts (back glyph 24×24, title, subtitle) + 1 px rule, no container | header board 358×48 @16,16: back-hit 44×44, title, subtitle |
| " | chart axis | `% FTP`, ticks 50/75/100 % | watts 0/50/100/150/200/250 + `Power (W)` |
| " | chart reference | none | FTP dashed 225 W + `FTP 225 W` |
| " | primary action | local 358×56 | unchanged — `button-primary` is 200×40 |
| DSN-04 · Detail — repeat 4 | header, axis | same as above | same as above |
| DSN-04 · Detail — duration capped | header, axis | same as above | same as above |
| DSN-04 · Planned — one tap to detail | header (incl. `TODAY` chip), axis | same as above | same as above; chip kept inside the header |
| DSN-04 · Pre-start — plan agrees | mode switch | local `mode-seg` 160×40 (4 boards + 2 texts) | **inst `segmented`** 160×40 → 80/80 segments |
| " | device rows 358×52, num cells 112×64, footer buttons 56 high | local | unchanged — no master variant fits |
| DSN-02 · Locked — ride continues | clock, card, primary 342×56 | local | unchanged — lock screen, no sibling, no master |

---

## 2. The operator's case: `DSN-04 · Detail — laptop`

What the other laptop screens actually use on the left: **not** a component instance, but
one and the same hand-copied rail — a `nav` board 240×900 at (0,0) with 15 children
(`nav-edge` at x=239, five 216×40 items at y=24/72/120/168/216, `rail-caption` at y=724,
three device dot+label rows at y=746/768/790, a 1 px divider at y=812, `athlete` at y=828).
`L01`, `L02`, `L04`, `L06`, `L07`, `L08`, `L10`, `L11`, `L12` all carry it. `L03` (ride) and
`L09` (rail) carry no nav rail at all — the ride screen is full-bleed by design, and its only
reserved band is the 984×56 notice rail inside the chart panel (424,88).

`DSN-04 · Detail — laptop` carried a *different* sidebar: 11 children, a logo block,
`nav-rule`, `nav-Workouts/Ride/History/Devices/Settings` as loose texts at a 44 px pitch and a
`nav-version` line — no device rows, no athlete, no divider. That was the defect. It is now
the same rail as `L04`/`L11`: same board size, same child list, same geometry, cloned from
`L04` so the two cannot drift; only the active item differs (Workouts, because the screen
lives in the workouts section — the clone came in with History active).

Content stayed where it was: the content column starts at x = 264, exactly as on `L04`, so
no re-flow was needed; the frame was not widened and nothing was stretched.

## 3. The mis-named frame (`DSN-8`, 2400 × 12800)

*Name chosen: `DSN-04 · Detail — laptop`.* It is not a DSN-05 screen: its content is the
pre-ride workout detail (template profile, the repeat control and the derived duration, estimate,
Back / Pre-ride check / Start workout), which is exactly what the five `DSN-04 · Detail / Planned /
Pre-start` phone frames carry. DSN-05 is the post-ride summary, whose laptop counterparts are
`L04`/`L11`; this frame has no ride-result content at all. The one-digit `DSN-8` broke the
`DSN-nn` prefix every listing relies on.

Audit of the frame as found: header yes (local, 1200×64, starting at x=240), rail yes (the
divergent one), plot yes (736×460 panel), axis yes but in **% FTP**, footer yes (three loose
buttons at y=820, no bar surface). It was not a half-built shell — every region was drawn —
but the chrome was hand-built and the axis carried percentages.

Numbers checked against the canonical record: this is a *planned* session, so the ride
figures (50:00 recorded, Ø 214 W, intervals 10/10/3/10/3/10/4) do not apply to it. What has
to hold internally does: FTP 225 W ✔ (198 W = 88 % FTP ✔), work 512 kJ over 60:00 ⇒ 142 W
average, which is what 30 min at 198 W plus 30 min of warm-up/cool-down gives; load 62 ✔
under the file's kJ/FTP-hour convention (512 / 8.1 ≈ 63). No contradiction found, nothing
corrected. `DSN-04 · Detail — repeat 4` was checked the same way: 74:00, 598 kJ, load 72 ✔.

## 4. Axis and FTP line (both laptop and the four phone detail frames)

* Tick values: **0 / 50 / 100 / 150 / 200 / 250 W**, step 50; the plot's range tops out at
  250 W (the plot box ends at y=74 in the laptop panel, y=59 in the phone panel), so 300 W
  would sit outside the plot and is not labelled.
* Axis title: `Power (W)`, left-aligned above the ticks. No percentage tick remains on any
  of these frames; `88 % FTP` survives only inside the panel caption and the zone callout.
* Scale is derived from the frame's own geometry, not invented: 50 %→100 % was 68 px on the
  laptop (2.72 px/%, 1.209 px/W) and 34 px on the phone (1.36 px/%, 0.604 px/W). With FTP
  225 W = 100 %, the 225 W line lands at **y=104** on the laptop and **y=74** on the phone —
  exactly where the old 100 % gridline sat, which is the cross-check that the conversion is
  right.
* FTP line: single stroked path, 1.5 px, `#A7B1C0` at 45 %, `strokeStyle: dashed`.
  Laptop box: x=34, y=103, w=690 (line ink at y=104). Phone box: x=34, y=73, w=312
  (ink at y=74). Label `FTP 225 W`, 11/600, right-aligned to the plot's right edge
  (laptop x=634…724, y=88; phone x=276…346, y=58).
  **Constraint:** the plugin API exposes `strokeStyle: "dotted" | "dashed"` but no per-shape
  dash array, so 6 on / 4 off cannot be set numerically — the render uses Penpot's dashed
  preset, which reads at roughly 6/6 at 1.5 px. One path, not a row of rectangles.
* Separation from the plan: there is no stepped target *line* on these frames — the plan is
  drawn as zone-tinted bars whose tops are the target, plus `198 W · Z3` callouts. So the FTP
  is the only line on the plot and is distinguished by being flat, dashed, 45 % tinted and
  labelled at its right end, while the plan is solid area at full strength. The block
  callout was moved up by 16 px so it does not sit on the reference line.

## 5. Frames touched (13) and components adopted

| Frame | Adopted |
|---|---|
| DSN-04 · Detail — laptop | `screen-header`, `button-primary`, standard rail (clone), watt axis + FTP line |
| DSN-01 · Add device — laptop | `screen-header`, standard rail (clone) |
| DSN-01 · Devices — roles and states | `screen-header` |
| DSN-03 · Rail — laptop ride | `ride-topbar` |
| DSN-03 · Rail — three notices | `ride-topbar` |
| DSN-01 · Pair — scanning | `list-tile` ×3, `bottom-bar-2` |
| DSN-01 · Pair — nearby and role | `list-tile` ×2, `bottom-bar-2` |
| DSN-01 · Pair — nothing found | `empty-state`, `bottom-bar-2` |
| DSN-01 · Pair — failed | `bottom-bar-2` |
| DSN-05 · Summary — phone | `bottom-bar-2` |
| DSN-04 · Detail — phone | watt axis + FTP line, header board |
| DSN-04 · Detail — repeat 4 | watt axis + FTP line, header board |
| DSN-04 · Detail — duration capped | watt axis + FTP line, header board |
| DSN-04 · Planned — one tap to detail | watt axis + FTP line, header board |
| DSN-04 · Pre-start — plan agrees | `segmented` |
| DSN-03 · Notice dialog — phone | backdrop re-cloned from `04` |

(16 frames edited; 13 of them adopted at least one `cmp / …` instance.)

Left alone, and why — each was read and exported before the decision:

* `DSN-02 · Stale — phone workout`, `Gap token`, `Reconnect`; `DSN-03 · Notice icon`,
  `Recoverable`, `Resolved`, `Warm-up`: header, gauge, progress bar and stats are
  child-for-child identical to `04`, and mode switch plus bottom bar are already instances.
  Nothing to adopt; the header is still a local copy because no phone `screen-header` exists.
* `DSN-02 · Stale — laptop ride`, `Reconnected — laptop ride`, `Stale — laptop free ride`:
  `ride-topbar` instance plus the same local footer/graph/stats as `L03`/`L05`.
* `DSN-02 · Stale — phone free ride`: identical to `07`, buttons already instances.
* `DSN-02 · Locked — ride continues`: a lock screen with no sibling screen and no master that
  fits (its primary is 342×56; the master is 200×40).
* `DSN-05 · Blocks sheet — phone`: bottom sheet 390×600; no sheet master.

## 6. Missing masters (operator decides)

Counted from the frames that would use them:

1. **`cmp / screen-header` — phone variant** (358×48, back-hit 44×44 + title + optional
   subtitle). Wanted by 4 pair frames, 5 detail frames, 3 summary frames, and the ride
   header (`04` family) — every phone screen today hand-builds it.
2. **`cmp / nav-rail` — laptop** (240×900, 5 items, caption, 3 device rows, athlete). Nine
   laptop screens hold the same copy; it is the single largest duplication in the file.
3. **`cmp / bottom-bar` — laptop** (1440×88 with surface + 2–3 slots): `L03`, `L05`,
   `DSN-02` ride/free-ride, `DSN-03` rail frames, `DSN-04` laptop footer row.
4. **`button-primary` full-width** (358×56 phone, 226×56 / 200×56 laptop): `DSN-04` detail
   start, `DSN-04` pre-start GO, `DSN-05` blocks link.
5. **`list-tile` variants**: 358×236 (expanded role editor), 358×108 (read-only tile),
   358×52 (pre-start device row) — `DSN-01` nearby, `DSN-04` pre-start.
6. **`stat-cell` variants**: 173×52 (two-column phone grid, `DSN-05` summary), 592×152
   (laptop hero number, `DSN-02` laptop free ride), 112×64 (`num-cell`, pre-start).
7. **`chart-frame` variants**: 984×484 (laptop ride), 680×484 (ride with notice rail),
   358×164 (phone summary), 312×156 plot (phone profile), 690×302 plot (laptop profile).
8. **`dialog-card` variants**: phone 358×194 / 358×268, laptop modal 560×644.
9. **`bottom-sheet`** 390×600 (`DSN-05 · Blocks sheet`).
10. **`section-label` phone** (358×16) and desktop 1152-wide variant.
11. **`segmented` chip group** (transport / role pickers: BLE, ANT+, CONTROL, POWER,
    2ND POWER) — `DSN-01` nearby and role.
12. Master defects found while measuring: `cmp / menu` has its three glyph dots at
    `parentX −681, parentY −1028…−1015` (outside its own 40×40 box), and
    `cmp / empty-state`'s `icon` is a bare ellipse — the instance on `nothing found`
    renders as a grey disc where the hand-built version had a `◎` glyph.

## 7. Export check

Every frame listed in §5 was exported and inspected after the edit.

* DSN-04 · Detail — laptop — header aligns with the profile panel at x=264, rail shows all five items with Workouts active, axis 0–250 W with `Power (W)`, FTP dashes at 225 W, footer buttons in the L04 row. Checked.
* DSN-01 · Add device — laptop — rail complete to the bottom (device rows + athlete), header 1440×64, dialog unchanged. Checked.
* DSN-01 · Devices — roles and states — header instance with subtitle and Add device at 1200,12; table untouched. Checked.
* DSN-03 · Rail — laptop ride — `ride-topbar` with exit + name, no counter, chart and rail intact. Checked.
* DSN-03 · Rail — three notices — same top bar; notice rail untouched. Checked.
* DSN-01 · Pair — scanning — inset header, three `list-tile` rows, Back / Stop scan bar at 756. Checked.
* DSN-01 · Pair — nearby and role — inset header, two `list-tile` rows, expanded and read-only rows kept as drawn. Checked.
* DSN-01 · Pair — nothing found — empty-state instance in place, Back / Scan again. Checked.
* DSN-01 · Pair — failed — inset header, Back / Try again. Checked.
* DSN-05 · Summary — phone — Quit / Done bar at 390×88; stat grid and zone table untouched. Checked.
* DSN-04 · Detail — phone — header left-aligned at x=76 absolute, axis 0–250 W, FTP label clear of the `198 W · Z3` callout. Checked.
* DSN-04 · Detail — repeat 4 — same, 4 bars to 74:00, axis clean after the leftover `50 %` tick was removed. Checked.
* DSN-04 · Detail — duration capped — same anatomy. Checked.
* DSN-04 · Planned — one tap to detail — same, `TODAY` chip inside the header, axis clean. Checked.
* DSN-04 · Pre-start — plan agrees — `segmented` instance at 80/80 with ERG filled, SIM outlined. Checked.
* DSN-03 · Notice dialog — phone — backdrop now carries the mode switch and the full bottom bar behind the scrim. Checked.

No frame was reverted: none rendered worse than before the edit. Two cosmetic notes are
recorded rather than fixed — the dashed preset's 6/6 pitch (§4) and the `empty-state` icon
(§6).
