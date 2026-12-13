# Prototype links — the clickable flow on `Page 1`

2026-12-13. `Page 1`, 152 root boards. Every link is a click interaction — `navigate-to`, `open-overlay`
or `close-overlay` — on the visible control itself: a button, a row, a tab, a nav item or the sheet's
✕/`Cancel`. Never on the screen board. The 2026-12-13 pass added 21 links and moved no shape: the
ordered `name|x|y|w|h` hash of all 16 675 shapes was `b2c60136-57b5eb80` before and after it.

## Counts

| | interactions |
|---|---:|
| before the 2026-12-12 link pass | **5** — all on `L06 Setup`'s five permission `row-hit`s → `L07 Settings` (untouched) |
| after that pass | **70** |
| after the port pass and the dialog rounds (measured 2026-12-13, start of this pass) | **467** — 428 navigate · 25 open · 14 close |
| after this pass — 21 restored | **488** — 438 navigate-to · 29 open-overlay · 21 close-overlay |
| dangling (no destination, or destination not a root board) | **0** |
| frames carrying at least one link | **120 of 152** |

A `close-overlay` carries no destination by design: it dismisses the dialog it sits in. Only
`navigate-to` and `open-overlay` are checked against the root boards.

## Per frame (measured, not maintained by hand)

`04 Workout (gauge)` 3 · `01 Home` 7 · `02 Choose workout` 7 · `03 Pre-ride check` 4 · `05 Summary` 4 ·
`DSN-11 · Export — phone` 2 · `DSN-11 · Exporting — phone` 1 · `07 Free ride` 1 · `08 Setup` 1 ·
`09 Settings` 5 · `10 Pair device` 2 · `12 Sync` 2 · `L05 Free ride` 1 · `L06 Setup` 11 ·
`L01 Workouts` 10 · `L07 Settings` 9 · `L08 Devices` 6 · `L02 Ready to ride` 8 · `L03 Ride` 2 ·
`L04 Summary` 9 · `DSN-11 · Export — laptop` 7 · `DSN-11 · Export failed — laptop` 7 ·
`DSN-11 · Exported — laptop` 8 · `DSN-11 · Exporting — laptop` 8 · `L10 Sync` 7 ·
`L11 Summary details` 7 · `DSN-06 · Merged ride — laptop` 6 · `L12 History` 11 ·
`DSN-06 · Duplicate ride — laptop` 7 · `13 History` 8 · `DSN-06 · No rides match — phone` 1 ·
`DSN-06 · Rides filtered — phone` 3 · `DSN-01 · Pair — scanning` 2 · `DSN-01 · Pair — nearby and role` 1 ·
`DSN-01 · Devices — roles and states` 9 · `DSN-01 · Device fault — laptop` 9 ·
`DSN-01 · Pair — nothing found` 2 · `DSN-01 · Pair — failed` 2 · `DSN-01 · Add device — laptop` 2 ·
`DSN-02 · Locked — ride continues` 1 · `DSN-03 · Recoverable — phone` 1 · `DSN-04 · Detail — laptop` 1 ·
`DSN-04 · Detail — phone` 1 · `DSN-04 · Detail — repeat 4` 1 · `DSN-04 · Planned — one tap to detail` 1 ·
`DSN-04 · Pre-start — plan agrees` 1 · `DSN-05 · Zones — phone` 1 · `DSN-07 · Conflict — phone` 5 ·
`DSN-07 · Upload failed — retry and repair — phone` 4 · `DSN-07 · Disconnect — queue — phone` 4 ·
`DSN-07 · Credential rejected — phone` 4 · `DSN-07 · Audit log — laptop` 6 ·
`DSN-08 · Heart-rate zones — phone` 2 · `DSN-08 · Permissions — phone` 1 ·
`DSN-08 · Data & privacy — phone` 1 · `DSN-08 · Heart-rate zones — laptop` 6 ·
`DSN-08 · Data & privacy — laptop` 6 · `DSN-09 · Diagnostics — phone` 2 ·
`DSN-09 · No ride logged — phone` 1 · `DSN-09 · Connection log — phone` 2 ·
`DSN-09 · Diagnostics — laptop` 7 · `DSN-09 · Connection log — laptop` 7 · `DSN-10 · Cluster — laptop` 6 ·
`DSN-10 · Cluster — pairing request — laptop` 6 · `DSN-10 · Cluster — peripheral lost — laptop` 6 ·
`DSN-10 · Cluster — controller change — laptop` 6 · `DSN-10 · Cluster — link step — laptop` 6 ·
`DSN-10 · Cluster — read-only — laptop` 6 · `DSN-10 · Parity — laptop` 6 ·
`DSN-10 · Cluster — take over — laptop` 6 · `DSN-10 · Take over — confirm — laptop` 6 ·
`DSN-10 · Cluster — failover — laptop` 6 · `DSN-10 · Cluster — no quorum — laptop` 6 ·
`DSN-10 · Cluster — restored — laptop` 6 · `DSN-10 · Cluster — phone` 1 ·
`DSN-10 · Cluster — pairing request — phone` 1 · `DSN-10 · Cluster — peripheral lost — phone` 1 ·
`DSN-10 · Cluster — controller change — phone` 1 · `DSN-10 · Cluster — link step — phone` 1 ·
`DSN-08 · Retention — laptop` 7 · `DSN-08 · Delete old rides — laptop` 8 ·
`DSN-08 · Backup & restore — laptop` 7 · `DSN-08 · Retention — phone` 2 ·
`DSN-08 · Delete old rides — phone` 3 · `DSN-08 · Backup & restore — phone` 1 ·
`DSN-12 · Library error — phone` 1 · `DSN-13 · Pair a device — phone` 1 ·
`DSN-13 · Enter the code — phone` 1 · `DSN-13 · Trusted devices — laptop` 7 ·
`DSN-13 · Incompatible peer — phone` 2 · `DSN-10 · Cluster — reconverged — laptop` 6 ·
`DSN-11 · File — laptop` 5 · `DSN-10 · Cluster — proposal — laptop` 6 ·
`DSN-10 · Cluster — claim conflict — laptop` 6 · `DSN-07 · Field mapping — Strava — phone` 1 ·
`DSN-10 · Cluster — share blocked — laptop` 6 · `DSN-14 · Paused — phone` 2 ·
`DSN-14 · Resuming — phone` 1 · `DSN-14 · Paused — laptop` 2 · `DSN-14 · Resuming — laptop` 1 ·
`DSN-14 · Paused — phone free ride` 2 · `DSN-14 · Resuming — phone free ride` 1 ·
`dialog / Detach — phone` 2 · `dialog / Replace key — phone` 2 · `dialog / Repair — phone` 2 ·
`dialog / Keep local — phone` 2 · `dialog / Keep remote — phone` 2 · `dialog / Disconnect sync — phone` 2 ·
`dialog / Turn sync off — phone` 2 · `dialog / Restore — laptop` 2 · `dialog / Merge ride — laptop` 2 ·
`dialog / Forget device — laptop` 2 · `sheet / Export — phone` 4 · `sheet / Export — laptop` 8 ·
`sheet / Add device — laptop` 9 · `sheet / Pair as control — laptop` 4 · `sheet / Change role — laptop` 9 ·
`sheet / Pair as control — phone` 3 · `08 Setup · Continue — phone` 1 · `L06 Setup · Continue — laptop` 6.

