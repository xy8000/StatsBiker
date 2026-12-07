# Open design fixes — status after the 2026-12-07 pass

Working list. Each line is an operator comment, kept verbatim in meaning, with the fix that
resolves it and its current status. Screens listed by frame name.

Legend: **done** — changed in the file and verified with an export · **left open** — not changed,
with the reason.

## Triage

Pure design fixes (deletions, alignment, colour, spacing, labels, contradictions with a feature)
were in scope. The 60 coverage gaps in `coverage-matrix.md` are missing screens and were not
touched: they need new frames and requirements decisions, not edits to the 24 existing ones.

Counts this pass: **27 items fixed · 2 items from this list left open · 1 cross-cutting block left
open · 60 coverage gaps out of scope.**

## Laptop

1. **L03 — green device dot in the topbar.** → **done.** `device-dot` removed from the
   `cmp / ride-topbar` master (it is an instance, so the copy cannot be edited directly); the
   instance on `L03` and the one on `L05` both lost it. Read back: master children are now
   `bottom-rule · exit · name`.
2. **L03 — three-dot menu.** → **done.** `menu-slot` removed from the same master; `L03` and `L05`
   headers carry exit + name only.
3. **L02 — `Back` and `GO` sit too high.** → **done (already in place, no edit).** `action-back`
   is 120×40 at (264,820), `action-go` 200×40 at (1216,820): bottom edge 860, inside the
   800–860 content floor, `GO` right-aligned to 1416. The item was written against an older build.
4. **L06 / L07 — FTP and max-HR steppers not congruent with the pre-ride screen.** → **done.**
   The control is one master, `cmp / stepper` (190×96: label 190×16 at y0, `−` 44×44 at (0,20),
   value slot 86×44 at (52,20), `+` 44×44 at (146,20), range line 190×16 at y68). All instances
   are now on that geometry; `L02` and `L06` groups are centred in their columns
   (`L02` at x=225, 385 → see item 15 below; `L06` at 193 / 769 of two 576 columns). `L07` keeps
   its two instances stacked at x=0 in the 560-wide athlete column — that is the column's own
   geometry, not a second control.
5. **L06 — `Continue` sits too high.** → **done (already in place, no edit).** `btn-continue` is
   200×40 at (1216,820), bottom edge 860.
6. **L08 — fallback rows.** → **done (already in the file).** `row-fallback-trainer` at y320 and
   `row-fallback-power` at y376 are present with their own dividers, below `row-second`.
7. **L10 — too much space under the screen name.** → **done.** `L10` already ran the
   `cmp / screen-header` instance (title 24/600 at y6, subtitle 20 at y38). The body was still
   starting at y124; the whole block (`overline-sync`, four rows, four dividers, the offline note)
   moved up 36 px, so `SYNC PER CATEGORY` now sits at y88 — 24 px below the 64-high header.
8. **L12 — the `Ride` column icon does not render.** → **done.** `ride-icon` (16×16, empty, only on
   `row-1`, with no column header of its own) dropped. The six named columns were re-tiled across
   the full 1152 table: DATE 0/160 · WORKOUT 160/360 · DURATION 520/160 · AVG W 680/140 ·
   WORK 820/140 · SYNC 976/176. Numeric headers and cells are right-aligned on their column edge;
   the sync dot sits at each row's 960 and its word at 976.
9. **L12 — the three-dot menu should be a component.** → **left open.** `menu` exists as a master and
   `menu-slot` lives inside `cmp / screen-header`, but inside the master it is three plain 3×3
   rectangles, not an instance of `cmp / menu`. Converting it re-seats the header on eleven laptop
   frames at once and needs its own pass; doing it here would have put an unverified master change
   under ten finished screens.
10. **01 Home — `Settings` tab icon can go.** → **done (already in place).** The tab bar carries four
    tabs at x 0 / 90 / 179 / 269 (Home · Workouts · Ride · History), 90 wide each.
11. **01 Home — one footer for a backgrounded ride, on `01`, `02`, `13` and the setup screens.**
    → **left open.** `01` has the `session-footer` (`37:30 · paused` + `Resume`); `02`, `13`, `08`
    and `03` have no footer at all. Adding one to four frames is new screen state (a running-ride
    strip on pickers and setup), not a deletion or a realignment, and it would invent layout on
    screens whose content already fills the column.
12. **08 Setup — permission rows should use the same list tile as `10 Pair device`.** → **done
    (anatomy).** Both screens now use one tile: 358×72, `bg` + 6 px `status-dot` at (16,18) +
    `name` 15/600 at (32,12) + `meta` at (32,32) + `status-label` right-aligned at 258. `08`'s five
    rows are local boards with that anatomy rather than `cmp / list-tile` instances — the binding
    is the remaining half of the component item, not a visual difference.
