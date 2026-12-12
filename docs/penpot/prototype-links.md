# Prototype links — the clickable flow on `Page 1`

2026-12-12. `Page 1`, 134 root boards. Every link is a `click → navigate-to` interaction on
the visible control itself — a button, a row, a tab, a nav item or the sheet's ✕/`Cancel` — never on
the screen board. The wiring pass moved no shape: the ordered `name|x|y|w|h` hash of all 14 825
shapes was identical across it. The paused and free-ride rounds came after: six frames in band J,
and the export sheet's title box narrowed 300 → 240 to seat `Cancel`.

## Counts

| | interactions |
|---|---:|
| before | **5** — all on `L06 Setup`'s five permission `row-hit`s → `L07 Settings` (untouched) |
| after | **70** — 5 + 59 wired in the link pass + 6 since (07 `Pause`/`End`, the free-ride paused pair's 3, the sheet's `Cancel`) |
| dangling (no destination, or destination not a root board) | **0** |

Per frame after the pass: `01 Home` 5 · `02 Choose workout` 3 · `03 Pre-ride check` 4 ·
`04 Workout (gauge)` 2 · `05 Summary` 4 · `07 Free ride` 2 · `09 Settings` 5 · `13 History` 4 ·
`DSN-11 · Export — phone` 2 · `L01 Workouts` 5 · `L02 Ready to ride` 8 · `L03 Ride` 3 ·
`L04 Summary` 9 · `L06 Setup` 5 · `DSN-14 · Paused — phone` 2 · `DSN-14 · Resuming — phone` 1 ·
`DSN-14 · Paused — phone free ride` 2 · `DSN-14 · Resuming — phone free ride` 1 ·
`DSN-14 · Paused — laptop` 2 · `DSN-14 · Resuming — laptop` 1.

## Table — frame · target shape · action · destination

Shape paths are `parent>child` inside the frame; a bare name is a direct child.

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
| `04 Workout (gauge)` | `bottom-bar>slot-primary` | click → navigate-to | `DSN-14 · Paused — phone` |
| `04 Workout (gauge)` | `gauge>cmp / notice-badge` | click → navigate-to | `11 Notice dialog` |
| `07 Free ride` | `bar-surface>cmp / button-primary` (`Pause`) | click → navigate-to | `DSN-14 · Paused — phone free ride` |
| `07 Free ride` | `bar-surface>cmp / button-secondary` (`End`) | click → navigate-to | `05 Summary` |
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
| `L03 Ride` | `bottom-bar>end` | click → navigate-to | `L04 Summary` |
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

## Where the controls are not there

- **`04 Workout (gauge)` has no back and no End.** Its `header` is block name / target only, and the
  bottom bar is `Next` / `Pause`. No control on the screen ends a ride: `Pause` opens
  `DSN-14 · Paused — phone`, and the exit is that dialog's `End workout` → `05 Summary`. The
  block action is `Next` and links nowhere, because a block boundary is runtime, not a screen.
- **`07 Free ride` has no `Next`.** A free ride has no block to advance to; its bar is `End` /
  `Pause`. `Pause` opens `DSN-14 · Paused — phone free ride` — the same overlay over `07`'s frozen
  screen, `12:41` elapsed — and `End` goes straight to `05 Summary`.
- **`05 Summary` and `13 History` keep `back` hidden — it cannot be deleted.** Both headers are
  `cmp / screen-header-phone` instances, and an instance's children refuse `remove()` (the call
  reports success, the layer stays), so `visible = false` is the recorded state: title at `x 16`,
  subtitle hidden, no interaction on a layer that cannot be tapped. Their exits are the bottom bar
  (`Done` / `Quit`), the tab bar and the gear.
- **`L03 Ride` has no `nav-rail`** — a ride is a mode, so only the topbar ✕ and `End` link out of it.
- **The laptop's entry screen is `L01 Workouts`.** Its 5-item rail has no Home; the phone's entry
  is `01 Home`, and nothing on the phone is named `L01 Workouts`.
- The `DSN-11 · Export — phone` sheet's header carries `✕` (`sheet>close`) **and** `Cancel`
  (`sheet>cancel`) on one 22-high baseline — 336 and 264, both 12/600 — and both close to
  `05 Summary`; its single action stays `Export FIT`. The sheet's `scrim` was left unlinked on
  purpose: the exit is the header pair, not the backdrop.

## Method note

`Shape.interactions` is read-only and `shape.addInteraction(interaction)` drops the destination; the
working call in Penpot 2.18.7 is **positional**: `shape.addInteraction('click', {type:'navigate-to',
destination: board, preserveScrollPosition: false})` (arity 3). Reading back `shape.interactions[0].
action.destination.id` is the check that the link is real, not just a trigger.