## Table — the links written in the passes

Shape paths are `parent>child` inside the frame; a bare name is a direct child. This table records the
rows a pass wrote deliberately, not all 488 links: the rest are a control's own back / rail / tab /
bottom-bar link, repeated per frame and listed by count above.

| frame | target shape | action | destination |
| --- | --- | --- | --- |
| `01 Home` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `01 Home` | `button-primary / Start workout` | click → navigate-to | `02 Choose workout` |
| `01 Home` | `button-secondary / Free ride` | click → navigate-to | `07 Free ride` |
| `01 Home` | `tab-bar>tab-workouts` | click → navigate-to | `02 Choose workout` |
| `01 Home` | `tab-bar>tab-history` | click → navigate-to | `13 History` |
| `02 Choose workout` | `cmp / screen-header-phone>back` | click → navigate-to | `01 Home` |
| `02 Choose workout` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `02 Choose workout` | `row-own-sweet-spot-3x10` | click → navigate-to | `03 Pre-ride check` |
| `03 Pre-ride check` | `cmp / screen-header-phone>back` | click → navigate-to | `02 Choose workout` |
| `03 Pre-ride check` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `03 Pre-ride check` | `bottom-bar>slot-secondary` | click → navigate-to | `02 Choose workout` |
| `03 Pre-ride check` | `bottom-bar>slot-primary` | click → navigate-to | `04 Workout (gauge)` |
| `04 Workout (gauge)` | `bottom-bar>slot-primary` (`Pause`) | click → navigate-to | `DSN-14 · Paused — phone` |
| `04 Workout (gauge)` | `gauge>cmp / notice-badge` | click → navigate-to | `11 Notice dialog` |
| `07 Free ride` | `bar-surface>cmp / button-primary` (`Pause`) | click → navigate-to | `DSN-14 · Paused — phone free ride` |
| `DSN-14 · Paused — phone` | `cmp / dialog>actions>row-split>btn-1` | click → navigate-to | `05 Summary` |
| `DSN-14 · Paused — phone` | `cmp / dialog>actions>row-split>btn-2` | click → navigate-to | `DSN-14 · Resuming — phone` |
| `DSN-14 · Resuming — phone` | `cmp / dialog` | after-delay 5 000 ms → navigate-to | `04 Workout (gauge)` |
| `DSN-14 · Paused — phone free ride` | `cmp / dialog>actions>row-split>btn-1` | click → navigate-to | `05 Summary` |
| `DSN-14 · Paused — phone free ride` | `cmp / dialog>actions>row-split>btn-2` | click → navigate-to | `DSN-14 · Resuming — phone free ride` |
| `DSN-14 · Resuming — phone free ride` | `cmp / dialog` | after-delay 5 000 ms → navigate-to | `07 Free ride` |
| `05 Summary` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `05 Summary` | `menu-popover>item-export` | click → navigate-to | `DSN-11 · Export — phone` |
| `05 Summary` | `bottom-bar>slot-primary` | click → navigate-to | `13 History` |
| `05 Summary` | `bottom-bar>slot-secondary` | click → navigate-to | `01 Home` |
| `09 Settings` | `cmp / screen-header-phone>back` | click → navigate-to | `01 Home` |
| `09 Settings` | `hr-zones-row` | click → navigate-to | `DSN-08 · Heart-rate zones — phone` |
| `09 Settings` | `paired-devices-row` | click → navigate-to | `10 Pair device` |
| `09 Settings` | `intervals-row` | click → navigate-to | `12 Sync` |
| `09 Settings` | `privacy-data-row` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `13 History` | `cmp / screen-header-phone>action-slot` | click → navigate-to | `09 Settings` |
| `13 History` | `tab-bar>tab-home` | click → navigate-to | `01 Home` |
| `13 History` | `tab-bar>tab-workouts` | click → navigate-to | `02 Choose workout` |
| `13 History` | `row-ride-1` | click → navigate-to | `DSN-06 · Ride actions — phone` |
| `DSN-11 · Export — phone` | `sheet>close` | click → navigate-to | `05 Summary` |
| `DSN-11 · Export — phone` | `sheet>cancel` | click → navigate-to | `05 Summary` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-1` | click → navigate-to | `L03 Ride` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-3` | click → navigate-to | `L12 History` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-4` | click → navigate-to | `L08 Devices` |
| `L01 Workouts` | `cmp / nav-rail>nav-item-5` | click → navigate-to | `L07 Settings` |
| `L01 Workouts` | `row-own-sweet-spot-3x10` | click → navigate-to | `L02 Ready to ride` |
| `L02 Ready to ride` | `cmp / screen-header>back` | click → navigate-to | `L01 Workouts` |
| `L02 Ready to ride` | `action-back` | click → navigate-to | `L01 Workouts` |
| `L02 Ready to ride` | `action-go` | click → navigate-to | `L03 Ride` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-1` | click → navigate-to | `L03 Ride` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-2` | click → navigate-to | `L01 Workouts` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-3` | click → navigate-to | `L12 History` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-4` | click → navigate-to | `L08 Devices` |
| `L02 Ready to ride` | `cmp / nav-rail>nav-item-5` | click → navigate-to | `L07 Settings` |
| `L03 Ride` | `cmp / ride-topbar>exit` | click → navigate-to | `L02 Ready to ride` |
| `L03 Ride` | `bottom-bar>pause` | click → navigate-to | `DSN-14 · Paused — laptop` |
| `DSN-14 · Paused — laptop` | `cmp / dialog>actions>row-split>btn-1` | click → navigate-to | `L04 Summary` |
| `DSN-14 · Paused — laptop` | `cmp / dialog>actions>row-split>btn-2` | click → navigate-to | `DSN-14 · Resuming — laptop` |
| `DSN-14 · Resuming — laptop` | `cmp / dialog` | after-delay 5 000 ms → navigate-to | `L03 Ride` |
| `L04 Summary` | `action-details` | click → navigate-to | `L11 Summary details` |
| `L04 Summary` | `action-done` | click → navigate-to | `L12 History` |
| `L04 Summary` | `action-quit` | click → navigate-to | `L01 Workouts` |
| `L04 Summary` | `cmp / button-secondary` | click → navigate-to | `DSN-09 · Connection log — laptop` |
| `L04 Summary` | `cmp / nav-rail>nav-item-1` | click → navigate-to | `L03 Ride` |
| `L04 Summary` | `cmp / nav-rail>nav-item-2` | click → navigate-to | `L01 Workouts` |
| `L04 Summary` | `cmp / nav-rail>nav-item-3` | click → navigate-to | `L12 History` |
| `L04 Summary` | `cmp / nav-rail>nav-item-4` | click → navigate-to | `L08 Devices` |
| `L04 Summary` | `cmp / nav-rail>nav-item-5` | click → navigate-to | `L07 Settings` |
| `DSN-01 · Devices — roles and states` | `cmp / detail-panel>panel-footer>btn-forget` | click → open-overlay | `dialog / Forget device — laptop` |
| `DSN-01 · Devices — roles and states` | `cmp / detail-panel>panel-footer>btn-change-role` | click → open-overlay | `sheet / Change role — laptop` |
| `DSN-01 · Device fault — laptop` | `cmp / detail-panel>panel-footer>btn-forget` | click → open-overlay | `dialog / Forget device — laptop` |
| `DSN-01 · Device fault — laptop` | `cmp / detail-panel>panel-footer>btn-change-role` | click → open-overlay | `sheet / Change role — laptop` |
| `DSN-03 · Recoverable — phone` | `cmp / notice-dialog>actions>action-secondary` (`Dismiss`) | click → navigate-to | `DSN-03 · Resolved — phone` |
| `DSN-08 · Delete old rides — phone` | `cmp / notice-dialog>actions>action-primary` | click → navigate-to | `DSN-08 · Data & privacy — phone` |
| `DSN-08 · Delete old rides — phone` | `cmp / notice-dialog>actions>action-secondary` | click → navigate-to | `DSN-08 · Retention — phone` |
| `dialog / Detach — phone` | `card>actions>action-primary` | click → navigate-to | `DSN-07 · Disconnect — queue — phone` |
| `dialog / Detach — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Replace key — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Replace key — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Repair — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Repair — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Keep local — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Keep local — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Keep remote — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Keep remote — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Disconnect sync — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Disconnect sync — phone` | `card>actions>action-secondary` | click → close-overlay | — |
| `dialog / Turn sync off — phone` | `card>actions>action-primary` | click → navigate-to | `12 Sync` |
| `dialog / Turn sync off — phone` | `card>actions>action-secondary` | click → close-overlay | — |

## The 489 baseline — not reproducible

The 2026-12-13 reconciliation started from a recorded baseline of **489** = 439 navigate · 29 open ·
21 close. The canvas holds 467 at that point, so the deficit read as 11 nav · 4 open · 7 close. Only
**10 · 4 · 7 = 21** could be named from the record, and those are the ones above; the file now measures
**438 · 29 · 21 = 488**, exactly one navigate-to below the baseline.

The missing one is not on the canvas, and the record explains why it cannot be found:

- The documented rows include **two `End` links whose controls no longer exist** — `07 Free ride`'s
  `bar-surface>cmp / button-secondary` and `L03 Ride`'s `bottom-bar>end`. `bar-surface` holds only
  `bar-rule` and one `cmp / button-primary`; `bottom-bar` holds `top-border`, `pause`, `device-chips`,
  `cmp / segmented`, `next-block`. Both rows were removed from this file.
- Every frame that carries a rail is 5/5 wired except two, and neither is a flow control: see below.
- Every visible `back` / `back-hit` on a wired frame resolves; no tab or bottom-bar slot is unlinked.

So 489 counted at least one link to a control that is not on the page. A baseline built from the old
rows would have wanted **490** (467 + 21 + the two `End` rows); the restorable set is **488**. The 489
sits between the two and matches neither, which is the evidence that it was a count, not a measurement.
The number to trust is the re-read: **488 · 0 dangling**.

## Where the controls are not there

- **`04 Workout (gauge)` has no back and no End.** Its `header` is block name / target only, and the
  bottom bar is `Next` / `Pause` — `slot-secondary` is `Next` and links nowhere, because a block
  boundary is runtime, not a screen. `Pause` opens `DSN-14 · Paused — phone`, and the exit is that
  dialog's `End workout` → `05 Summary`.
- **`07 Free ride` has no `Next` and no `End`.** A free ride has no block to advance to, and its bar
  carries a single `Pause` (`bar-surface>cmp / button-primary`) → `DSN-14 · Paused — phone free ride`,
  the same overlay over `07`'s frozen screen at `12:41` elapsed. The way out of a free ride is that
  dialog's `End workout` → `05 Summary`; **there is no direct End on the bar** (a 2026-12-12 row here
  claimed one → `05 Summary`; the shape does not exist).
- **`L03 Ride` has no `End` either.** Its `bottom-bar` is `pause` / `device-chips` / `cmp / segmented` /
  `next-block`; `End` exists only as `btn-1` of `DSN-14 · Paused — laptop` → `L04 Summary`. The old
  `bottom-bar>end` row was removed for the same reason.
- **`05 Summary` and `13 History` keep `back` hidden — it cannot be deleted.** Both headers are
  `cmp / screen-header-phone` instances, and an instance's children refuse `remove()` (the call
  reports success, the layer stays), so `visible = false` is the recorded state: title at `x 16`,
  subtitle hidden, no interaction on a layer that cannot be tapped. Their exits are the bottom bar
  (`Done` / `Quit`), the tab bar and the gear.
- **`L03 Ride` has no `nav-rail`** — a ride is a mode, so only the topbar ✕ and `Pause` link out of it.
- **The laptop's entry screen is `L01 Workouts`.** Its 5-item rail has no Home; the phone's entry
  is `01 Home`, and nothing on the phone is named `L01 Workouts`.
- **Two laptop rails are 0 of 5, and neither is a dead flow control.** `DSN-12 · Library error — laptop`
  paints a `scrim` and a `dialog` over the whole screen: the rail is behind a modal, so it must not
  navigate, and it does not — the correct state, not a gap (the 2026-12-12 audit's "every rail is
  wired" was wrong). `DSN-04 · Detail — laptop` is a static spec board: its rail is a hand-built
  `nav` board, not a `cmp / nav-rail` instance, and the whole board carries one link. Both are
  recorded, neither was wired on 2026-12-13.
- The `DSN-11 · Export — phone` sheet's header carries `✕` (`sheet>close`) **and** `Cancel`
  (`sheet>cancel`) on one 22-high baseline — 336 and 264, both 12/600 — and both close to
  `05 Summary`; its single action stays `Export FIT`. The sheet's `scrim` was left unlinked on
  purpose: the exit is the header pair, not the backdrop.
- **`04 Workout (gauge)` carries `bottom-bar>slot-primary` twice** — two boards with the same name at
  the same box, both wired to `DSN-14 · Paused — phone`. Harmless to the count but it is one control
  drawn twice; recorded, not deleted.

## Method note

`Shape.interactions` is read-only and `shape.addInteraction(interaction)` drops the destination; the
working call in Penpot 2.18.7 is **positional**: `shape.addInteraction('click', {type:'navigate-to',
destination: board, preserveScrollPosition: false})` (arity 3). Reading back `shape.interactions[0].
action.destination.id` is the check that the link is real, not just a trigger. `open-overlay` takes a
destination the same way; `close-overlay` takes **no** destination and must be verified by
`action.type` alone — a destination check on it reads as dangling when nothing is wrong.
