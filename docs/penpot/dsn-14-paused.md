# DSN-14 — the paused ride on both clients

`Page 1`, 2026-12-12. Six frames, one new band. Every number below was read back from the
file; the exports carry no measurement the file does not.

## The state

The operator's corrections of 2026-12-12 are the rule, verbatim in substance:

1. **Pause is hard 20 % of the current target, with no floor** — 203 W becomes 41 W; a 60 W
   target becomes 12 W, warm-up included. The trainer is never released to 0 W.
2. **Resuming restores the full target immediately** — no ramp, no intermediate setpoint. The
   5 s countdown is the athlete's settling time, not a ramp.
3. **`End workout` ends the ride at once** — one tap, no confirmation; it lands on the summary.
4. **The countdown cannot be cancelled** — it runs through; no tap breaks it.

**The countdown is before the clock (LIVE-12, 2026-12-13).** `Continue` restores the target at
once; the 5 s that follow are settling time *outside* the workout. `ELAPSED` therefore holds the
paused figure — `37:30`, `12:41` on the free ride — for the whole 5 000 ms, the ride screen
returns at that same figure and ticks only after it, and no frame may show a clock advancing
during the run. None of the six frames changes: the frozen screen behind the scrim is what the
lead-in actually shows.

The phone has no back control; back is the platform gesture. On the laptop the ride's only
control exits are `Pause` and the topbar `✕`: **there is no `End` in the bar**, because ending a
ride always goes through the paused dialog's `End workout`. The dialog replaces the pause
mechanism, not navigation.

A sweep on 2026-12-12 removed the `End` board from **19 laptop ride frames** — `L03`, `L05`, the
`— 10 min`, stale/reconnected, `DSN-03` rail/setpoint/expanded, `L09`, `DSN-04` SIM, `DSN-01`
source switch, the four `DSN-10` ride states and the two `DSN-14` backdrops. Every one was a
page-level child of `bottom-bar` (`component()` null), so all 19 were **deleted**, not hidden.
The only interaction sourced on one was `L03 Ride>bottom-bar>end` → `L04 Summary`; it went with
the shape, and **no interaction pointed at any `end`**. `L05` and its stale twin moved `Pause`
`216 → 32` into the vacated leading slot, and `L05`'s `Pause` was wired to this dialog. Page
interactions **71, dangling 0**; all 19 frames read **0 `end`/`quit` shapes** after the sweep.

## Frames

| Frame | Box | Children | Shapes | Card | Scrim |
| --- | --- | ---: | ---: | --- | --- |
| `DSN-14 · Paused — phone` | 0, 62 700 · 390 × 844 | 10 | 113 | `cmp / dialog` 16, 62 985 · 358 × 274 | 0, 62 700 · 390 × 844 |
| `DSN-14 · Resuming — phone` | 414, 62 700 · 390 × 844 | 10 | 120 | 430, 62 985 · 358 × 274 | 414, 62 700 · 390 × 844 |
| `DSN-14 · Paused — phone free ride` | 828, 62 700 · 390 × 844 | 9 | 89 | 844, 62 985 · 358 × 274 | 828, 62 700 · 390 × 844 |
| `DSN-14 · Resuming — phone free ride` | 1 242, 62 700 · 390 × 844 | 9 | 96 | 1 258, 62 985 · 358 × 274 | 1 242, 62 700 · 390 × 844 |
| `DSN-14 · Paused — laptop` | 0, 63 624 · 1440 × 900 | 12 | 193 | 517, 63 937 · 406 × 274 | 0, 63 624 · 1440 × 900 |
| `DSN-14 · Resuming — laptop` | 1 488, 63 624 · 1440 × 900 | 12 | 200 | 2 005, 63 937 · 406 × 274 | 1 488, 63 624 · 1440 × 900 |

Both cards are **exactly centred**: 195, 63 122 on the phone (frame centre 195, 63 122) and
720, 64 074 on the laptop (frame centre 720, 64 074); the free-ride pair repeats the phone figure
at its own origin — 1 023, 63 122 and 1 437, 63 122. The scrim is the frame's own box on
every frame, at 60 % black, so nothing of the ride behind it is tappable. The block frames
were cloned from `04 Workout (gauge)` and `L03 Ride`, so the frozen screen behind the scrim
is the real screen, not a redraw; the free-ride pair was cloned from `07 Free ride` for the
same reason.

## The card

`Paused` (18/600), then `ELAPSED` (12/600) over `37:30` (44/600), then one context line
`Sweet Spot · interval 6 of 7` (13/400) — the interval name is the only context line. The
20 % state is carried by the frozen screen behind the scrim: `04`'s header reads
`TARGET · 20 % HOLD` / `41 W` (203 × 0.20 = 40.6 → 41 W), and `L03`'s target cell reads
`TARGET · Z3 · 20 % HOLD` / `41 W`. In the resuming frame the same two places read
`TARGET · ENFORCED IN ERG` / `203 W`, because the full target is already restored.

