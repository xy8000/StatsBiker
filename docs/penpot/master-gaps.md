# Master gaps — decisions the masters carry

Status: current as of 2026-12-09. Page `Page 1`, root frame `Root Frame`.
Companion to `component-inventory.md` (where the masters sit) and `page-order.md`
(where the screens sit). This file records the geometry and content rules that a
master encodes, so a screen can inherit them instead of re-deciding them.

## Device rows and the link score — one master, one rule

**A dot-led row is a master, not a drawing.** `cmp / device-row` (512 × 60) and
`cmp / device-row-tile` (358 × 72) carry one anatomy: dot · name · meta · trailing
state word · hairline. A device row is built by instancing one and overriding text,
never by placing an ellipse beside a text. DSN-01 held **sixteen hand-built dots**;
six are now instances (four `Add device` rows, the two expanded `Pair` tiles) and every
one of the six measures **−0.2 px** to the name's cap centre. The ten that remain are
not device rows and keep their own placement: seven `signal-dot`s in the `Devices`
table, where the dot annotates a `SIGNAL` cell rather than leading an identity line
(+0.35 px), two scan-source dots (+2.65 px), and the failed-card dot (+0.65 px).

**The dot sits on the cap-height centre, not on the line box.** The rule is
`capCentre = textBounds.y + 0.55 × fontSize`, with `textBounds.y` read as Penpot
reports it (page coordinates). For a 16 px name that is 8.8 px below the ink top, so a
6 px dot at `py 12` centres at `y + 15` on a name at `py 8`. This is the convention
`cmp / cluster-row-wide` (−0.2 px) and `cmp / cluster-row-phone` (+0.75 px) already
follow; the two new masters repeat it, so no instance needs a nudge.

**The link score belongs to the peripheral, never to the device** (CLU-04 "score every
peripheral's link, not the device", CLU-19 "no device-level rating is shown anywhere",
§8.7.1 "shown per peripheral, next to its name, as three bars"). It is three bars
after the peripheral's own name — `Trainer · Tacx NEO 2T · ●●●`, `HR strap · Polar
H10 · ●●○` — in `LEASES` and in the phone twin's lease rows, and nowhere else. A row
that names a **device** carries `TRANSPORT` (`Wired` / `Wi-Fi`, CLU-01's link class),
never a rating: a laptop can have a good Wi-Fi link and a bad link to its trainer. A
`lost` peripheral carries no score, and the election weight is never shown at all.

**The dot on a 13/400 name.** `cmp / list-tile` measured **1.65 px** low on the same rule (dot
centre 21 vs cap centre 19.35 for its 13/400 name). The 2026-12-12 component pass corrected the
master to `y = 16.35` (dot centre 19.35). The page has **18 instance roots**, not the 84 the earlier
note cited: every descendant of an instance also reports the instance's component, so 84 was a shape
count. Two `DSN-01 · Pair — nearby and role` tiles carried a local dot-`y` override and were moved
explicitly; the other 16 followed the master. The master's export changed only inside the dot's own
7 × 8 px box.

## Header geometry — three shells, one rule

The file has three headers and they now share one rule: a **44 × 44 control
zone at the shell's left content edge**, a **24 × 24 glyph at `10, 10`** inside
it, and the **title at zone start + 44 + 16**. Only the left content edge and
the right slot differ, because those follow the shell.

| | `cmp / screen-header` (laptop) | `cmp / screen-header-phone` | `cmp / ride-topbar` |
| --- | --- | --- | --- |
| size | 1440 × 64 | 358 × 48 | 1440 × 64 |
| left content edge | 264 (240 rail inside the frame) | 0 | 24 |
| control zone | `back` 44 × 44 at `264, 10` | `back` 44 × 44 at `0, 0` | `exit` 44 × 44 at `24, 10` |
| glyph | 9 × 18 chevron at `17.5, 13` | `‹` 24 × 24 at `10, 10`, 18/600 | `×` 24 × 24 at `10, 10`, 18/600 |
| title x | 324 | 60 | 84 |
| title box | 700 × 32 at `324, 6`, 24/600 | 246 × 30 at `60, 9`, 24/600 | 958 × 32 at `84, 15`, 24/600 |
| subtitle | 700 × 20 at `324, 38`, 13/400 | 246 × 16 at `60, 30`, 13/400 | — (ride has no subtitle) |
| right slot | `menu-slot` 40 × 40 at `1376, 12` | `action-slot` 44 × 44 at `314` | `cmp / notice-row` 358 × 44 at `1058, 10` |
| hides the control? | yes, six screens; title then starts at 264 | no | no |

Three things the table does not show:

- **The title starts one 16 px gap after the control zone** — `264 + 44 + 16 = 324`
  on the laptop, `0 + 44 + 16 = 60` on the phone, `24 + 44 + 16 = 84` on the ride
  header. A title may be any length; the chevron never shares a box with a letter.
  The old laptop geometry started the title at 312 (8 px clear) and eight instances
  had been dragged to 264, i.e. exactly onto the chevron — that is the collision the
  operator reported on `DSN-04 · Detail — laptop`. Never move `title`/`subtitle`
  left to "line up with the content column": the column offset is `264`, the text
  offset is `264 + 44 + 16`.
- **A screen that hides its control reclaims the zone** — the title moves to the
  edge, `264` on the laptop, not `324`: the reserved zone only exists when the
  control does. Six screens do this (`L06 Setup`, `L01 Workouts`, `L07 Settings`,
  `L08 Devices`, `L04 Summary`, `L12 History`) via a `visible = false` override on
  `back`. A ride header never hides `exit`.
- Twelve screens carry an instance of the laptop header; a change here reaches all
  of them, so re-read the twelve headers after any edit.

**Recorded deviation — `cmp / screen-header-phone` with a subtitle (2026-12-28, issue 495).**
The drawn master's `subtitle` layer sits at `60, 30` (246 × 16) directly on top of the `title`
box (`60, 9`, 246 × 30), and the master board is 358 × 48 — it has no two-line variant. The
shipped code header (style-guide §20, `ScreenHeaderPhone.css` after issue 495) puts title and
subtitle in one `titles` column: title 24/600/30, `space.1` (4), subtitle 13/400/18, so the
title block is 52 high (one line) or 70 (two lines) and the header row grows past its 48 px
minimum (56 with the workout-density back control, 72 with the screen's 16 px top inset; 86 for
a two-line block with a trailing action). When Penpot is back the master needs a real two-line
subtitle variant; until then the style guide binds. Measurements and the design target are on
issue 495 (`#issuecomment-8132120817`); the wrap-not-truncate rule supersedes the 2026-12-15
"shorten the copy once" constraint for the phone header (the shortened
`screens.cluster.subtitle` copy stays as written). Full record:
`fixes-2026-12-28-phone-header-subtitle.md`.

