# DSN-01 pairing — the copy pass, 2026-12-13

Five operator findings on `DSN-01 · Pair — nothing found` and its siblings, and what was done to each.
`Page 1` before and after: interactions **165** (115 navigate-to · 29 open-overlay · 21 close-overlay),
dangling **0**, root boards **152**, page roots **164**, root-board overlaps **0**.

## 1 · The transport hint — deleted

| frame | old | new |
|---|---|---|
| `DSN-01 · Pair — nothing found` | `Nothing answered on BLE in 12 s. ANT+ stays on the laptop.` | *(hidden — the `body` of `cmp / empty-state`)* |

Nothing on an empty state explains the transport: the scan result, not the radio, is why the list is
empty. The label above the block still states the fact — `NEARBY · SCAN FINISHED · 12 S`. `body` is
an instance child, so it is `hidden` (a copy's structure cannot be changed); the master's default
body is untouched for `DSN-06` and `DSN-09`, which still show theirs.

## 2 · The 60 s rule — moved down

| frame | old box | new box |
|---|---|---|
| `DSN-01 · Pair — nothing found` | `note` at `16, 36 688` (32 tall) | `16, 44 096` — the lowest content line, 48 above the action bar |

A fixed 844 frame has no space beneath `Scan again` (`bottom-bar` runs `44 144 → 44 232`), so "below
the scan action" is realised as the line immediately above the bar: after the empty state, at the
foot of the screen, beside the action it qualifies — not floating under the message where it read as
part of the empty state.

## 3 · `here` → `on this device` — every instance

| frame | old | new |
|---|---|---|
| `DSN-01 · Pair — scanning` | `Not available here` (`val-ant`) | `Not available on this device` |

Canvas-wide grep for `not available here` / `available here` / `stays on the laptop` after the edit:
**0** remaining. The laptop pair surface (`DSN-01 · Add device — laptop`) names transports per row
(`BLE`, `ANT+`) and never made the claim; the diagnostics capability row already read
`Not on this device`. Some phones have an ANT+ radio, so the client states the capability of *this*
device and never of the fleet.

## 4 · `IF A SENSOR IS MISSING` — given a body, not removed

| frame | old | new |
|---|---|---|
| `DSN-01 · Pair — scanning` | `IF A SENSOR IS MISSING` in an 88-tall `tip-card`, nothing under it | caption + `Turn the sensor on, then scan again.` — 12/400 `#A7B1C0` at `32, 44 858` |

Kept rather than deleted because the card sits on the one screen where a sensor can be absent, and it
is the only troubleshooting affordance in the pair flow; the card was already built with the room for
one line. The body is functional, one line, and does not explain what the reader can see.

## 5 · Re-read end to end — one more defect

| frame | old | new |
|---|---|---|
| `DSN-01 · Pair — failed` | `option-why` 358 × 64 — `Why ERG needs Control Point` + a `›` chevron, **no interaction** | removed |

The row drew a tappable affordance that went nowhere (`option-power-only` beside it opens
`sheet / Pair as control — phone`; this one had no destination and no sheet). The explanation it
promised is already in the card's `reason` line — *"…refused the FTMS Control Point request … ERG and
resistance cannot be controlled."* — so the dead row was removed rather than wired.

Read and left alone, with the reason: `PAIRING · 1 OF 1`, `PAIRING FAILED` and `WHAT YOU CAN DO` each
head real content; `Power and cadence from this trainer stay available.` and
`This trainer stays in the list for 60 s. Other devices keep pairing.` are consequences the screen
cannot otherwise show; `Same trainer, one entry` states DEV-13's rule at the transport picker. The
per-tile `Pair` labels on `Pair — nearby and role` and `Pair — scanning` are the file's standing
convention for an available device (the sheet and the bar carry the actions) and were not changed.

## Requirements — doc and canvas agree

`PLT-12` said *ANT+ available* without saying per device, which is the sentence the deleted hint was
leaning on. It now reads **`BLE available, ANT+ available on this device, background recording
allowed`**. `DEV-03` already records ANT+ as a laptop-stick adapter in backlog and `DEV-13` already
makes reachability per device, so no other row changed — and no requirement anywhere says ANT+ stays
on the laptop.

## Verification

| test | before | after |
|---|---|---|
| interactions on `Page 1` | 165 | **165** — 115 / 29 / 21, same three controls per sheet |
| dangling destinations | 0 | **0** |
| boards / roots | 152 / 164 | **152 / 164** |
| root-board overlap | 0 | **0** |
| `Nothing answered on BLE…` anywhere | 1 | **0** (one hidden instance child) |
| `Not available here` anywhere | 1 | **0** |
| dead chevron rows on the pair screens | 1 | **0** |

Exports inspected after the last write: `Pair — nothing found` (hint gone, note at the foot),
`Pair — scanning` (`on this device`, tip body), `Pair — failed` (dead row gone).
