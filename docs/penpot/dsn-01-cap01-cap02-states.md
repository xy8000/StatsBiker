# DSN-01 / DSN-03 — CAP-01 device states, the ERG machine and the CAP-02 window

Built 2026-12-11 (night) from the six partial rows of `CAP-01` and the three of `CAP-02`
(`DEV-01`, `DEV-02`, `DEV-04`, `DEV-11`, `ERG-01`, `ERG-02`, `LIVE-02`, `LIVE-05`,
`NTC-01`). Three frames were added as band F, one row at `y 55 400`; every one is a variant
of a screen that already existed, built from the same masters, so nothing was duplicated into
a second visual language.

## Decisions the rows asked for

1. **The characteristic report hangs on the device, not on a wizard.** `DEV-01` wants the
   missing characteristics *before the ride starts*, on the device that has them. The detail
   panel of `DSN-01 · Devices — roles and states` is the surface: it now carries
   `FTMS CHARACTERISTICS` with one line per characteristic and its own verdict
   (`advertised`, `read`, `missing`), then `ERG · RESISTANCE` with the disabled state and its
   reason, then `RECORDING` with what still works. A separate "compatibility" screen would
   have to repeat the row the rider is already looking at.
2. **Read-only is a state of the row, never a second table.** `Read-only · FTMS without
   Control Point` sits in the row's device cell, `ERG disabled` in the connection cell,
   `READ-ONLY` in the priority cell — the same three columns every other device uses. The
   state legend above the table explains the badge once.
3. **Discovery is per metric.** `DEV-02` asks for cadence and speed *independently of the
   trainer*; the table therefore carries a cadence row and a speed row of their own, the
   speed row naming its service (`0x1816 · discovered, not in use`) so "discovered but
   unused" cannot be read as "not supported".
4. **A mid-ride source switch is a panel on the ride, and its outcome is a rail notice.**
   `DEV-04` allows the switch but keeps the trainer in the control role. The panel lists both
   sources with their priority and the selected one, states the switch time and
   `no reconnect`, repeats `ERG regulates on Kickr V5 — control`, and records
   `Written to the ride · 12:41:07`; the rail announces the same change without an action
   slot, because nothing needs deciding. No dialog — the notice rules forbid one on the
   laptop.
5. **The ERG machine is a trace, not a status word.** `ERG-01` wants every attempt with time,
   target, acknowledgement and outcome, so the left column of `DSN-03 · Setpoint — laptop
   ride` becomes a list: `requested → applied · ack 0x12 → drift → retrying 3 of 6 → warned
   → resolved`. The backoff (`0.5 · 1 · 2 · 4 · 8 s, then 15 s cap · six writes`) and both
   detection rules of `ERG-02` sit under it, and the classification (`transient`) is written
   in both the trace and the rail's cause line.
6. **`LIVE-02`'s window control lives with the chart, not in the topbar.** A
   `10 min | Whole ride` control in the bar was rejected: the control changes the plot, so it
   sits on the plot's own band — `graph/rail` (984 × 48), the switch at `1176, 14096` and the
   span line at `488, 14098`, where the notice rail can stay empty when nothing is wrong. The
   window's geometry is drawn as of 2026-12-12: `L03 Ride` states `WHOLE RIDE · 0:00 – 50:00`,
   `L03 Ride — 10 min` states `10 MIN · 27:30 – 37:30` over the same traces re-scoped 5×
   (`live-02-window.md`, `coverage-matrix.md` §23).
7. **`LIVE-05` was one action called `Split`, and the word `lap` leaves the exports.** The
   phone was to get it between the stats and the bar, the laptop in the bottom bar; the laptop
   interval list shows the inserted row (`6 · Split · manual · 206 W · 4:12`).
   The eight `DSN-11` frames said `6 laps` and `laps carry target power` — which `LIVE-05`
   forbade — and were resaid to `intervals` in the same pass.
   **Corrected 2026-12-14 (`t_6a7b62ad`):** no `Split` control exists in the file on either
   client (see the correction below), and the operator **withdrew `LIVE-05` entirely** the same
   day: an athlete can never split a block; `WKT-12` stands (`Next` is the only block action,
   more repeats before Start are `WKT-06`, a scale change is not a block split, `WKT-29`). The
   `laps → intervals` restatement stands.