## `cmp / ride-topbar` — 1440 × 64

The ride header spans the whole frame: there is no 240 rail under it, so its
left content edge is `24`, not `264`. It carries an **exit**, not a back, and
its right side holds **session state** (`Reconnected · target re-applied`,
`Power stale · 18 s`, `Heart rate stale · 18 s`) — not navigation.

Why it needs three zones and the screen header needs two:

- **The ride header's right side is informational, not a control.** The screen
  header reserves `menu-slot` / `action-slot` (40–44 px, tappable). The ride
  header shows the session's standing state, so the slot fixes its **right edge**
  (1416) and its **box** (358 × 44, `y = 10`) and lets only the two text lines
  run: the label at 12/600 and the cause at 11/400, exactly as on the phone. The
  three DSN-02 frames used to carry hand-coloured 24-high chips (230, 200 and
  180 wide) with a dot and one line; they now instance the notice master.
- **No interval or target zone.** `INTERVAL LEFT 8:30` and `TARGET · Z3` already
  sit in the content column below; a second copy in the header would be the
  duplication the operator removes on sight. What the header adds is state that
  is true of the *session*, not of the interval.
- **Short vs long title.** Both start at 84: `Free ride` inks 91 px wide,
  `Sweet Spot 3 × 10` inks 181. Same left edge, different right end. Nothing is
  centred — a centred title moves with its length, which is exactly what makes
  two frames disagree. The 958 px zone holds the longest planned name with
  room to spare and keeps the 358 px state slot clear.

Measured 2026-12-09, before the fix: all eight instances carried `exit` at
`40 × 40`, `24, 12`, a 16/600 glyph in a 40 × 40 box, and `name` at `80, 6`
in a 700 box — 16 px after the 40 box, i.e. only 32 px of ink-to-ink air, and
the control read as a speck because a 16 px `×` inks 8 px wide. After the
master edit the eight instances read `44 × 44` at `24, 10`, glyph `24 × 24` at
`10, 10` (ink 9 px, on centre), title at `84`. **No instance held a title-x
override**: every copy followed the master, so no per-instance correction was
needed.

### The header centre line

The ride header has **one optical line**, and it is the glyph's ink, not a box
centre. Measured on a 4× export of the master:

| Element | Box | Ink |
| --- | --- | --- |
| `exit-glyph` | 24 × 24 at `10, 10` inside `exit` → page y 20–44 | `×` inks y 26–33, **centre 29.5** |
| title `name` | 958 × 32 at `84, 15` | caps ink y 22–37, **cap centre 29.5** |
| title before the fix | at `84, 6` | caps y 13–29, **cap centre 21.0** — 8.5 px above the glyph |

So the title was the wrong element: the `exit` zone (44 × 44 at `24, 10`) and
its 24 × 24 glyph are fixed by the header rule, while the title carried the
screen header's `y = 6` with no subtitle under it. `y = 15` puts the 24/600 cap
centre at 29.5, **level with the glyph's 29.5 — 0.0 px** on the rendered export,
and both sit on the band's optical centre (caps 22–37 in a 64 band). Nothing
else moved; `y = 14.5` would put the caps 0.5 px high for no gain.

**Why `y = 6` is right on `cmp / screen-header` and wrong here.** That header is
a two-line block: title 32 high at `6` plus subtitle 20 high at `38` fills
`6–58`, i.e. the *block* is centred in the 64 band, and its chevron is drawn as
a 9 × 18 path at `17.5, 13` so its ink (13–31, centre 22) meets the title line
(centre 21). Copying `y = 6` into a header without a subtitle leaves the line
11 px above the band centre — which is exactly what the crop showed, with the
`×` reading low against it.

All eight `cmp / ride-topbar` instances were re-read after the master edit
(`L03 Ride`, `L05 Free ride`, `L09 Notice rail`, `DSN-02 · Stale — laptop
ride`, `DSN-02 · Stale — laptop free ride`, `DSN-02 · Reconnected — laptop
ride`, `DSN-03 · Rail — laptop ride`, `DSN-03 · Rail — three notices`): every
one reports `name.parentY = 15`. **No per-instance y override exists**, so none
needed correcting.

## Rule for a new header

1. Take the shell's left content edge: `0` on phone, `24` on a full-bleed
   laptop band, `264` on a band that starts behind the 240 rail.
2. Place one **44 × 44** control zone at `(edge, (height − 44) / 2)`.
3. Put a **24 × 24** glyph at `10, 10` inside it, `align` and `verticalAlign`
   both `center`; never let the glyph own the hit box.
4. Start the title at `edge + 44 + 16`; if the shell also has a subtitle, give
   it the same x and stack it under the title. **One line → `y = 15`** (32-high
   box, cap centre 29.5); **two lines → `y = 6`** with the subtitle at `y = 38`
   (the 6–58 block is what is centred, not the title line).
5. Reserve the right slot by its **right edge** at `width − 24` and its
   vertical centre, then size the title box to stop 16 px short of it.
6. A header that hides its control may reclaim the zone — the title moves to
   the edge (the six laptop screens do this). A ride header never hides `exit`.

## Notices — `cmp / notice-row` (property `Tone`)

A hint is a row, and the row has a tone. The master is **358 × 44** and carries
one dot, one label and one cause; the tone is a **variant property**, not a
colour somebody picked.

| Part | Box | Style |
| --- | --- | --- |
| `state-hit` | `0, 0`, **44 × 44** | empty board; the announcement's tap/ack zone, so the dot never owns the hit box |
| `state-dot` | `8, 18`, **8 × 8** | the tone colour; its centre `(12, 22)` is the row's vertical centre |
| `label` | `24, 5`, **334 × 16** | 12/600 `color.text.primary` |
| `cause` | `24, 25`, **334 × 14** | 11/400 `color.text.secondary` |

Label and cause start at 24, i.e. inside the 44 hit zone's right half — the dot
is a marker, not a bullet with its own column.

### The four tones

| Tone | Token (library colour) | Value | The condition it means |
| --- | --- | --- | --- |
| `warning` | `status.warning` | `#F5A524` | stale samples, a condition on the rail that is still open |
| `success` | `status.success` | `#3DD68C` | reconnected, gap kept |
| `info` | `status.info` | `#A7B1C0` | locked, benign, nothing needs doing |
| `danger` | `status.danger` | `#FF6B6B` | fault, failure, a gap in the record |

`status.info` was added on 2026-12-09 with the tone pass: the palette carried
`status.warning` / `status.success` / `status.danger` but no grey-blue, which is
exactly why an "info" notice was hand-drawn as a grey dot in one frame and left
amber in another. The theme token `color.status.info` (`#57B6E8`) is the
informational *accent*; it is not a notice tone and nothing in the file used it.

