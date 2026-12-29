# Laptop screens — first draft

Same features as the app, different composition. The shell is §19 of the style guide:
**1440 × 900**, navigation rail **240** wide, content area **x = 264 … 1416** (1152 wide,
24 padding inside the 240 rail), top bar **64** high.

Every number below is geometry, not taste — the app and the laptop must agree on
tokens, states and wording, and differ only in composition.

## Shell

| Part | Geometry |
|---|---|
| Navigation rail | 240 × 900, `bg.surface`, 1 px `border.subtle` right edge, padding 12 |
| Rail items | 216 × 40, `radius.md`, icon 20 + `body`; active = `bg.subtle` + 3 px brand bar |
| Rail footer | device strip (Main + link score) + athlete name, above a 1 px divider |
| Top bar | 264 … 1416, y = 24, height 64: title `title.screen` left, actions right |
| Content | y = 104 … 876 |

Section list: **Ride, Workouts, History, Devices, Settings**.

Nav icons are drawn glyphs in `text.secondary` at x=16 (20 px), never grey squares; labels
start at x=44. The nav footer is one geometry in all twelve frames: `Wahoo Kickr` 13/600
at y=760, `Main · ●●●` 12/400 at y=782, a 1 px divider at y=812, athlete at y=828, all
inside a 192-wide block at x=24.

**Bottom rule:** every bottom-anchored bar ends at **y = 852** (24 px margin). Ride bars are
44 high (y=808), content footers 40 high (y=812) — the bottom edge is what lines up, not the top.

## L01 Workouts (library)

The column opens with `YOUR WORKOUTS` — the athlete's own templates, not bound to a time
slot, always first — and then the four starter groups 30 / 60 / 90 / 120, one session in
each. A row is 120 high on the laptop (108 when five sections have to fit), the whole row
is the target, and the preview profile is the session's own shape in its zone colours.

- Filter chips 40 high at y=104: `All`, `Sweet Spot`, `Threshold`, `VO₂max`.
- List column **640** at x=264, y=160. Row 88 high, `bg.surface`, `radius.md`,
  inset 12: name `body` 600, meta `body.small` secondary, profile thumbnail
  240 × 40 at the right with a y-axis.
- Detail column **488** at x=928: preview graph 488 × 220 with axis labels, name
  `title.section`, meta line, then `Start` (primary 488 × 40) and `Free ride`
  (secondary 488 × 40) at the bottom of the panel.
- The selected list row carries the same 1 px brand border and 3 px left bar as the app.

## L02 Ready to ride

- Left column 640: `setup-column`, a flex column 640 × 452 at (264, 13004), six children,
  cross-axis `fill` so every row is 640 wide at x264. Gaps are layout-held (row gap 0 plus
  per-child top margin), top to bottom: three stepper rows 640 × 96 at y 0 / 96 / 192
  (gap 0 — the row already ends 12 px under its range line), `MODE` section label 640 × 20
  at 292 (gap 4, i.e. 16 px of ink), the ERG/SIM split control 640 × 44 at 320 (gap 8),
  the read-only planned-duration block 640 × 60 at 388 (gap 24, was 78). Inside a row:
  `−` 44 × 44 at x264, value slot 86 × 44 at 541, `+` 44 × 44 at x860.
- Right column 488: devices table — five rows 56 high, columns
  `Category · Device · Status`, status text plus dot, never colour alone; the `STATUS`
  header sits at x1300, flush with its values (was 1284).
- Rail: no device strip on this frame. The table plus `4 sensors ready · ERG` state the
  devices once, so the `DEVICES` caption and its three rows are hidden on the `nav-rail`
  instance (they stay in the master for the frames that have no table); the divider and
  the `Xy8000` footer stay at 812 / 828.
- Footer: `GO` primary 488 × 40 aligned to the right column, `Back` text action left.

## L03 Ride (the core)

**Full screen — the ride owns the canvas.** No nav rail on this frame: 15 % of the width
and 0 % of the attention while the athlete is working. The rail returns on L04. Navigation
is locked mid-ride; the exits are the topbar chevron (700 ms hold) and the OS fullscreen
exit, never a permanent menu.

| Region | x | y | w | h |
|---|---|---|---|---|
| Topbar | 0 | 0 | 1440 | 56 |
| Power | 32 | 88 | 360 | 128 |
| Target | 32 | 232 | 360 | 68 |
| Trio (HR · cadence · interval left) | 32 | 316 | 360 | 96 |
| Interval queue | 32 | 436 | 360 | 376 |
| Chart | 424 | 88 | 984 | 484 |
| Overview strip | 424 | 596 | 984 | 64 |
| Session strip | 424 | 684 | 984 | 104 |
| Bottom bar | 0 | 812 | 1440 | 88 |