13. **10 Pair device — tiles have too much empty space, 88 → 72.** → **done (already in place).**
    `tile-kickr` / `tile-pedals` / `tile-strap` are 358×72 at y 112 / 200 / 288 for 88 pitch; dot +
    name on one line, meta on the second, status on the right.
14. **`stepper` master height.** → **done.** Master board grown from 190×76 to 190×96, so the
    `bounds` layer (y68, h16 → 84) is no longer clipped by 8 px; the master now matches the 96-high
    instances instead of the instances being resized away from it.

## Mobile

15. **L02 — the stepper column does not line up (operator, 2026-12-07).** → **done.** The three
    controls were already `cmp / stepper` instances (component `stepper`, `isComponentInstance()`
    true at (65,0), (385,0), (65,96)), so the misalignment was the master's: inside the 86-wide
    value slot the `value` box was 62 wide, **left**-aligned, and each instance carried its own
    `unit` override at x 66/58/70 (w 20/28/16) — so "225 W" and "100 %" produced two different
    gaps. Master fixed once: `value` 54 wide at x0, **right**-aligned (ink ends at 54); `unit` 28
    wide at x58, left-aligned. Every instance (3 on `L02`, 2 on `L06`, 2 on `L07`) was re-set to
    those numbers. `L02`'s three groups then stacked in one column at x=225, y 0 / 96 / 192, so
    FTP · MAX HEART RATE · SCALE read as three values with their units on one vertical line. The
    column is 292 high (was 268, `clipContent` on) or the third range line was cut.
16. **01 Home — the ERG/SIM control (operator, 2026-12-07).** → **done, with one correction.** The
    frame carried **no** ERG|SIM control at all, hand-built or otherwise, so there was nothing to
    remove. The control from `07 Free ride` was cloned onto `01` at (137,636), 116×36, ERG left /
    SIM right, SIM active — identical geometry to `07`'s. Correction to the brief: `07`'s control
    is **not** a `cmp / segmented` instance either (`isComponentInstance()` false); it is a local
    board 116×36 (fill `#212936`, segments 54×28, active segment `#2A3340`, inactive none) that
    only looks like the component. Cloning it is the closest thing to "the same instance"; a real
    `cmp / segmented` at 116×36 would be a second variant of that master, which the brief forbids.
17. **L06 — the `−`/`+` controls under `Your numbers` (operator, 2026-12-07).** → **done (verified,
    no replacement needed).** The block is `div-setup` (rule 1152×1 at y360) · `section-numbers`
    (a `cmp / section-label` instance) · `rule-numbers` (1152×1 at y416) · **two `cmp / stepper`
    instances**, 190×96 at (193,429) and (769,429). Nothing there is a local `−`/`+` square. Their
    order was MAX HEART RATE then FTP — reversed against `L02` — so the two instances swapped
    content (label, value, unit, range line) to FTP / 225 / W / 150 – 300 W and MAX HEART RATE /
    185 / bpm / 150 – 220 bpm. `L07` carries the same two instances (190×96 at (0,45) and (0,153),
    FTP above max HR, same order as `L02`), so the `−`/`+` squares, the value line and the range
    line are the same object on both screens; only the placement differs — two 576-wide columns on
    `L06`, one 560-wide column on `L07`.

## Cross-cutting

- Components to define and use, in this order: **Screen header**, **Stepper**,
  **List tile** (device / permission), **Segmented control**, **Menu button**,
  **Device chip**, **Chart**. → **left open as a block.** Screen header and stepper are now the
  single definition on the screens that use them (`L02`, `L06`, `L07`, `L08`, `L10`, `L11`, `L12`);
  `list-tile`, `segmented` (the 116×36 mode control), `menu`, `device-chip` and `chart` still have
  hand-built copies on the frames listed in `structure-matrix.md`. Converting them is a per-family
  pass, one brief per family, and none of it is a deletion.

## Deletions and realignments made outside the list above