Tone is **dot colour only**. Label stays 12/600 and cause stays 11/400 in every
tone, so two notices of different severity read as one anatomy. An older note in
`design-decisions.md` says the variants also differ in icon and label weight —
the decided system is dot-only, and the type pair is what makes the four
indistinguishable from drift.

### How the variants work

One component, one property: `cmp / notice-row` is a **variant container** whose
`Tone` property holds `warning` / `success` / `info` / `danger`, each a main
instance inside the container with its own dot fill. An instance picks its tone
by `switchVariant(0, '<tone>')`, or by instantiating the variant whose
`variantProps.Tone` matches. Four separate masters (`cmp / notice-row-warning`,
…) were the alternative and were rejected: a tone is a value of one control, and
four master names put the tone into the library index where every new screen has
to look it up and every rename breaks a screen.

**A fifth tone later is one appended variant**, not a redraw: add a main
instance to the container, set `Tone` to the new value, colour its dot. Every
screen keeps its instance and can switch to it; no frame is touched and no new
master name appears in this document.

### Where the row sits

| Site | Box | Note |
| --- | --- | --- |
| laptop ride header, state slot | 358 × 44 at `1058, 10` | right edge `1416`, centred in the 64 band |
| phone gauge, standing row | 358 × 44 at `0, 182` | inside the 358 gauge, ends at `226`, 54 px left below |
| laptop rail, queued item | 288 × 44 at `16, 304` / `372` | rail inner width `288`; pitch `68` keeps the 24 px gap |
| lock screen | 358 × 44 at `16, 232` | above the "while the screen was off" card |

The rail is the only narrower site. The master is one width family: a 288-wide
instance is produced by `resize(288, 44)` **and then** resizing `label`/`cause`
to `264 × 16` / `264 × 14` at `24` — an instance resize does not move its
children, so a row resized without that step keeps a 334 px text box and
overhangs the rail by 70 px. The rail row carries **no queue ordinal**: `2nd` /
`3rd` restated the list order the column already encodes ("oldest first"), which
is the same defect as a chart caption that restates its own drawing.

Measured 2026-12-09, before the pass: the three laptop ride frames carried a
hand-drawn `topbar-state` pill (`230 × 24` r999, `180 × 24` r999 and `200 × 24`
r12) with a 6 px dot and one 12/600 line, its dot colour typed in per frame;
`DSN-02 · Stale — phone free ride` and `· Gap token — phone stats` carried a
hand-drawn `state-line` (`300 × 42` at `29, 182` and `260 × 42` at `65, 182`,
6 px dot, 13/600 title, 11/400 sub); `· Locked — ride continues` carried a
`recording-pill` (`140 × 24` r12) that drew the locked condition in success
green, dot **and** text; the two phone workout frames already instanced the
master but sat at `y 196`, 14 px below the family's `182`; both DSN-03 rail
frames hand-built `notice-queued` (`288 × 56` r6) with an 8 px dot and a
`2nd` / `3rd` badge. After the pass: **12 instances across 11 frames, zero
hand-drawn notice pills**, and the only dots inside rounded boards left on the
page are not notices (`01 Home`'s `session-footer`, `L12 History`'s sync row,
the two `DSN-01 · Add device` tiles).

### Rule for a new notice

1. **Instance the master and pick a tone.** No local pill, no hand-coloured dot.
   A notice drawn as a rounded rect with a dot of a chosen colour is the defect
   this section exists to prevent — six `DSN-02` frames and both `DSN-03` rail
   frames carried exactly that on 2026-12-09.
2. **Every notice still has a lifetime.** Warning, success, info and danger all
   drain over the same 8 s with no tap, and the log records `cleared
   automatically`; a condition that outlasts it is the row in the standing
   surface, not a notice that refuses to go (see `design-decisions.md`).
3. **The tone follows the condition, not the frame's mood** — stale → warning,
   reconnected → success, locked → info, fault → danger.
4. A header icon that only counts open notices (`notice-hit`, `notice-icon`,
   `count-badge`) is an **affordance, not a notice**, and keeps its own tone
   logic: the triangle takes the worst open tone, the badge count stays neutral.

## Zone legend — `cmp / zone-legend-item`

- The master is **140 × 20**: `swatch` 8 × 8 at `0, 6` (its centre is the row's
  vertical centre at 10), `label` 124 × 20 at `16, 0`, 11/400, `verticalAlign:
  center`.
- A chart key is built from instances of it, **not** from hand-placed dots and
  labels. Hand-built keys put the label in a 14-high box with `verticalAlign:
  top`, which drags the text ~3 px above the swatch centre and reads as "the
  zones are not on one level".
- Row rule: every item sits on the **same `y`**, pitch **140 + 8 = 148**, and the
  swatch centres and label baselines are identical across items. A four-item key
  is 4 × 140 + 3 × 8 = 584 wide.
