# Gauge notices, Start bar, ERG/SIM — 2026-12-13 (measured)

File `V01.1`, page `Page 1`, 165 roots. Gauge frame in the phone copies: 358×280, `clipContent`, no
layout (children absolute). Free space measured to the clip edge (280).

## 1 · Notices moved into the free band

Notice = the 44-high `notice-row` inside `gauge`; `y` is gauge-relative; target = 280 − 44 − 8 = 228.

| frame | notice | y before | y after | free below |
|---|---|---|---|---|
| DSN-02 · Stale — phone free ride | notice-row · warning | 182 | **228** | 54 → **8** |
| DSN-02 · Stale — phone workout | notice-row · warning | 182 | **228** | 54 → **8** |
| DSN-02 · Gap token — phone stats | notice-row · success | 182 | **228** | 54 → **8** |
| DSN-02 · Reconnect — phone workout | notice-row · warning | 182 | **228** | 54 → **8** |
| DSN-03 · Resolved — phone | notice-row · success | 218 | **228** | 18 → **8** |

No gauge child above 228 was touched (`unit-watt` ends at 180, `trace-log` at 218). `DSN-03 · Notice
icon` and `Warm-up` carry no `notice-row` — their `notice-caption` already sits at 220 — left as is.

## 2 · `DSN-04 · Detail — phone` — Start workout anchored with 16 px inset

Why it stood away: the frame had **no layout** (canvas, absolute children); `start` and `start-label`
were siblings at frame y **736** (52 px above the 844 edge), with no bar and no spacer.

| | before | after |
|---|---|---|
| frame layout | none | flex **column**, padding L/R 16, T 0, **B 16**, gap 0 |
| button box (frame-local) | `start` 16,**736** 358×56, label same box | `start-bar` 16,**772** 358×56 holding `start` + `start-label` at 0,0 358×56 unchanged |
| gap to bottom edge | 52 | **16** |
| other children | absolute at 16/16, 84, 336, 526, 704 | `layoutChild.absolute = true`, coordinates re-applied unchanged |
| spacer | — | `spacer-bottom` 358×772, `verticalSizing: fill` |

Clone grown to **1200**: `start-bar` y **1128**, height 56, **gap to edge 16**, spacer 1128 — same
inset as at 844. Clone removed; roots back to 165.

## 3 · ERG/SIM control (`cmp / segmented`)

Two DSN-04 copies carry it. `DSN-04 · Pre-start — plan agrees`: already flex row (0 gaps/padding,
two `fill` halves). `DSN-04 · Target in SIM — laptop ride`: was **not flex** (`flex = null`, halves
placed absolutely at 0/88). Converted to flex row, gaps 0, padding 0, `alignItems: stretch`;
`opt-erg` / `opt-sim` `horizontalSizing: fill` / `verticalSizing: fill`, 88×40 each. Box unchanged:
**1240,24 176×40** before and after (page 1678,2816).

## Verification

- Root boards 153 / root children **165**; pairwise boxes **0 overlaps**; size multiset **0 resized**.
- Prototype interactions **488**.
- Exports: one per change (gauge notice frame, Detail — phone, Target in SIM — laptop); PNGs on disk,
  not committed.