Actions are the dialog's own two slots: `End workout` secondary with the **warning** token
(`#F5A524` outline and label, not danger red) and `Continue` primary (`#5B8CFF`). Both ends
are one tap; `End workout` has no confirmation step. The close `✕` is hidden — there is no
third choice.

The countdown frame swaps the pair for one full-width **disabled** slot, `Resuming in 3`
(`#6B7686` on `#212936`, 1 px `#2A3340`), so no tap is offered during the lead-in. A
five-segment track sits in the body with **3 of 5** lit; the paused card's `Continue` starts
the run at 5.

## The free-ride pause

`07 Free ride` pauses into its own instance of the same overlay. One overlay frame carries its
own frozen backdrop, so the two rides cannot share a frame; the recipe (scrim at the frame box,
`cmp / dialog`, `dialog-body`) is identical. `DSN-14 · Paused — phone free ride` is a clone of
`07`: behind the scrim the free ride reads `Free ride` / `Manual resistance`, no target and `SIM`
active, so there is no `20 % HOLD` cell to step. The card's two context values are the free-ride
ones — `ELAPSED 12:41` and `Free ride · manual resistance` in place of `37:30` /
`Sweet Spot · interval 6 of 7`. `Continue` opens `DSN-14 · Resuming — phone free ride`, whose
five-second run returns to `07`; `End workout` goes to `05 Summary`, the phone's one summary.

The pair is two frames, not a variant: the backdrop is the state, and `07`'s frozen screen is what
makes the overlay true for a free ride.

## The exception: the scrim is a frame layer, not a dialog variant

`cmp / dialog` is a card by contract: 406 × 274 at Wide, 358 at Compact, and `NFR-63` caps
it at 406 so it can never become a full-bleed surface. A component copy also refuses
`appendChild`, so a variant could not carry the state content anyway. The overlay is
therefore the frame's own `scrim` rectangle at the frame box, with the unmodified `dialog`
instance on top and a sibling `dialog-body` board at the slot's box — the body-slot
mechanism already recorded in `component-inventory.md` and used by the four `DSN-11` export
states. This is the documented exception: **full-bleed is the frame's scrim; the dialog stays
a 358/406 card**.

## The rule — ending requires a pause

**No ride screen carries a direct `End`.** `End workout` exists only inside the paused dialog, so
ending is always two steps: `Pause` → `End workout`. On the laptop this is now true by
construction — 19 ride frames, **0 direct `End`/`Quit` shapes**, and the only way out of a live
ride is `Pause` (or the topbar `✕`, which is navigation, not an ending). The phone's
`04 Workout (gauge)` already follows it; `07 Free ride` still has a bar `End` wired straight to
`05 Summary` and is the **one remaining exception**, flagged for the phone pass rather than
silently redefined.

## Wiring

Fourteen interactions sit on the ride exits and the six paused frames' entry and exit shapes; this
round removed `L03`'s `End` link and added `L05`'s pause. The page now holds **535 interactions**,
**0 dangling** (2026-12-13 22:10, after the pause sweep below; this table's own fourteen are the
`DSN-14`-local ones).

| From | Trigger | To |
| --- | --- | --- |
| `04 Workout (gauge)>bottom-bar>slot-primary` (`Pause`) | click | `DSN-14 · Paused — phone` |
| `DSN-14 · Paused — phone>…>btn-1` (`End workout`) | click | `05 Summary` |
| `DSN-14 · Paused — phone>…>btn-2` (`Continue`) | click | `DSN-14 · Resuming — phone` |
| `DSN-14 · Resuming — phone>cmp / dialog` | after-delay 5 000 ms | `04 Workout (gauge)` |
| `07 Free ride>bar-surface>cmp / button-primary` (`Pause`) | click | `DSN-14 · Paused — phone free ride` |
| `07 Free ride>bar-surface>cmp / button-secondary` (`End`) | click | `05 Summary` |
| `DSN-14 · Paused — phone free ride>…>btn-1` (`End workout`) | click | `05 Summary` |
| `DSN-14 · Paused — phone free ride>…>btn-2` (`Continue`) | click | `DSN-14 · Resuming — phone free ride` |
| `DSN-14 · Resuming — phone free ride>cmp / dialog` | after-delay 5 000 ms | `07 Free ride` |
| `L03 Ride>bottom-bar>pause` | click | `DSN-14 · Paused — laptop` |
| `L05 Free ride>bottom-bar>pause` | click | `DSN-14 · Paused — laptop` |
| `DSN-14 · Paused — laptop>…>btn-1` (`End workout`) | click | `L04 Summary` |
| `DSN-14 · Paused — laptop>…>btn-2` (`Continue`) | click | `DSN-14 · Resuming — laptop` |
| `DSN-14 · Resuming — laptop>cmp / dialog` | after-delay 5 000 ms | `L03 Ride` |

## The sweep — every reachable `Pause` now opens this state

2026-12-13 22:10. Before the sweep the file carried **41 `Pause` shapes with no interaction**: the
`bottom-bar>slot-primary`, `bottom-bar>pause`, `bar-surface>cmp / button-primary` and
`…>action-pause` / `…>action-primary` hits whose label reads `Pause`. That is more than the
`17` this file's earlier audit counted and more than the 39 the card that ordered the sweep named —
the count of record is the measurement, and the measurement is 41. **29 of them were reachable and are
now wired**, in 25 frames; **0 remain reachable**, **0 dangling** (page 506 → 535 links).