- Labels use the canonical zone names from the zone table: `Z1 Active recovery`,
  `Z2 Endurance`, `Z3 Tempo`, `Z4 Threshold`, `Z5 VO2max`, `Z6 Anaerobic`,
  `Z7 Neuromuscular` (the master's default `Z1 Recovery` is a placeholder).

`DSN-04 · Detail — laptop` is the reference: four items at `y = 424`,
`x = 24 / 172 / 320 / 468`.

## Chart annotation

The chart draws its own segment bounds as vertical rules, so a caption that says
`segment bounds drawn` is annotation noise. The operator removed it outright
("ich sehe das ja"). Rule: **no text describes what the chart already draws.**
A legend explains an encoding; a note that restates the drawing is deleted, not
shortened or wrapped.

- **No value inside a bar.** `198 W · Z3` / `198 W` sat inside the work blocks
  while the watt axis (0–250), the `FTP 225 W` dashes and the panel caption
  already answered the question — and the third one ended at `x 758.5`, past the
  736-wide panel. Seven callouts were deleted across the five `DSN-04` charts,
  not shortened. A bar keeps its height and its zone colour; it never carries
  its own number.
- **The x axis marks every block boundary, not a round-number grid.** A `3 × 10`
  profile with 4-minute recoveries starts at `0 / 10 / 20 / 24 / 34 / 38 / 48 /
  52 / 60`, not at the `0/10/20/30/…` its caption suggests; derive the ticks
  from the block table, never from the title. Ticks sit on a 1 px `axis-x` rule
  at the 0 W baseline: repeat (work-block) starts 1.5 × 8 px at
  `color.text.secondary` 100 %, other block boundaries 1 × 6 px at 70 %, plain
  minute marks 1 × 4 px at 45 %. Labels are 11/400 `color.text.secondary`,
  centred under their tick, with `MIN` once at the right end. A label yields
  below 24 px pitch — on a 358 px phone chart the 4-minute recoveries are
  15–21 px apart, so only the repeat starts keep labels there while every
  boundary keeps its tick.
- **The axis title follows its own rule — see `## Axis title` below.**
- **A repeat bracket closes on the work blocks it claims.** Its ends are the
  first work block's left edge and the last work block's right edge, never the
  plot's: the laptop bracket ran `149 → 678` while the last work block ended at
  `584.5`, claiming 8 minutes of cool-down as a repeat.

## Axis title — `axis-power-unit`

One spelling on every power axis: **`Power (W)`**, layer `axis-power-unit`,
11/400 `color.text.secondary`. `POWER` is gone — an axis names its unit, and a
cap-only lane word is not a title. Twelve charts carry it: the five `DSN-04`
profile charts, both `DSN-02` laptop ride frames, `L03 Ride`, `L09 Notice
rail`, both `DSN-03 · Rail` frames and `L11 Summary details`. `L12 History`
holds a table, not a chart, so it has no axis title to align. `05 Summary` keeps
`POWER` / `HEART RATE`: those name two sparkline lanes rather than one axis, and
its 36 px gutter has no room for `Power (W)`.

The placement is derived from the axis, never copied as a coordinate:

- **The label sits in the tick column, its box bottom 8 px above the top tick's
  box top** — 6 px on the 390 panel, whose header band is 24 px. Both boxes are
  14 px tall, so an 11 → 12 px label spends ~1.5 px of the gap (1.5 px on each
  side when the tick is centred on its grid line, downward only when it is
  top-aligned) and a four-digit top label grows sideways, not up; 6 px still
  leaves 4 px of air before the two can touch.
- **Its left edge is the plot's left edge** — 34 px inside `profile-panel`,
  64 px inside the card, whose tick column ends at 56. Right-aligning it to the
  number column fails everywhere: the label is 47 px wide, the panel gutter is
  30 px (17 px would hang outside the panel, 1 px outside the 390 frame
  itself), and the narrow card gutter is 48 px on the `DSN-03` frames (1 px to
  the border, under the 8 px padding a card asks for).
- **The 390 panel falls back to its 16 px text column when the bracket owns
  that row.** The bracket's left end is the first work block; a block starting
  before 4 min puts it at x 71–86, inside a 47 px label anchored at 34, and the
  rule would cut through `(W)`. There the label is flush with the panel's text
  column (16 px) and the caption row moves to a 10 px top padding — 6 px to the
  caption, 6 px to the tick, 8 px to the bracket. Never shorten the label or
  push it into the plot to dodge the bracket.
- **A bordered card has no header row to spare.** Its top band is 24 px and the
  top tick label already hangs 7 px above the plot's top line, so no 14 px box
  fits above it — `POWER` sat 2 px under the border and 1 px over `400`. Move
  the card's content down 11 px instead, then set the label 8 px inside the
  card's top edge and 6 px above the top tick; both units (`Power (W)` and
  `bpm`) share that 8 px line. Grow the card by the same 11 px where its bottom
  padding would fall under 8 px — the 680-wide `DSN-03` cards, which end in a
  legend row, go 484 → 495.

| Shell | Label left | Label top | Gap to `400`/`250` | Plot top |
| --- | --- | --- | --- | --- |
| panel 1440 (`profile-panel`, 736 × 460) | 34 | 45 | 8 | 74 |
| panel 390 (`profile`, 358 × 240) | 16 | 32 | 6 | 59 |
| card (`graph` / `chart`, 984 × 484) | 64 | 8 | 6 | 35 |

Measured 2026-12-09 in `profile-panel` / `profile` / `graph` local coordinates;
the card row is identical in `L03`, `L09`, `L11`, `DSN-02` and `DSN-03`.

## Dot beside a label — vertical centre

A dot that marks a **named device** is centred on the label's **cap-height
centre**, not on the label's box centre and never on the row's box centre.

Text with `verticalAlign: center` sits low in its box: for 13–16 px labels the
cap centre is **2 px above the box centre**, and at 24/600 it is 1.5 px above.
The dot was drawn to the row centre on every one of these rows, which put it
3–10 px below the name — the defect the crop shows as "the dot is aligned to the
divider".

| Site | Dot box | Label box | Measured dot centre vs cap centre, after |
| --- | --- | --- | --- |
| `cmp / cluster-row-wide` (1152 × 56) | 8 × 8 at `4, 12` | 16/600 at `24, 8`, 300 × 20 | dots ink at 16.0, caps 16.0 — **−0.5** |
| `cmp / cap-row-wide` (560 × 56) | 8 × 8 at `0, 22` | 15/600 at `20, 0`, 340 × 56 | **−0.5 to −1.0** |
| `DSN-01 · Devices` table rows (7, hand-built) | 6 × 6 at `600, 14` | 15/600 at `180, 8`, 280 × 20 | **0.0 to +0.5** |
| `DSN-01 · Pair` tiles, 15/600 name | 6 × 6 at `16, 17` | 15/600 at `32, 12`, 220–240 × 18 | **0.0** |
| `DSN-01 · Pair` tiles, 13/400 name | 6 × 6 at `16, 18` | 13/400 at `32, 12`, 220 × 18 | **−0.5** |
| `DSN-01 · Add device` tiles, 15/600 name | 6 × 6 at `16, 16` | 15/600 at `32, 10`, 300 × 20 | **0.0** |
| `DSN-01 · Add device` tiles, 15/400 name | 6 × 6 at `16, 15` | 15/400 at `32, 8`, 300 × 20 | **0.0** |
| `L08 Devices` rail | 6 × 6 at `24, 750/772/794` | 11/400 at `38, 746/768/790`, 178 × 14 | already centred: 753 vs 753 |

Rules:

- **Set the dot's `y` from the label, not from the row.** Working number: dot
  centre = label `parentY` + label height/2 − 2 for 13–16 px labels (−1.5 at
  24/600). Then export the frame once and read the ink; a 1 px correction is
  normal because cap height depends on the face.
- **The cluster and readiness rows are masters, so their fix belongs there.**
  `cluster-row-wide` covers the nine `DSN-10` rows (3 `member-*`, 3 `lease-*`,
  3 `replica-*`); `cap-row-wide` covers the `DSN-09` BUILD, CAPABILITIES and
  LOGS rows. No screen change was needed for either.
- **The `DSN-01` device rows are hand-built** — the pairing tiles, the
  add-device tiles and the seven Devices table rows have no master between them
  and the frame, so each dot was moved in place (7 + 5 + 4). A `cmp /
  device-row` is still missing; see Open gaps.
- **A hidden dot is not an aligned dot.** The BUILD rows on `DSN-09` carry
  `dot.visible = false` (name-only rows) and the row is still a `cap-row-wide`
  instance, so it inherits the master's `22` and renders nothing — correct, and
  it must stay invisible rather than be counted as a passing row.