- Numbers: `206` at 64/700 with `W` in its own slot, `+4 W vs target` under it; target
  32/600 with a 4 px zone chip; HR, cadence and interval-left as a 32 px trio.
- Chart: plot 488 … 1392 (904 px), power lane 288 high (0–400 W), HR lane 112 high
  (60–200 bpm), 64 px left gutter, no right axis, no legend — lanes are labelled in place.
- The queue is a queue, not an archive: current block as a raised card with a 2 px progress
  line, four upcoming rows, finished collapsed to `3 done · 42:10`.
- Bottom bar: `Pause` is the only brand fill; `Lap` and `End` are outlines; ERG/SIM switch
  and the three device chips sit right.
- No NP, no IF, no TSS anywhere (DATA-14) — the session strip carries all five session
  facts in one row: **elapsed, work, average power, average cadence, remaining**. **No
  clock lives in the topbar at all** (2026-12-06): the header holds identity and exit, and
  the numbers that change every second sit together where they can be compared.
- **The interval progress has one home too**: the queue header reads `5/7 done`, which
  states the count and the state in the same three words. The topbar chip that used to say
  `INTERVAL 6 / 7` is gone, because two counters for one queue is one counter too many.

## L04 Summary

- Six stat blocks in a 3 × 2 grid (368 × 96) at the top.
- Zone bar full width 1152 × 16, then a zone table (5 columns: zone, time, share,
  avg W, avg HR) 12 rows at 36 high.
- `Details ›` in the top bar opens L11.
- Sync row and `Done` primary at the bottom right.

## L05 Free ride