8. **A notice states its fields where the client already reads the notice.** `NTC-01` asks for
   phase, actionability and lifecycle on every announcement. The laptop's reserved rail gets a
   right-hand block (`PHASE · WARM-UP`, `LIFECYCLE · ESCALATED`, `TONE · on`) beside the label
   and cause it already carries; the phone keeps its dialog shape and states the same fields in
   the two lines that exist — `Warm-up · not recoverable — Pause/Sim. …` in the body and
   `Clears in 5 s · escalated · …` in the cooldown line. The recoverable dialog lost its `Pause`
   slot in the same pass: `NTC-02` and Q12 allow the description and a dismiss only, so what
   was drawn as two slots became one full-width `Dismiss`.

## Correction made on the way

`DSN-01 · Devices — roles and states` said `ERG regulates on Assioma Duo — power, priority 1`.
That contradicts `DEV-04`'s Power-Match exclusion on the one line meant to state the opposite.
Both the screen and its new variant now read `ERG regulates on Kickr V5 · Assioma records
only`; the power priority stays what it is — a display and record order.

**Corrected 2026-12-14 (`t_6a7b62ad`) — the `Split` controls described above are not in the
file.** A child-by-child read of all 167 roots finds **0 `Split` controls**: no control shape
named `split*`, no `Split` button text, no interaction mentioning a split. `04 Workout (gauge)`
draws only `bottom-bar-2` (`Next` 132 at 16 · `Pause` 200 at 174); `L03 Ride`'s bar is `Pause`
168×48 at `32,20` and `Next` 144×48 at `400,20`; `L09 Notice rail`'s bar carries `Pause` only.
The *output* that had survived from item 7 — the interval-list row `6 · Split · manual · 206 W ·
4:12` on nine laptop frames (plus `Split · from Pixel 8` on the read-only ride), the split clause
of the parity sentence and the `Foundations` copy — was removed from the file on 2026-12-14 in
`t_fc55c07f` (`coverage-matrix.md` §35); the `laps → intervals` restatement of the eight `DSN-11`
frames stands. **The operator withdrew `LIVE-05` on 2026-12-14:** an athlete can never split a
block, `WKT-12` stands (`Next` only).

## Frames

| # | frame | what it adds |
|---|---|---|
| 1 | `DSN-01 · Device fault — laptop` | characteristic report, read-only label, disabled-with-reason, recording continues; cadence and speed rows |
| 2 | `DSN-01 · Source switch — laptop ride` | source panel mid-ride, `ERG regulates on …` line, rail announcement, `Written to the ride` |
| 3 | `DSN-03 · Setpoint — laptop ride` | six states with time/target/ack/outcome, attempt 3 of 6, backoff schedule, both detection rules, `transient` |

Edited in place: `L03 Ride` (window switch, `Split`, the split row), `04 Workout (gauge)`
(`Split`), `DSN-01 · Devices — roles and states` (the ERG line, the remembered-role line), the
eight `DSN-11` frames (`laps → intervals`), and the three phone notice frames (`11`,
`DSN-03 · Notice dialog — phone`, `DSN-03 · Recoverable — phone` — phase and actionability in
the body, lifecycle in the cooldown line, one `Dismiss` on the recoverable case).
**2026-12-14 (`t_6a7b62ad`):** the `Split` entries in this list are wrong — no `Split` control
is in the file on `L03` or `04` (see the correction above); the split row was drawn on the
laptop frames as a leftover of the withdrawn `LIVE-05` and was removed in `t_fc55c07f`.

## Still open

- `DEV-03` (ANT+), `DEV-12` (vendor services), `ERG-04` (a setpoint row in the connection log)
  and `LIVE-07` (metric/layout picker) are still `missing`.