- **`L08 Devices` is not a dot row.** Its device list draws signal bars where the
  other device lists draw the dot, so the frame has no dot-plus-name rows at all
  and none of the hand-built moves above touch it. Only its three rail dots sit
  at `24, 750/772/794`, and those were already centred — which is why `L08`
  appears once in the table and not in the sixteen.

## `DSN-10 · Cluster — laptop` — the quorum block

The block is three items: the `QUORUM` section label, the `cmp / chip-status`
instance reading `Quorum 2 of 3`, and the `LEASES` label below it. It carries
**no explanatory caption**: the value and its denominator are the statement, and
the formula is not the design's job. The removed layer was `quorum-note`,
976 × 36 at `440, 334`, 12/400:

> `Majority floor(3/2)+1 = 2, held by Main and Mirror. Renewed 0.4 s ago on
> three 500 ms heartbeats; the joining tablet counts only after its snapshot
> lands.`

There is no phone twin — the string existed once, on this frame. The members
and their roles stay in the `MEMBERS` table above; removing the sentence left
the chip as the block's only content and no empty band (the next label starts
at `y = 408`, 44 px under the chip).

## Covered in this pass (2026-12-12)

| Master | Property | Instances | Covered |
| --- | --- | ---: | --- |
| `cmp / notice-badge` | `Tone` × 4 | 10 | every phone notice affordance on the page; no `notice-hit` board left |
| `cmp / device-table-row-wide` | `Density` × 2 | 11 | `L08 Devices` (7 × 56) and `DSN-01 · Add device` (4 × 52) |
| `cmp / notice-card` | `Tone` × 4 | 0 | the expanded-notice definition; **no home yet** — see Open gaps |
| `cmp / chart-frame` | — | 0 | nothing; it is the wrong vehicle (see Open gaps) |

Still hand-built in these families after the pass, each in one frame: `L09`'s
`action-pause`/`action-sim` pair inside the rail band, `DSN-03 · Setpoint`'s
`rail-phase`/`rail-lifecycle`/`rail-tone` lines (the last ends flush on the band's
bottom edge), `DSN-03 · Rail — three notices`'s `rail-count` text, and the five
`DSN-04` charts' entire data layers.

## Open gaps

- **`cmp / spinner` does not exist (issue 499, 2026-12-28).** The busy ring was
  a per-screen copy in `DSN-01 · Pair` (three slots) and `DSN-07 · Sync` (the
  destination line) and would have become a third one in `DSN-10 · Cluster`
  (`NEARBY` scanning line). With Penpot off since 2026-12-20 no master can be
  drawn, and the component-coverage gate admits only contract codeNames under
  `ui/src/components/`. The one ring therefore lives in `ui/src/lib/spinner.ts`
  + `spinner.css` (`.sb-spinner`, `createSpinner(extraClass?)`, 16 px box / 2 px
  ring / 4 × `motion.slow`), with each screen keeping its slot class for
  position and gate — the same non-contract home as `button.ts`, `switch.ts` and
  `prefRow.ts`. When Penpot is back: draw `cmp / spinner`, add the contract
  entry, and move the module under `ui/src/components/Spinner.ts`.
- **`cmp / device-row` does not exist.** A dot plus a 15/600 name (and often a
  11/400 meta line and an action) is hand-built in sixteen places: the seven
  `DSN-01 · Devices` table rows, five pairing tiles (four in `DSN-01 · Pair —
  nearby and role`, one in `— failed`) and the four add-device tiles. Each was
  centred in place for this pass; the next one that drifts has no master to
  hold it.
- **`cmp / notice-card` exists, and what it replaced does not.** The 288 × 236 expanded card
  (`severity-stripe` 3 px, `severity-icon` 16 × 16, title 13/600, phase label, body, split action
  pair, caption) is now one master with a `Tone` property — but it has **0 instances**, because the
  shape it describes is gone: the 236-high card was the old right-hand `notice-rail` column, retired
  by the §9.6 pass, and every laptop rail is now a 984 × 56 band. The card cannot sit in a 56 px
  reserved slot, so it was a *planned* master waiting for a home. **2026-12-13: the popover home is
  withdrawn** — the operator removed the `cmp / notice-card` instance from `DSN-03 · Notice
  expanded — laptop` because the reserved row already states the notice (NTC-02 forbids a laptop
  dialog); that frame now carries the card's copy in its row. The master stays at 0 instances as the
  anatomy record. The phase label, tone flag and action pair are still drawn per frame in `L09` and
  `DSN-03 · Setpoint`, one frame each. Anatomy and the two boxes: `component-inventory.md`.
- **`cmp / notice-badge` exists and is adopted in all ten frames that drew it.** Ten hand copies,
  not six; two of them carried count badges with the tone already disagreeing with their own
  triangle, and one carried a third, hand-drawn "cleared" state. One master, property `Tone`
  (warning | success | info | danger), with `count-badge`, `count-badge-label`, `cleared-token` and
  `cleared-num` as hidden slots. Zero hand-drawn `notice-hit` boards remain on the page.
- `cmp / chart-frame` (464 × 300, `plot` group empty) is **the wrong vehicle for the five `DSN-04`
  charts and stays at 0 instances.** Measured: the charts are 984 × 484, 736 × 460 and 358 × 240,
  with 52 / 68 / 59 / 68 / 59 children — 42–50 rectangles and paths of data per chart, which a
  component copy cannot receive and a 464 × 300 box cannot hold. All five stay as they are. The
  replacement is a `chart-panel` family (one variant per size class, furniture only, data drawn as
  siblings), not this master; do not instantiate `chart-frame` in the meantime.
- **The `L08` and `DSN-01 · Add device` tables are no longer hand-built.** `cmp /
  device-table-row-wide` (1152 wide, grid `0 / 260 / 560 / 884 / 1080`) with `Density` =
  `Regular` (56, signal bars) | `Compact` (52, signal word, heavier priority, own divider) now
  carries all 7 `L08` rows and all 4 `Add device` rows at their original boxes. A second variant was
  used rather than a resize because resizing an instance leaves every 56-high cell box in a 52-high
  row.
- `DSN-04 · Detail — phone` has no zone legend under its profile chart while the
  laptop frame has one. Parity is unbuilt, not a layout defect.
- The `PLAN` panel still carries a `DURATION` stepper (`dec2`/`inc2` in the phone
  frames). Once the repeat count is the only adjustable value, duration is
  derived and that control has to become read-only or go.
- `DSN-04 · Detail — duration capped` demonstrates a duration-driven stretch
  (`3 × 17 MIN ON` under a `× 10 min work block` stepper). Its premise predates
  the derived-duration rule; the frame needs a decision, not a wording fix.