The destination is decided by the frame, not by the control:

- a 390-wide frame → `DSN-14 · Paused — phone`
- a frame whose name carries `free ride` on the phone → `DSN-14 · Paused — phone free ride`
- a 1440-wide frame → `DSN-14 · Paused — laptop` — including `L05 Free ride`'s laptop twin of `07`,
  because the file has one free-ride overlay pair and it is phone-shaped.

| Destination | Links | Frames |
| --- | ---: | --- |
| `DSN-14 · Paused — phone` | 11 | `11 Notice dialog` (bar slot + dialog `Pause`), `DSN-02 · Stale — phone workout`, `DSN-02 · Gap token — phone stats`, `DSN-02 · Reconnect — phone workout`, `DSN-03 · Notice icon — phone gauge`, `DSN-03 · Notice dialog — phone` (bar slot + dialog `Pause`), `DSN-03 · Recoverable — phone` (bar slot), `DSN-03 · Resolved — phone`, `DSN-03 · Warm-up — tone and icon` |
| `DSN-14 · Paused — phone free ride` | 1 | `DSN-02 · Stale — phone free ride` |
| `DSN-14 · Paused — laptop` | 17 | `DSN-01 · Source switch — laptop ride`, `DSN-02 · Stale — laptop free ride`, `DSN-02 · Stale — laptop ride`, `DSN-02 · Reconnected — laptop ride`, `DSN-03 · Rail — three notices`, `DSN-03 · Rail — laptop ride`, `DSN-03 · Setpoint — laptop ride`, `DSN-03 · Notice expanded — laptop` (rail + bar), `DSN-04 · Target in SIM — laptop ride`, `L03 Ride — 10 min`, `L09 Notice rail` (rail + bar), `DSN-10 · Cluster — peer catching up — laptop ride`, `DSN-10 · No eligible Main — laptop ride`, `DSN-10 · Record only — laptop ride`, `DSN-10 · Cluster — read-only ride — laptop ride` |

The twelve that stay unwired, all by construction: **5** master children under `COMPONENTS` (an
interaction there is inherited by every instance with one fixed destination), **6** `Pause` controls of
these six backdrops (each frame's `scrim` is a full-frame sibling drawn above the bar — the control is
behind glass), **1** hidden (`DSN-03 · Recoverable — phone`'s dialog `Pause`, `visible = false`). None
of the twelve can be clicked. Per-frame paths: `prototype-links.md`.

`Next` remains a block action, not a navigation: `04` and `L03` both read `Next`, neither
links anywhere, and `07 Free ride` has no `Next` — a free ride has no block to advance to. Its
`Pause` opens the free-ride paused state; its `End` is the exception recorded above.

## Verification, by numbers

| Test | Phone paused | Phone resuming | Laptop paused | Laptop resuming |
| --- | ---: | ---: | ---: | ---: |
| Text overlaps, visible (same parent) | 8 | 8 | 6 | 6 |
| Base frame's own count | 8 (`04`) | 8 (`04`) | 6 (`L03`) | 6 (`L03`) |
| **New overlaps** | **0** | **0** | **0** | **0** |
| `dialog-body` text overlaps | 0 | 0 | 0 | 0 |
| Shapes outside the frame | 0 | 0 | 0 | 0 |
| Card centre = frame centre | 195, 63 122 | 609, 63 122 | 720, 64 074 | 2 208, 64 074 |
| Scrim = frame box | yes | yes | yes | yes |

| Test | Free-ride paused | Free-ride resuming |
| --- | ---: | ---: |
| Text overlaps, visible (same parent) | 4 | 4 |
| Base frame's own count (`07 Free ride`) | 4 | 4 |
| **New overlaps** | **0** | **0** |
| `dialog-body` text overlaps | 0 | 0 |
| Shapes outside the frame | 0 | 0 |
| Card centre = frame centre | 1 023, 63 122 | 1 437, 63 122 |
| Scrim = frame box | yes | yes |

The counts that did not move: `04` still has 75 shapes and 35 texts with its 8 pre-existing
text-box overlaps; `07` carries 51 shapes and 28 texts with 4 (`Free ride`/`Manual resistance`,
each value over its unit); `L03` still has 155 shapes and 88 texts with its 6. The overlay adds the
scrim, the card and the body as siblings, and removes none of the frozen screen.

## Page

New band **J — DSN-14 paused states** at `y 62 700`: phones on the first row (`x 0 / 414`, plus
the free-ride pair at `828 / 1 242`), laptops 80 px below (`y 63 624`, `x 0 / 1 488`). It starts
376 px under band I's last bottom (62 324), above the 320 px band gap, on a multiple of 100. The
four-across phone row stays inside the band's 2 928 laptop extent, so the page does not grow
wider. Page roots **132 → 134**; page height stays 64 524.