| Frame | Item | Status |
|---|---|---|
| `L03` | `Lap` in the ride bar — LIVE-05 says there is no lap concept | done — `bottom-bar/lap` removed, `Pause`/`End` re-cut to 168 + 16 + 168 so the action group still fills 32→384 |
| `L09` | `Lap` in the ride bar behind the scrim | done — removed, same 168/168 redistribution |
| `L09` | `notice-toast` (480×64) — NTC-02 allows one surface per client | done — toast removed; `notice-chip` (172×24) stays as that one surface. NB the file loses the "×" dismiss with it; a chip-only notice has no dismiss, which is what a non-blocking chip implies |
| `L03`, `L09`, `L11` | chart `legend` — §21: lanes are labelled in place | done — three legends removed; lane labels (`POWER`, `bpm` / `POWER`, `HEART RATE`) remain |
| `L04` | `zone-bar/seg-z4…z7` (2 px dividers for zones never entered) | done — z1/z2/z3 re-cut to 321 / 138 / 689 (+2 px gaps = 1152) |
| `05` | `zone-bar/seg-z4…z7` | done — 99 / 43 / 212 (+2 px gaps = 358) |
| `L04` | zone-table columns did not tile the table | done — ZONE 0/380 · TIME 380/200 · SHARE 580/180 · AVG W 760/200 · AVG HR 960/192, header and all seven rows on the same five ranges, numeric columns right-aligned |
| `L04` | `sync-state` was at page (−4236, −924) — off-canvas, so "Synced to Intervals.icu" was not rendering at all | done — board resized 360×20 and placed at (264,700) under the `of which SS` line |
| `L05` | ride bar left two controls at their old 96/128 widths | done — `End` and `Pause` re-cut to 168 + 16 + 168, the same slot geometry as `L03` |
| `07` | `gauge-fill` — a target-relative arc on a ride with no target | done — fill layer deleted, `gauge-track` kept; the gauge reads as one grey arc. Deleting it re-flowed the frame's flex column and pushed `bar-surface` 28 px past the 844 floor (the bar rendered clipped in the export); `spacer` (358×52 at y704) and `bar-surface` (0,756) are now absolute, which pins the bar back into its original 756–844 band |
| `07` | invisible 114-px `slot-next` corpse at (2410,772) | **not present.** A full-frame scan for `/slot/`, `visible === false` and any child right of x=250 returns only the two gauge `base-background` helpers, which the gauge needs. `bar-surface` holds `bar-rule`, `cmp / button-secondary` (16/179), `cmp / button-primary` (203/179) — two slots, no third. Nothing to delete |
| `L11` | axis titles without their scale | done — `Power (W)` and `Heart rate (bpm)`, right edge still 1152 |
| `L11` | devices line product-first | done — `Trainer · Kickr · Power · Assioma · Heart rate · Garmin HRM · synced 12:04` |
| `L02` | three steppers in one column (item 15) | done — see item 15 |

## No requirement behind it

Deleted as dead UI (the element existed, no feature asks for it, and at least one feature forbids it):

- `Lap` on `L03` and on `L09` — LIVE-05: "there is no separate lap concept in the app, the data or
  the export". It existed laptop-only and no screen consumed it.
- `L09` notice toast — NTC-02 (one surface per client) and CLU-12 ("no modal, toast, sheet").
- Chart legends on `L03`, `L09`, `L11` — §21, lanes are labelled in place, and POWER was already
  labelled in place on all three.
- `L04` and `05` zone-bar `seg-z4…z7` — zones the ride never entered, drawn as 2 px dividers.
- `L12` `ride-icon` — an unheaded, empty 16×16 column mark on one row only.
- `07` `gauge-fill` — a target-relative arc on a screen with no target.
- `L03` header `device-dot` and `menu-slot` — the device state is in the bottom bar's chips, and the
  laptop ride has no menu destination.

Left for a requirements decision (the element may be real product surface; deleting or keeping it
is not a design call):

- **`01` paused-ride footer** (`37:30 · paused`, `Resume`) — no feature describes leaving a ride and
  coming back from Home; `coverage-matrix.md` reads it as an unrecorded requirement (PLT-22
  background recording). Kept pending a feature row.
- **`L08` fallback rows** (`Fallback trainer`, `Fallback power measurement`) — DEV-04 covers a
  second trainer and per-metric priority, not a designated fallback. Kept; either DEV-05/DEV-07
  gains the failover sentence or the rows go.
- **`L08` `SIGNAL` column and `10` three-dot score** — CLU-04/CLU-19 are v1.x cluster features, and
  the two screens draw the same idea two ways. Kept, pending a "link quality is v1 display" row.
- **`12` / `L10` `Disconnect`** — SYNC-16 describes the four switches, SYNC-09 the credential;
  nothing describes what disconnecting does to the queue. Kept.
- **`L01` `New workout`** — only WKT-15 (in-app editor, `could`) could own it and no editor frame
  exists. Kept until the editor is decided.
- **`09` `Version 0.1.0`, `L01` `5 sessions · 30 to 120 min`, `L12` `6 rides · all synced`** —
  decoration with no feature behind it (PLT-10 wants the version inside exportable diagnostics).
  Kept; they are the first thing to drop when a header needs room.