- The 390 panel's header is over-subscribed: caption, repeat bracket and unit
  share 24 px. The unit clears the tick by 6 px and the bracket by 8 px, but it
  sits on the annotation's line and had to move to the text column to escape
  the bracket's rule. Giving it its own row needs ~20 px more panel height,
  which would move `plan-controls`, `estimate`, `footer-note` and `start` down
  in all four phone frames.
- `05 Summary`'s sparkline still says `POWER` / `HEART RATE` — the last cap-only
  titles in the file. See `## Axis title` for why that frame is the exception.

## The active nav marker — bar only

Every hand rail in the file marked the current section with the bar **and** a `#212936` filled row;
`adoption.md` §2 records `bar + #212936` for all nine laptops, and §5's diff table lists
`active item fill #212936 → none` as one of the four normalisations. Adoption cleared the fill, which
left all ten instances bar-only and a hidden `active-bg` slot in the master — and with it the risk that a
later pass would switch the fill on one screen at a time. The operator has now decided once for the set.

**Decision.** The active laptop navigation item is marked by the thin `#5B8CFF` `active-bar` alone.
`active-bg` — the `#212936` row fill, 216 × 40 at 12,120, r8 — is hidden in `cmp / nav-rail` and in all
ten instances, and stays that way. The operator chose **variant A** from `rail-variants.png`; variant B
(bar plus filled row) is rejected, not deferred.

**Why.** The bar already marks the active item; a fill under the same row adds a second, competing mark
and reads as hover or selection rather than current location. Nine of the ten screens never had it after
adoption, so restoring it would be a new state, not a repair. The fill carries no information the bar
does not.

**What `active-bg` is for.** Nothing by default. It is an unused slot kept in the master so the anatomy
stays stable and a future, explicitly decided state has somewhere to live; it is not a per-screen styling
option, and no screen uses it today.

**Rule for new screens.** Never unhide `active-bg`, and never add a row fill behind a nav item, without an
explicit operator decision recorded in this section — not per screen, not per generation of drawing. A
fresh `cmp / nav-rail` instance must show exactly one visible `active-bar` and no fill.

**State, read back 2026-12-09.** Ten instances; every `active-bg` is hidden at 12,120 (216 × 40), child
index 1 — above `nav-edge`, below `nav-item-1…5` at indices 2–6:

| frame | visible `active-bar` | `active-bg` |
|---|---|---|
| `L01 Workouts` | `nav-item-2` Workouts | hidden, 12,120 |
| `L02 Ready to ride` | `nav-item-1` Ride | hidden, 12,120 |
| `L04 Summary` | `nav-item-3` History | hidden, 12,120 |
| `L06 Setup` | `nav-item-1` Ride | hidden, 12,120 |
| `L07 Settings` | `nav-item-5` Settings | hidden, 12,120 |
| `L08 Devices` | `nav-item-4` Devices | hidden, 12,120 |
| `L10 Sync` | `nav-item-5` Settings | hidden, 12,120 |
| `L11 Summary details` | `nav-item-3` History | hidden, 12,120 |
| `L12 History` | `nav-item-3` History | hidden, 12,120 |
| `DSN-01 · Devices — roles and states` | `nav-item-4` Devices | hidden, 12,120 |

No defect: no instance had `active-bg` visible, and none sat anywhere but the hidden default, so no frame
was touched.

**Master (`COMPONENTS`).** The preview is bar-only. `nav-item-3` (History) carries the only visible bar at
12,120, 3 × 40; `active-bg` stays hidden at 12,120, 216 × 40, border radius 8, fill `#212936`, child index
1 (behind `nav-item-1…5`). It was left at the default rather than moved, so every instance keeps its
geometry; an export of the master shows no fill. No canvas edit was required — the master was already in
the decided state.

## Settings rows — `cmp / pref-row-wide` (added 2026-12-12)

**A laptop settings row is a master, not five drawings.** `cmp / pref-row` is 464 wide — a phone
column. On the laptop it was either stretched (the `Cluster` row, 1152 × 56, carrying the phone
master's 13/400 label beside 15/600 neighbours) or hand-built eighteen times across two frames, so one
change meant editing every one. `cmp / pref-row-wide` (1152 × 56) now carries the row; 18 instances
replace the hand-built ones.

**Anatomy is the measured one, not the briefed one.** The brief said 16/600 for the label; every host
row measures 15/600, as does `cmp / cap-row-wide`. The master ships 15/600 so adoption changes no
typography: label 15/600 `#F2F5F9` in a 300 × 56 box, value 13/400 `#A7B1C0` right-aligned in the
remaining 852, chevron 16/400 at 1128, hairline at `0, 55`. `meta` (13/400, `0, 30`, 300 × 14) is the
hidden two-line slot; `chevron` and `divider` are hidden unless the row needs them.

**Rows that used to sit outside this master now have their own.** Seven toggle rows (`L07` × 3,
`L10` × 4) were hand-built around a 44 × 24 `switch` board with no slot in a label/value row; they are
now `cmp / toggle-row` (single master, nested `cmp / switch`). Four `L10` queue rows are
`cmp / queue-row`; the five `L06` permission rows are `cmp / permission-row`. `L12`/`DSN-06` history
rows remain a different composition. The two `pref-row` instances on `DSN-08 · Heart-rate zones —
laptop` stay at 464 because their frame places them at `264` and `952` — a 688 pitch that does not
match the 560/856 grid; resizing them to 560 would put them off the column, which is a layout
decision for that frame, not a master gap.

**Rule for new screens.** A settings row is `cmp / pref-row-wide` at the column width (1152 or 560:
resize the instance, then resize `value` to the column remainder), with text overrides only. Do not
place a `pref-row` (464) in a laptop column, and do not draw a label beside a value again.

## Device table rows — `cmp / device-table-row` (added 2026-12-12)

**The `DSN-01` table row is its own master, not a fourth `device-row` variant.** `cmp / device-row`
(512 × 60) leads with a dot at `x = 16` and ends in one right-aligned 96 × 18 state word — a list row.
The table row is 808 wide on a five-column grid (`0 / 180 / 460 / 600 / 728`), carries the dot *inside*
the `SIGNAL` cell at `600, 14`, and has two-line cells in four columns plus a `PRIORITY` column with its
own sub-line. A variant changes property values, not anatomy; forcing these two into one master would
have meant moving every child per row.

**Nine rows, not seven.** `row-power`, `-cadence`, `-hr`, `-speed`, `-control`, `-trainer2`, `-second`,
`-fallback-trainer`, `-fallback-power` — all nine are instances, each hiding the cells it does not have
(`connection-sub`, `signal-dot`, `priority-sub`) and keeping its own dot tone.

**The second device table is still hand-built.** `L08 Devices` has 7 rows of 1152 × 56 on its own grid
(`0 / 260 / 560 / 884 / 1080`, single-line cells, no sub-lines), and `DSN-01 · Add device — laptop` has
4 rows at 1152 × 52. They are a different column system; a `device-table-row` variant for that grid is
the next gap, not a stretch of this master.

## Mode control — `cmp / segmented` property `Mode` (added 2026-12-12)

**A segmented control that can only show ERG is half a control.** `cmp / segmented` carried `opt-erg`
and `opt-sim` shapes but no state, so every instance rendered ERG — including `07 Free ride`, where SIM
is the correct state. It is now a variant container with one property, `Mode` = `ERG` | `SIM`, built the
way `cmp / notice-row` carries `Tone`: two 176 × 40 masters inside one container, differing only in
which segment holds the `#5B8CFF` fill (and which text is `#0B1020`).

**How a screen switches.** `instance.switchVariant(0, 'SIM')`, or instantiate the variant whose
`variantProps.Mode` matches. `07 Free ride` is `SIM`; `11 Notice dialog` and `DSN-02 · Gap token —
phone stats` are `ERG`. The remaining free-ride frame, `DSN-02 · Stale — phone free ride`, still reads
`ERG` and should be switched (`switchVariant(0, 'SIM')`) when that frame is next touched — it is a free
ride, so SIM is right. `L05 Free ride` carries no mode control at all.

**`mode-switch` is superseded.** 0 instances; kept in the library until the operator decides on
deletion. No new screen may use it — a mode appears once per screen, as `segmented`.

## Toggle, queue and permission rows — added 2026-12-12 (second pass)

**A row family is a master when its parts are always in the same places.** The seven toggle rows
(`L07` × 3, `L10` × 4), four `L10` queue rows and five `L06` permission rows were the last hand-built
row families on the laptop. They are now `cmp / toggle-row` (7 instances), `cmp / queue-row` (4) and
`cmp / permission-row` (5), over `cmp / switch` (variant `State`, 7 nested instances).

**`cmp / toggle-row` is one master, `cmp / switch` is a variant.** The row's only state-bearing child
is the switch, and the switch already has `On`/`Off` as a variant. A `toggle-row` variant would
duplicate the row anatomy to change one nested child. Instead: instantiate the row, set the label,
and call `switchVariant(0, 'On' | 'Off')` on the nested switch copy — verified to work through the
parent copy. The master's `state` word (13/600, right-aligned in a 150 × 56 box ending 18 px before
the switch) is hidden because none of the seven host rows showed one; a screen that wants `On`/`Off`
written out unhides it and types the state **once**, next to the switch that already says it.