> **Design record (2026-12-24, #348; no Penpot call made):** the live wide free
> ride is the L03 composition without a plan — stats column with power, target
> when set, trio and `CurrentBlock`; live graph with playhead; footer stepper;
> topbar `Free ride · Manual …` — and no bar at all. The sketch below is the
> frozen 2026-12-06 frame and is kept for the record only.

- Full-screen shell like L03 — no rail — but **no chart while the athlete is working**
  (2026-12-06): a ride in progress shows one instrument, never a wall of traces. The
  chart belongs to the finished ride.
- Where L03 has its chart, L05 shows the neutral elapsed panel: `12:41` at 64, `AVG POWER
  171 W · NO PLAN` beneath it, nothing else. No zones, no target band, no overview strip.
- The target block reads `GRADE +3.2 %`; the queue column is replaced by the free-ride
  stats (elapsed, resistance, power, HR).
- The mode is a **two-segment `ERG | SIM` control** in the bottom bar with `SIM` active,
  not a lone button; `Pause` is still the only brand fill and the ride has no lap action.
- N.A. in the heart-rate block when no strap is paired.

## L06 Setup

- One column, 1152 wide, five permission rows 64 high: checkbox 24, title `body`,
  purpose `body.small`, and a status word (`Granted`, `Denied`, `Not asked`) plus
  `Open settings` where it is denied.
- Right of each row a 120-wide status chip; denied rows get the danger icon.
- `Continue` primary at the bottom right.

## L07 Settings

- Two columns of grouped rows: left `Athlete` (FTP, max HR steppers 312 wide),
  right `Signals` (three toggles), then `Sync` (row → L10) and `Workouts`
  (`Restore starter workouts`).
- Row 56 high, label 15/600, value 13 secondary, 1 px divider between rows.

## L08 Devices

- Table 1152 wide: `Category · Device · Connection · Signal · Priority`.
- Signal is three bars, never a score number.
- Row actions on hover: `Forget`, `Set as measurement source`.
- `Add device` primary in the top bar; scanning state shows a progress line under it.

## L09 Notice rail

- The reserved rail over L03: a 984 × 56 band at the top of the chart panel (424, 88), `bg.raised`,
  top corners 12, a 1 px `border.subtle` hairline at its bottom edge.
- `cmp / notice-row` 740 wide at 12, 6: severity dot, label, one line of cause. Two slots
  `Pause` (primary) and `Sim` (secondary) 96 × 32, centred on the row's 28 px line at 772 and 876 —
  the rail keeps its 56 px whether the slots are there or not.
- No dialog, no scrim: NTC-02 gives the laptop the rail and the phone the dialog.

## L10 Sync

- Connection row with dot and `Connected · nothing synced yet`.
- Four category rows 56 high with switches — metadata, workout download, library,
  ride upload — all off by default.
- `Disconnect` as a destructive button (fill danger, label `bg.canvas`).

## L11 Ride details (the graph)

The details screen is **not a list of tables** — the operator's verdict on the first
version was "totally overblown": zones, intervals, devices and gaps stacked as five walls
of text, on a screen whose whole job is to let him look at the ride he just did.

- One chart, the same component as L03, but over the whole ride: 1152 wide, plot 1088,
  power lane plus HR lane, min/max per column — never an average, never a spline — so a
  sprint stays a spike at this compression.
- Zone bands behind the power lane at 14 %, interval boundaries as 1 px dashed verticals,
  x axis in minutes of the 50:00 recording.
- Axis labels carry real values: 0–400 W in 50 W steps, 60–200 bpm in 20 bpm steps, and a
  hover cursor naming power, heart rate and the interval at that second.
- Below the chart one line of facts, not a table: `1:04:12 · 50:00 recorded · 171 W avg ·
  268 W max · 512 kJ · SS 30:00 · 87 rpm · 142 bpm`.
- Devices and sync collapse to a single 24-high text line under the facts
  (`Wahoo Kickr · Assioma pedals · Garmin HRM · synced 12:04`). **No gap list** — sensor
  gaps are recorded but never shown (2026-12-06).
- Reached from L04's `Details ›` and from an `L12 History` row click (the row opens L11 for that ride); `‹ Back` in the topbar returns.
- Q35 = b adds the five-band HR-zone time block under the snapshot line (`50–60 % … 90–100 %`, bpm range, stored time in neutral chips, no power-zone colour); it is the only zone display on L11. A merged ride opened from History names both sources on its `sources` line.

## L12 History

- Table of rides: date, name, duration, avg W, NP-free, TSS-free — no invented metrics.
- Row click or Enter opens **L11 Ride details** for that ride (aligned on L11, 2026-12-19; L04 stays the post-ride summary); a merged row names both sources and opens the primary ride. Empty state is a single line of text, no illustration.
- **Bands (2026-12-12).** Header bottom `17 264`, filter strip `16, 17 288` · 1152×40, table `264, 17 344`
  · 1152×376: **24 px** under the header, **16 px** between filter strip and table (was 0 and 0). The
  table moved down 40, so its header band starts at `17 344` and the six rows at `17 384 … 17 720`.
- **The selected row is square.** `history-table/row-1` is the selection — 1152×56, no fill, 1 px inner
  `#5B8CFF` stroke — and its radius was 8 on all corners; it is `0` now, like `row-2 … row-6`. Not a
  master: the fix is local to this frame. (`DSN-06 · Duplicate ride — laptop`'s own `row-1` at
  `1752, 51 044` was 8 and is `0` since 2026-12-12: the selection defect existed on both frames.)
- **Multi-select (issue 419, 2026-12-29).** The frame predates the review pass: a leading
  checkbox column joins the table on the 1152 plan `Checkbox 48 · DATE 152 · WORKOUT 356 ·
  DURATION 152 · AVG W 132 · WORK 116 · Spacer 18 · SYNC 140 · Chevron 38` (row 56, head band
  40), the header checkbox is `Select all` with the indeterminate state, a checked row is
  `data-checked="true"` on `color.bg.subtle` while the focus keeps its 1 px `#5B8CFF` rim, and
  the batch `Delete N…` / `Sync N` actions live in the shared shell footer (`.sb-wide-action-bar`)
  with the count line (`3 selected` + `Clear selection`) beside `Clear filters`. The full
  record, the compact composition and the selection states are in
  [`dsn-06-history-actions.md`](dsn-06-history-actions.md) `History multi-select and batch
  actions`.

## The sample ride (canonical numbers)

Every screen that shows a finished ride uses this one record, so the frames cannot drift
apart: the ride of **02 Dec 2026**, **duration 1:04:12** (of which 50:00 recorded and 14:12
paused), **avg 171 W**, **max 268 W**, **work 512 kJ**, **cadence 87 rpm**, **heart rate 142 bpm**.
The numbers are
arithmetically consistent: 171 W over 3000 s is 513 kJ, and a 90 % block on a 225 W FTP is
203 W, which sits in **Z3** (76–90 %) and inside the **Sweet Spot band** (88–94 %).

Zones over the 50:00 recorded — Z1 Active recovery 14:00 · 28 % · 117 W · 108 bpm;
Z2 Endurance 06:00 · 12 % · 135 W · 128 bpm; Z3 Tempo 30:00 · 60 % · 203 W · 148 bpm;
Z4–Z7 00:00 · 0 %. **Sweet Spot — a band, not a zone — 88–94 % FTP, 30:00, 60 %.**

Seven intervals: warm-up 10 min 55 % (124 W target, 118 W avg, 87 rpm, 121 bpm) ·
three Sweet Spot blocks 10 min 90 % (203 W target; 205 / 206 / 204 W avg; 88 / 89 / 87 rpm;
146 / 148 / 150 bpm) · two easy blocks 3 min 60 % (135 W target; 133 / 131 W avg; 82 / 81 rpm;
132 / 134 bpm) · cool-down 4 min 50 % (113 W target, 108 W avg, 78 rpm, 126 bpm).

## Parity rules carried over
- One primary per view.
- Severity never carried by colour alone.
- N.A. for a missing source, in the same place the value would have been.
- A free ride has no zones.
- The dialog is the only floating surface.
