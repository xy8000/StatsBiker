# Eight operator fixes — 2026-12-12

Rule applied throughout: **text carries only what the visual cannot; nothing explains the screen.**
Every number below is read back from the file after the edit, not estimated.

| # | frame | before → after |
| --- | --- | --- |
| 1 | `03 Pre-ride check` | `caption-duration` (`requested 60:00 · built 60:00`, 16,4013 · 358×13) removed. Text nodes 34 → 33; the `DURATION · FROM THE REPEAT COUNT` row above already carries `60:00 min` at y 3905–3949, so the caption restated a value 64 px above it |
| 2 | `L02 Ready to ride` | `value` `264 → 541` (54 wide), `unit` `318 → 599` (28 wide); `duration-derived` 640×96 → 640×60 (`13 392–13 452`), `setup-column` 640×484 → 640×452 |
| 3 | `DSN-04 · Detail — phone` | `inc` / `inc-label` fill opacity `0.35 → 1.0` (`#212936` / `#F2F5F9`); count stays 3 |
| 4 | `DSN-12 · Library error — laptop` / `— phone` | 23 inline nodes removed per client; library raised **352** / **420**; dialog 406×194 at `2005, 23 625` / 358×194 at `430, 22 636` |
| 5 | `DSN-07 · Credential rejected — phone` | `body` 326×52 rewritten, two lines |
| 6 | `DSN-10 · Cluster — laptop` | header → `MEMBERS` **1 px → 60 px**; 36 nodes moved, `store-line` removed |
| 7 | `DSN-03 · Setpoint — laptop ride` | `rail` 984×48 → **984×56**; the third line was cut by 8 px |
| 8 | `DSN-04 · Target in SIM — laptop ride` | `window-switch` 216×32 at `5640, 55 496` — reparented from `rail` to `graph`, drawn last |

## 2 — `Planned duration` moves into the value column

The three steppers above put their number at `x 541` (54 wide) and the unit at `599`, i.e. centred
on `584` in the 640-wide column. The duration readout repeated the stepper's 96-high box (label 16 +
value 44 + 36 px of nothing) but hugged the column's left edge at `264`, alone in the block. It now
uses the same `541 / 599` pair, so the eye reads one column of numbers down the screen, and the box
is the 60 px its content occupies. `setup-column` closes to `4 452`; nothing follows it inside the
column.

## 3 — the `at bound` state belongs to 99, not to 3

`WKT-08` bounds the repeat count in `1..99`. Only the bound itself is drawn: `+` dimmed at 99, `−`
dimmed at 1. A count of 3 is nowhere near a bound, so `DSN-04 · Detail — phone` reverted to
`default`. `DSN-04 · Detail — repeat 4` already draws **4** repeats with the `+` at `1.0` (profile,
`4 × 10 MIN ON` bracket, `74:00`, `4 blocks fit inside the 90:00 bound`), so no frame states 3 → 4
twice. No frame sits at 99 and none shows the disabled `+`; the master keeps the variant.

## 4 — a failed import is a dialog, and nothing is left behind

The inline block is gone from both clients (23 nodes each: dot, label, rule, four
`bg/bar/name/reason/loc` rows). What is left is the library, lifted into the band rhythm
(`lib-label` at header + 24: `23 360` laptop, `22 436` phone), the header reading `8 templates`
— the error count is no longer in the subtitle, because after dismissal nothing on the library may
show it.

The dialog is 406×194 on the laptop (centred `2005, 23 625`) and 358×194 on the phone
(`430, 22 636`), radius 12, fill `#1F2630`, over a `#000000` 0.45 scrim of the whole frame. Three
elements only, on the family's 18/600 title, one 14/400 line and a full-width 48/44-high action:
`Could not load 4 files` · `4 of 8 templates` · `OK`. The count line adds the denominator the title
cannot carry — it is not a restatement.

**Resolved 2026-12-12 — the count is the answer.** The operator dropped the per-file reasons from
the requirement (*"Der Grund muss nicht pro Datei erfolgen. Wichtig. Das gilt nur für den Import."*),
so the four `Segment 3 is 0:00 …` lines stay gone: `WKT-13` now reads *report a failed import by its
count only — no per-file reason*, and the dialog is 194 high because it holds one count, not a list.

## 5 — plain language, no status codes

Old: `Intervals.icu answered HTTP 401 for the saved API key. Sync is paused for all categories until
a new key is saved.` (2 lines, 52 high, one sentence, one mechanism)

New, two lines in the same 326×52 box:

```
Intervals.icu refused the saved key.
Sync stays paused until a new one is saved.
```

No status code, no `all categories`, no `key` repeated three times. The consequence line stays
because it changes what the athlete does.

## 6 — the cluster band rhythm is 60 px after the header rule

Measured on six sibling frames (`failover`, `no quorum`, `restored`, `pairing request`,
`peripheral lost`, `controller change`): the section label sits **61 px below the `bottom-rule`**,
i.e. 60 after the header's last pixel — `61487 → 61548`. `DSN-10 · Cluster — laptop` had 1 px.

The frame could not simply take 60: its content ran 810 px against the 776 px left under the
header, 50 px more than every sibling. The `STORE — complete replica on every member · 47 rides,
1.2 GB · …` line sat in the quorum gap and cost 44 px (20 line + 8 + 16), with 6 px of loose gaps
around it — exactly the surplus. It is removed: it was a mechanism sentence (the audit's `why`
class) and its position between `QUORUM` and `LEASES` had no reading. The table below already
carries the same facts as data.

Result: members `47 724`, quorum `47 954`, leases `48 026`, replication `48 260` — **every band
offset identical to `DSN-10 · Cluster — failover — laptop`**, last row ends `48 484`, 16 px above
the floor. 93 text nodes; **5** text-box overlaps, the same five 200-wide caption boxes the sibling
carries.

**Left open:** `Cluster — read-only` and `Cluster — take over` repeat the 1 px gap. They cannot take
the 60: their `cluster-row-wide` already sits at `48 434…48 490`, and +60 pushes it 50 px through
the frame floor. They need the row dropped or the frame re-cut, not a shift.

## 7 — the notice rail is 984×56, and 48 clips its third line

`adoption.md` and `coverage-matrix.md` describe the rail as a `984×56` band; `DSN-04 · Target in
SIM` draws that. `DSN-03 · Setpoint` had a **48**-high copy, and the right-hand stack was laid out
for 56: `TONE · on` ended at `55 544` against a rail bottom of `55 536` — **8 px cut off**. The
stack also ended at `4384`, the rail's own right edge: **0 px inset**, so `PHASE` / `LIFECYCLE`
ran into the clip line.

Changed: rail `48 → 56`; stack `x 4164 → 4152` (12 px inset, the same the `Rail — three notices`
frame gives `rail-count`); lines re-laid at `55 494 / 55 510 / 55 526`, last ink `55 538` (6 px
above the edge); `rail-rule` `55 535 → 55 543`. No string shortened, no width changed.

## 8 — the window control leaves the notice band

Box today: `216 × 32` at `5640, 55 496`, right edge `5856`, **16 px** inside the rail's `5872`. It
was the last child of `rail` — the same 984×56 band the notices use. On the seven ride frames that
show a notice (`Setpoint`, `Rail`, `Rail — three notices`, `Stale`, `No eligible Main`, …) there is
**no `window-switch` at all**: the band hands its width to `notice-row`. Where both are drawn
(`L03 Ride`) the row is 740 wide and ends at `1176` — the control's own left edge, **0 px gap**.

Now the last child of `graph`, i.e. painted above `rail`, box unchanged. Its own `#212936` pill is
opaque, so a notice behind it cannot read through it. The band's rule that follows: a `notice-row`
inside the rail must end **232 px** before the rail's right edge (216 + 16), or it will run under
the control.

## Verified by numbers

| frame | text nodes | text-box overlaps | outside its frame |
| --- | ---: | ---: | ---: |
| `03 Pre-ride check` | 33 | 1 (title/subtitle placeholder) | 0 |
| `L02 Ready to ride` | 61 | 0 | 0 |
| `DSN-04 · Detail — phone` | 40 | 4 (= `repeat 4`: 4) | 0 |
| `DSN-12 · Library error — laptop` | 32 | 3 (dialog over list) | 0 |
| `DSN-12 · Library error — phone` | 37 | 3 (dialog over list) | 0 |
| `DSN-07 · Credential rejected — phone` | 39 | 22 (sheet over list, = unchanged) | 0 |
| `DSN-10 · Cluster — laptop` | 93 | 5 (= `failover`: 5) | 3 (the 200-wide caption boxes, as in every sibling) |
| `DSN-03 · Setpoint — laptop ride` | 103 | 15 (unchanged) | 0 |
| `DSN-04 · Target in SIM — laptop ride` | 89 | 6 (unchanged) | 0 |

0 new overlaps on any of the eight; 0 frames moved; 127 roots.