**`cmp / permission-row` keeps the hit area on top.** `row-hit` is a transparent 1152 × 64 board and
the **last** child, so it covers the checkbox, the text and the `Open settings` button — that is the
measured behaviour of all five host rows and the reason the master ends with it. The action column is
`704…824`, the status column `840…1036`: the **16 px gap** is structural, not a per-row nudge. A
permission row is granted / denied / not asked through values only: checkbox fill + stroke, `tick`
visibility, `dot` vs `warn` visibility in `status/icon`, `status-label` text, and `action-slot`
visibility.

**What is still hand-built, and why.**

- **DSN-07 phone queue rows.** `cmp / queue-row` encodes the 1152-wide laptop grid (`0 | 1032 |
  1152`). The four DSN-07 phone frames carry 358-wide rows with the same label/meta/chip composition
  (4 chips each, 16 total); they need a 358-wide variant of the master, not a resize — the chip column
  and text widths are different values, and a resize alone would leave the chip at `1032`.
- **The `08 Setup` phone permission rows.** That frame instances `cmp / list-tile` (5 tiles) for its
  permissions, because the phone row has a dot and a right-aligned state word rather than the laptop's
  24 px checkbox, action column and status icon. `cmp / permission-row` is the laptop composition;
  the phone one stays on `list-tile` until it gets a `permission-row-phone`.
- **`L08 Devices` and `DSN-01 · Add device` tables — closed.** 7 + 4 rows at 1152 wide on the
  `0 / 260 / 560 / 884 / 1080` grid are now instances of `cmp / device-table-row-wide`
  (`Density = Regular` at 56, `Density = Compact` at 52), at their original boxes.
- **`L12 History` / `DSN-06` ride rows.** Eight children per row, a different anatomy (no chip, no
  switch, a row-level action).
- **`cmp / notice-badge` — closed** (ten instances, four hidden slots). **`cmp / notice-card` — the
  master exists but has no home**: the 236-high card cannot live in the 56 px rail band. What is
  still hand-built, one frame each: `L09`'s `action-pause`/`action-sim` pair and
  `DSN-03 · Setpoint`'s `rail-phase`/`rail-lifecycle`/`rail-tone` lines.

**Rule for a new phone or laptop row.** Check the family first: toggle → `cmp / toggle-row` + nested
switch; queue (laptop) → `cmp / queue-row` + chip `State`; permission (laptop) → `cmp / permission-row`
with values only; anything 358-wide with a dot and a state word → `cmp / list-tile`. Never draw a
44 × 24 pill with a knob, a label beside a chip, or a checkbox beside a title again.

**The dialog body.** `cmp / dialog` now hosts one nested `segmented-3` in its `body` slot (hidden by
default, shown on the `Export` state). `contents`, `fmt-label` and `fmt-caption` still live on the
sibling `dialog-body` board, because copy content is per-state text and only the control is shared.
The four export states stay one family: three carry the control hidden, one shows it, exports are
pixel-identical.

## Prototype limits — what the file cannot express (2026-12-12)

**Interactions can be attached, but they cannot toggle a state.** `shape.addInteraction('click',
{type:'navigate-to', destination})` works from the plugin and reads back on `shape.interactions`, so
a whole-row tap target is real: the five `L06 Setup` `row-hit` boards (1152 × 64, transparent, last
child of each permission row) now carry click → `navigate-to` `L07 Settings`. What is **not**
expressible is the second half of the permission-row rule, *otherwise toggles*. `Action` is
`navigate-to | open-overlay | toggle-overlay | close-overlay | previous-screen | open-url` — there is
no action that flips a checkbox, a variant or a fill. A toggle would have to live as a variant
instance inside the row, and a copy of `cmp / permission-row` cannot take a child
(`appendChild` → "Cannot change the structure of a component copy"). Until Penpot grows a
state-swap action, a tap on a Granted or Not-asked row opens Settings — which is what that row's own
`Open settings` button says — and the toggle stays a click-through, not a working control.

**A copy cannot grow a child, so a per-row mark lives on the card.** The link score
(`cmp / link-score`, see `component-inventory.md`) is instanced on `10 Pair device` as an absolute
sibling of each `list-tile` copy, not as its child, for the same reason. This is the one standing
overlap the score adds: three 16 × 8 marks on the 358 × 72 cards they annotate. Do not "fix" it by
adding a score slot to `cmp / list-tile` — 109 copies of that master are workout rows, permission
rows and export rows that score nothing.

## Cluster row action — the masters carry no action column (issue 513)

`cmp / cluster-row-phone` (358 × 64) and `cmp / cluster-row-wide` (1152 × 56) carry the scan dot,
the text facts, the state word and the 1 px rule only, and DSN-10 draws the cluster tables read-only
("cluster state is read-only here and has no action of its own"). The Cluster-Sync-MVP plan
(`docs/planning/cluster-mvp-plan.md` 4.1) puts `Pair…` / `Connect` / `Disconnect` on a `NEARBY` row
and `Unpair` on the row, right, of `PAIRED DEVICES`, so the code carries an **action slot** on both
row components — `actionSlot`: a persistent `<div class="sb-cluster-row-phone__action">` /
`<div class="sb-cluster-row-wide__action">` beside the state word, `:empty` collapsed. It is a
code-side addition in the `DialogForm.bodySlot` / `LaptopShell.contentSlot` sense:
`docs/design-system/component-contract.json` and its markdown twin are read from the Penpot file,
so they keep the master's anatomy until the next export pass rebuilds the two row masters with a
trailing action slot (a Penpot pass cannot run while Penpot is off). The geometry the code commits
to meanwhile: the action sits inside the row box (it adds no line and no height of its own), is at
least 44 px tall (NFR-63), sits flush with the row's right edge and right of the state word, and a
row without an action keeps 64 (phone) / 56 (wide) px.

## Cluster table caption row and the DEVICE subline — issues 632/634/638 (2026-12-30)

`cmp / cluster-row-wide` (1152 × 56) still carries the master's six text layers; the one Devices
table of DSN-10 (2026-12-30 section) needs a caption row and a second DEVICE line, both code-side:

- **Track list as a layout custom property.** `--cluster-row-columns` in `ui/src/theme/base.css`
  holds the seven tracks (8 px dot, name, role, owns, controls, fence, trail). `ClusterRowWide.css`
  reads it with `grid-template-columns: var(...)` and the screen's caption row
  (`.sb-screen-cluster__columns`) reads the same property, so caption and cells share one grid
  definition (no second `grid-template-columns` on the screen). `--cluster-lease-columns` does the
  same for the LEASES table. Both are layout properties, not design tokens, so they live next to
  the grid custom properties in base.css.
- **Captioned STATE column on the `controls` slot.** The design (issue 632 §3) moves the state
  word out of the trailing `trail` and into the captioned STATE column: the screen passes the
  CLU-23 word in `controls` (restyled 12/600 `color.text.primary`), the CONNECTION cell is `owns`,
  PAIRED is `fence`, and the trailing track is the action column alone. The contract's sixth text
  layer `state` stays accepted and rendered in the trail (master sample 12/600) so the generated
  contract keeps its prop; the screen collapses it with `""`.
- **`subline` prop.** A new 12/400 `color.text.secondary` second line inside the DEVICE cell
  (`this device`, `id d47e`, `this device · id d47e`), a code-side prop in the `actionSlot` sense
  (not in the Penpot master). The cell's `textContent` stays the name while the subline is empty.
- **Table roles.** The wide wrapper carries `role="table"` + `aria-label`, the caption cells
  `role="columnheader"`, the row host `role="row"` and the text slots `role="cell"`; the screen
  sets the row role on the host (not observed as an attribute, so the `role` prop keeps its role
  word in `data-role`). Compact renders no caption row and no table roles.

## Cluster connection bars — the `connectionSlot` on both row components, issue 633 (2026-12-30)

`cmp / cluster-row-wide` and `cmp / cluster-row-phone` carry text layers only; the three-bar link
indicator of DSN-10 (2026-12-30 connection section) sits in a code-side slot like `actionSlot`:

- **`ClusterRowWide.connectionSlot`** — a persistent `<div class="sb-cluster-row-wide__connection">`
  inside the `owns` (CONNECTION) cell, beside the cell's text span (`owns` prop, `—` on unpaired
  rows). The slot is never cleared by a render, an empty slot collapses (`:empty`), and the cell
  collapses only when both the text and the slot are empty. The cell becomes a flex row
  (`gap: var(--space-2)`, centred).
- **`ClusterRowPhone.connectionSlot`** — a persistent `<div class="sb-cluster-row-phone__connection">`
  ahead of the state word in the trail (order: connection slot, state, action slot); `:empty`
  collapses so an unpaired row keeps the state word on the row edge.
- **The indicator itself** is `ui/src/lib/linkBars.*` (three bars 4 px, gap 2 px, heights 6 / 10 /
  14 px, filled `color.accent.brand` / empty `color.text.disabled`, wrapper `role="img"` with
  `link strength N of 3` / `no link` or `link score N of 3`), shared by both row components, the
  LEASES score column and the ride strip chips.

## ListTile `truncate-title` — code-side prop, issue 732 (2026-12-31)

`cmp / list-tile` (358 × 72) draws the title as wrapping text. Issue 732 asks for advertised device
names in list rows, chips and titles to stay on one line with an ellipsis (`.sb-name-cell`,
`ui/src/lib/nameCell.*`) so the row keeps its master height:

- **`truncate-title` boolean attribute on `ListTile`** — opt-in (default false) so workout and
  permission titles keep wrapping; the Home device line and the Pair scan tiles pass
  `truncateTitle: true`. The title keeps the full name as its text (accessible name unchanged)
  and repeats it in `title` for the pointer; `clearNameCell` removes both when the opt-out flips.

## Device row height — 48 px compact geometry, issue 737 (2026-12-31)

The device rows are drawn at **48 px**, the compact geometry of `cmp / device-row-tile` (358 × 48)
and the style-guide §7 workout-density table row height. `DeviceRow.css` therefore carries
`min-block-size: var(--space-7)` (48), `padding-block: var(--space-1)` and `row-gap: 0` with
`align-content: center`, so the 20 px name box and 18 px meta box sit adjacent (20 + 18 + 2 × 4 +
1 px rule = 47, clamped to 48). Operator judgement 2026-12-31 (issue 737): the 17 px of blank
inside the 60 px `cmp / device-row` row read as too much air between the devices.

- The **60 px `cmp / device-row` master is not drawn by any screen** — the laptop add-device table
  uses `device-table-row`, and the frozen `03` phone frame's 58–61 px pitch predates this pass.
- The wide L02 frame draws a 488 × 321 table with 56 px rows; the screen draws the compact phone
  rows inside the devices card instead, and NFR-63 forbids a width-dependent row height (48 ≤ 56).
- Pair (`__connected-row`) and the compact `devices` route use the same `DeviceRow`, so they move
  to 48 px with the pre-ride check; `padding-inline: var(--space-4)` and `column-gap: var(--space-2)`
  are unchanged (the #736 cluster mark ladder stays aligned).
